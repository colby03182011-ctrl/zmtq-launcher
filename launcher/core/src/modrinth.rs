//! Modrinth API v2: search, versions, dependency resolution, install, update,
//! enable/disable, `.mrpack` import, and local jar import.

use crate::download::{Downloader, Job};
use crate::error::IoContext;
use crate::paths::Paths;
use crate::profile::{Loader, Profile, ProfileStore};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub const API: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub project_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub total_hits: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub date_published: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub size: u64,
    pub hashes: HashMap<String, String>,
}

impl Version {
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files.iter().find(|f| f.primary).or_else(|| self.files.first())
    }
}

/// Anything that can answer "which versions of project X fit this profile?".
/// The live implementation calls Modrinth; tests use a fixed table.
#[allow(async_fn_in_trait)]
pub trait VersionSource {
    async fn versions(&self, project: &str, game_version: &str, loader: &str) -> Result<Vec<Version>>;
    async fn version(&self, id: &str) -> Result<Version>;
}

pub struct Modrinth<'a> {
    pub dl: &'a Downloader,
}

fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

impl Modrinth<'_> {
    pub async fn search(&self, query: &str, game_version: &str, loader: &str, project_type: &str, offset: u32) -> Result<SearchResult> {
        let facets = format!(
            "[[\"project_type:{project_type}\"],[\"versions:{game_version}\"]{}]",
            if project_type == "mod" { format!(",[\"categories:{loader}\"]") } else { String::new() }
        );
        let url = format!(
            "{API}/search?query={}&facets={}&limit=20&offset={offset}&index=relevance",
            enc(query),
            enc(&facets)
        );
        self.dl.json(&url).await
    }

    /// Ask Modrinth which installed files have newer versions (by SHA-1).
    pub async fn check_updates(&self, sha1s: &[String], game_version: &str, loader: &str) -> Result<HashMap<String, Version>> {
        let resp = self
            .dl
            .client()
            .post(format!("{API}/version_files/update"))
            .json(&serde_json::json!({
                "hashes": sha1s,
                "algorithm": "sha1",
                "loaders": [loader],
                "game_versions": [game_version]
            }))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(Error::Status { status: resp.status().as_u16(), url: "version_files/update".into() });
        }
        Ok(resp.json().await?)
    }
}

impl VersionSource for Modrinth<'_> {
    async fn versions(&self, project: &str, game_version: &str, loader: &str) -> Result<Vec<Version>> {
        let url = format!(
            "{API}/project/{}/version?loaders={}&game_versions={}",
            enc(project),
            enc(&format!("[\"{loader}\"]")),
            enc(&format!("[\"{game_version}\"]"))
        );
        match self.dl.json(&url).await {
            Err(Error::Status { status: 404, .. }) => Ok(vec![]),
            r => r,
        }
    }
    async fn version(&self, id: &str) -> Result<Version> {
        self.dl.json(&format!("{API}/version/{}", enc(id))).await
    }
}

/// Pick the newest release (falling back to beta, then alpha) that strictly
/// matches the game version and loader.
pub fn pick_version(mut list: Vec<Version>, game_version: &str, loader: &str) -> Option<Version> {
    list.retain(|v| v.game_versions.iter().any(|g| g == game_version) && v.loaders.iter().any(|l| l == loader));
    list.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    for kind in ["release", "beta", "alpha"] {
        if let Some(v) = list.iter().find(|v| v.version_type == kind) {
            return Some(v.clone());
        }
    }
    list.into_iter().next()
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Resolution {
    /// project_id -> chosen version, in install order (dependencies included).
    pub versions: Vec<Version>,
    /// Requested projects that have no build for this game version / loader.
    pub unavailable: Vec<String>,
    /// Human-readable warnings (optional deps skipped, etc).
    pub warnings: Vec<String>,
}

/// Resolve `requested` projects plus their required dependencies.
///
/// * Never picks a version that doesn't list this game version and loader.
/// * A required dependency without a compatible build makes its parent
///   unavailable instead of installing something that will crash.
/// * Declared incompatibilities against anything in the set (or already
///   installed) are an error, so the user decides.
pub async fn resolve<S: VersionSource>(
    src: &S,
    requested: &[String],
    installed_projects: &HashSet<String>,
    game_version: &str,
    loader: &str,
) -> Result<Resolution> {
    let mut res = Resolution::default();
    let mut chosen: BTreeMap<String, Version> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut queue: VecDeque<(String, Option<String>)> = requested.iter().map(|r| (r.clone(), None)).collect();
    let mut visited: HashSet<String> = HashSet::new();

    while let Some((project, parent)) = queue.pop_front() {
        if !visited.insert(project.clone()) {
            continue;
        }
        let versions = src.versions(&project, game_version, loader).await?;
        let Some(v) = pick_version(versions, game_version, loader) else {
            match &parent {
                None => res.unavailable.push(project.clone()),
                Some(p) => {
                    res.warnings.push(format!("{p} needs {project}, which has no {loader} build for {game_version}"));
                    res.unavailable.push(p.clone());
                }
            }
            continue;
        };
        // Key by the real project id so slug + id don't duplicate.
        if chosen.contains_key(&v.project_id) || installed_projects.contains(&v.project_id) {
            continue;
        }
        for d in &v.dependencies {
            let Some(dep_project) = d.project_id.clone().or_else(|| None) else {
                if let Some(vid) = &d.version_id {
                    if d.dependency_type == "required" {
                        let dv = src.version(vid).await?;
                        queue.push_back((dv.project_id.clone(), Some(v.project_id.clone())));
                    }
                }
                continue;
            };
            match d.dependency_type.as_str() {
                "required" => queue.push_back((dep_project, Some(v.project_id.clone()))),
                "optional" => res.warnings.push(format!("{} has an optional extra: {dep_project}", v.name)),
                "incompatible" => {
                    if installed_projects.contains(&dep_project) || chosen.contains_key(&dep_project) || requested.contains(&dep_project) {
                        return Err(Error::Incompatible { project: v.project_id.clone(), other: dep_project });
                    }
                }
                _ => {}
            }
        }
        order.push(v.project_id.clone());
        chosen.insert(v.project_id.clone(), v);
    }

    // Drop anything whose parent became unavailable, and its now-orphaned deps stay (harmless libs).
    let unavailable: HashSet<_> = res.unavailable.iter().cloned().collect();
    for id in order {
        if unavailable.contains(&id) {
            continue;
        }
        if let Some(v) = chosen.remove(&id) {
            res.versions.push(v);
        }
    }
    res.unavailable.sort();
    res.unavailable.dedup();
    Ok(res)
}

// ---------------- per-profile mod lockfile ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub file_name: String,
    pub sha1: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub version_number: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub source: String, // "modrinth" | "local" | "mrpack"
    #[serde(default = "yes")]
    pub enabled: bool,
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModLock {
    pub mods: Vec<InstalledMod>,
}

pub fn lock_path(game_dir: &Path) -> PathBuf {
    game_dir.join("zmtq-mods.json")
}

impl ModLock {
    pub fn load(game_dir: &Path) -> Self {
        std::fs::read(lock_path(game_dir))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, game_dir: &Path) -> Result<()> {
        let p = lock_path(game_dir);
        std::fs::write(&p, serde_json::to_vec_pretty(self)?).at(&p)
    }
    pub fn projects(&self) -> HashSet<String> {
        self.mods.iter().filter_map(|m| m.project_id.clone()).collect()
    }
}

/// Download resolved versions into `<game_dir>/mods` and record them.
pub async fn install_versions(dl: &Downloader, game_dir: &Path, versions: &[Version]) -> Result<Vec<InstalledMod>> {
    let mods_dir = game_dir.join("mods");
    let mut jobs = Vec::new();
    let mut added = Vec::new();
    for v in versions {
        let f = v
            .primary_file()
            .ok_or_else(|| Error::Invalid(format!("{} has no files", v.name)))?;
        if f.filename.contains('/') || f.filename.contains('\\') {
            return Err(Error::Invalid(format!("unsafe file name {}", f.filename)));
        }
        jobs.push(Job {
            url: f.url.clone(),
            dest: mods_dir.join(&f.filename),
            sha1: f.hashes.get("sha1").cloned(),
            size: Some(f.size),
        });
        added.push(InstalledMod {
            file_name: f.filename.clone(),
            sha1: f.hashes.get("sha1").cloned().unwrap_or_default(),
            project_id: Some(v.project_id.clone()),
            version_id: Some(v.id.clone()),
            version_number: Some(v.version_number.clone()),
            title: Some(v.name.clone()),
            source: "modrinth".into(),
            enabled: true,
        });
    }
    dl.run(jobs, None).await?;
    let mut lock = ModLock::load(game_dir);
    for m in &added {
        lock.mods.retain(|x| x.project_id != m.project_id);
        lock.mods.push(m.clone());
    }
    lock.save(game_dir)?;
    Ok(added)
}

/// Enable/disable by renaming `x.jar` <-> `x.jar.disabled` (Fabric ignores the latter).
pub fn set_enabled(game_dir: &Path, file_name: &str, enabled: bool) -> Result<()> {
    let mods = game_dir.join("mods");
    let on = mods.join(file_name);
    let off = mods.join(format!("{file_name}.disabled"));
    if enabled && off.exists() {
        std::fs::rename(&off, &on).at(&off)?;
    } else if !enabled && on.exists() {
        std::fs::rename(&on, &off).at(&on)?;
    }
    let mut lock = ModLock::load(game_dir);
    if let Some(m) = lock.mods.iter_mut().find(|m| m.file_name == file_name) {
        m.enabled = enabled;
    }
    lock.save(game_dir)
}

/// Remove a mod file (only the one asked for) and its lock entry.
pub fn remove(game_dir: &Path, file_name: &str) -> Result<()> {
    for f in [file_name.to_string(), format!("{file_name}.disabled")] {
        let p = game_dir.join("mods").join(&f);
        if p.exists() {
            std::fs::remove_file(&p).at(&p)?;
        }
    }
    let mut lock = ModLock::load(game_dir);
    lock.mods.retain(|m| m.file_name != file_name);
    lock.save(game_dir)
}

/// Compatibility of a local jar against the profile.
#[derive(Debug, Clone, Serialize)]
pub struct LocalModInfo {
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub minecraft_requirement: Option<String>,
    pub depends: Vec<String>,
    pub warnings: Vec<String>,
}

/// Very small check of Fabric version predicates against an exact game version.
/// Handles exact, `~1.21.11`, `>=1.21`, `1.21.x`, `*`, and space-separated ANDs
/// and `||` ORs. Unknown syntax returns `None` (we don't guess).
pub fn predicate_matches(pred: &str, gv: &str) -> Option<bool> {
    fn cmp(a: &str, b: &str) -> std::cmp::Ordering {
        let pa: Vec<u32> = a.split('.').map(|x| x.parse().unwrap_or(0)).collect();
        let pb: Vec<u32> = b.split('.').map(|x| x.parse().unwrap_or(0)).collect();
        for i in 0..pa.len().max(pb.len()) {
            let (x, y) = (pa.get(i).copied().unwrap_or(0), pb.get(i).copied().unwrap_or(0));
            if x != y {
                return x.cmp(&y);
            }
        }
        std::cmp::Ordering::Equal
    }
    use std::cmp::Ordering::*;
    let mut any = false;
    for alt in pred.split("||") {
        let mut all = true;
        for p in alt.split_whitespace() {
            let ok = if p == "*" {
                true
            } else if let Some(r) = p.strip_prefix(">=") {
                cmp(gv, r) != Less
            } else if let Some(r) = p.strip_prefix("<=") {
                cmp(gv, r) != Greater
            } else if let Some(r) = p.strip_prefix('>') {
                cmp(gv, r) == Greater
            } else if let Some(r) = p.strip_prefix('<') {
                cmp(gv, r) == Less
            } else if let Some(r) = p.strip_prefix('~') {
                let base: Vec<&str> = r.split('.').collect();
                let prefix = base[..base.len().min(2)].join(".");
                cmp(gv, r) != Less && (gv == prefix || gv.starts_with(&format!("{prefix}.")))
            } else if let Some(r) = p.strip_prefix('=') {
                gv == r
            } else if let Some(r) = p.strip_suffix(".x") {
                gv == r || gv.starts_with(&format!("{r}."))
            } else if p.chars().all(|c| c.is_ascii_digit() || c == '.') {
                gv == p
            } else {
                return None;
            };
            all &= ok;
        }
        any |= all;
    }
    Some(any)
}

pub fn inspect_local(jar: &Path, game_version: &str) -> Result<LocalModInfo> {
    let json = crate::install::read_fabric_mod_json(jar)?;
    let mut info = LocalModInfo {
        id: None,
        name: None,
        version: None,
        minecraft_requirement: None,
        depends: vec![],
        warnings: vec![],
    };
    let Some(j) = json else {
        info.warnings.push("Not a Fabric mod (no fabric.mod.json). It may be for Forge or another loader.".into());
        return Ok(info);
    };
    info.id = j.get("id").and_then(|v| v.as_str()).map(String::from);
    info.name = j.get("name").and_then(|v| v.as_str()).map(String::from);
    info.version = j.get("version").and_then(|v| v.as_str()).map(String::from);
    if let Some(dep) = j.get("depends").and_then(|v| v.as_object()) {
        for (k, v) in dep {
            if k == "minecraft" {
                let preds: Vec<String> = match v {
                    serde_json::Value::String(s) => vec![s.clone()],
                    serde_json::Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                    _ => vec![],
                };
                let joined = preds.join(" || ");
                info.minecraft_requirement = Some(joined.clone());
                if preds.iter().all(|p| predicate_matches(p, game_version) == Some(false)) && !preds.is_empty() {
                    info.warnings.push(format!("Made for Minecraft {joined}, this profile is {game_version}."));
                }
            } else if !matches!(k.as_str(), "java" | "fabricloader") {
                info.depends.push(k.clone());
            }
        }
    }
    info.depends.sort();
    Ok(info)
}

/// Copy a local jar into the profile (doesn't touch the original).
pub fn import_local(game_dir: &Path, jar: &Path) -> Result<InstalledMod> {
    let name = jar
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::Invalid("bad file name".into()))?
        .to_string();
    if !name.ends_with(".jar") {
        return Err(Error::Invalid("only .jar files can be imported as mods".into()));
    }
    let dest = game_dir.join("mods").join(&name);
    std::fs::create_dir_all(dest.parent().unwrap()).at(&dest)?;
    std::fs::copy(jar, &dest).at(jar)?;
    let bytes = std::fs::read(&dest).at(&dest)?;
    let m = InstalledMod {
        file_name: name,
        sha1: crate::download::sha1_bytes(&bytes),
        project_id: None,
        version_id: None,
        version_number: None,
        title: None,
        source: "local".into(),
        enabled: true,
    };
    let mut lock = ModLock::load(game_dir);
    lock.mods.retain(|x| x.file_name != m.file_name);
    lock.mods.push(m.clone());
    lock.save(game_dir)?;
    Ok(m)
}

// ---------------- .mrpack ----------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackIndex {
    pub format_version: u32,
    pub game: String,
    pub version_id: String,
    pub name: String,
    pub files: Vec<MrpackFile>,
    pub dependencies: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackFile {
    pub path: String,
    pub hashes: HashMap<String, String>,
    #[serde(default)]
    pub env: Option<HashMap<String, String>>,
    pub downloads: Vec<String>,
    pub file_size: u64,
}

/// Only these hosts may serve modpack files (Modrinth's own rule for packs).
pub const MRPACK_ALLOWED_HOSTS: &[&str] = &[
    "cdn.modrinth.com",
    "github.com",
    "raw.githubusercontent.com",
    "gitlab.com",
];

fn safe_rel(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.starts_with('\\')
        && !p.contains(':')
        && !p.split(['/', '\\']).any(|seg| seg == "..")
}

fn host_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    MRPACK_ALLOWED_HOSTS.contains(&host)
}

/// Parse + validate a pack. Returns the index and the download jobs for `dir`.
pub fn plan_mrpack(index: &MrpackIndex, dir: &Path) -> Result<(Vec<Job>, Vec<String>)> {
    if index.game != "minecraft" {
        return Err(Error::Invalid(format!("pack is for {}, not minecraft", index.game)));
    }
    let mut jobs = Vec::new();
    let mut skipped = Vec::new();
    for f in &index.files {
        if !safe_rel(&f.path) {
            return Err(Error::Invalid(format!("unsafe path in pack: {}", f.path)));
        }
        if f.env.as_ref().and_then(|e| e.get("client")).map(|s| s.as_str()) == Some("unsupported") {
            skipped.push(f.path.clone());
            continue;
        }
        let url = f
            .downloads
            .iter()
            .find(|u| host_allowed(u))
            .ok_or_else(|| Error::Invalid(format!("{} has no download from an allowed host", f.path)))?;
        jobs.push(Job {
            url: url.clone(),
            dest: dir.join(&f.path),
            sha1: f.hashes.get("sha1").cloned(),
            size: Some(f.file_size),
        });
    }
    Ok((jobs, skipped))
}

/// Import a `.mrpack` as a brand new profile.
pub async fn import_mrpack(paths: &Paths, dl: &Downloader, pack: &Path) -> Result<Profile> {
    use std::io::Read;
    let file = std::fs::File::open(pack).at(pack)?;
    let mut zip = zip::ZipArchive::new(file)?;
    let index: MrpackIndex = {
        let mut e = zip
            .by_name("modrinth.index.json")
            .map_err(|_| Error::Invalid("not a .mrpack (no modrinth.index.json)".into()))?;
        let mut s = String::new();
        e.read_to_string(&mut s).at(pack)?;
        serde_json::from_str(&s)?
    };
    let mc = index
        .dependencies
        .get("minecraft")
        .ok_or_else(|| Error::Invalid("pack doesn't say which Minecraft version".into()))?
        .clone();
    let (loader, loader_version) = if let Some(v) = index.dependencies.get("fabric-loader") {
        (Loader::Fabric, Some(v.clone()))
    } else if let Some(v) = index.dependencies.get("forge") {
        (Loader::Forge, Some(v.clone()))
    } else {
        (Loader::Vanilla, None)
    };

    let store = ProfileStore::new(paths.clone());
    let mut profile = store.create(&index.name, &mc, loader)?;
    profile.loader_version = loader_version;
    store.save(&profile)?;
    let dir = store.game_dir(&profile.id);

    // overrides/ then client-overrides/ (client wins).
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut e = zip.by_index(i)?;
            let name = e.name().replace('\\', "/");
            let Some(rel) = name.strip_prefix(prefix) else { continue };
            if rel.is_empty() || e.is_dir() || !safe_rel(rel) {
                continue;
            }
            let dest = dir.join(rel);
            std::fs::create_dir_all(dest.parent().unwrap()).at(&dest)?;
            let mut out = std::fs::File::create(&dest).at(&dest)?;
            std::io::copy(&mut e, &mut out).at(&dest)?;
        }
    }

    let (jobs, _skipped) = plan_mrpack(&index, &dir)?;
    let mut lock = ModLock::load(&dir);
    for j in &jobs {
        if let Ok(rel) = j.dest.strip_prefix(dir.join("mods")) {
            lock.mods.push(InstalledMod {
                file_name: rel.to_string_lossy().to_string(),
                sha1: j.sha1.clone().unwrap_or_default(),
                project_id: None,
                version_id: None,
                version_number: None,
                title: None,
                source: "mrpack".into(),
                enabled: true,
            });
        }
    }
    dl.run(jobs, None).await?;
    lock.save(&dir)?;
    Ok(profile)
}
