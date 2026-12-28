//! Installing a Minecraft version (vanilla or Fabric) into the shared meta store.

use crate::download::{Downloader, Job, ProgressFn};
use crate::error::IoContext;
use crate::mojang::{self, Env, VersionJson, VersionManifest};
use crate::paths::Paths;
use crate::profile::{Loader, Profile};
use crate::{fabric, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Result of an install: the fully merged version JSON to launch with.
#[derive(Debug, Clone)]
pub struct Installed {
    pub version: VersionJson,
    /// Id of the vanilla version whose jar and assets are used.
    pub game_version: String,
}

/// Every download needed for a (merged) version JSON except asset objects.
pub fn plan_jobs(paths: &Paths, v: &VersionJson, game_version: &str, env: &Env) -> Result<Vec<Job>> {
    let mut jobs = Vec::new();
    if let Some(client) = v.downloads.as_ref().and_then(|d| d.get("client")) {
        jobs.push(Job {
            url: client.url.clone(),
            dest: paths.client_jar(game_version),
            sha1: Some(client.sha1.clone()),
            size: Some(client.size),
        });
    }
    for lib in &v.libraries {
        for r in lib.resolve(env)? {
            if let Some(url) = r.url {
                jobs.push(Job {
                    url,
                    dest: paths.libraries().join(&r.path),
                    sha1: r.sha1,
                    size: r.size,
                });
            }
        }
    }
    if let Some(ai) = &v.asset_index {
        jobs.push(Job {
            url: ai.url.clone(),
            dest: paths.asset_index(&ai.id),
            sha1: Some(ai.sha1.clone()),
            size: Some(ai.size),
        });
    }
    if let Some(lc) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        jobs.push(Job {
            url: lc.file.url.clone(),
            dest: paths.assets().join("log_configs").join(&lc.file.id_or_name()),
            sha1: Some(lc.file.sha1.clone()),
            size: Some(lc.file.size),
        });
    }
    // De-duplicate by destination (child + parent can list the same file).
    let mut seen = std::collections::HashSet::new();
    jobs.retain(|j| seen.insert(j.dest.clone()));
    Ok(jobs)
}

impl mojang::Download {
    /// Logging configs carry an `id` field in Mojang JSON; we keep the last URL
    /// segment as the file name, which is the same value.
    pub fn id_or_name(&self) -> String {
        self.url.rsplit('/').next().unwrap_or("client.xml").to_string()
    }
}

pub fn asset_jobs(paths: &Paths, index: &AssetIndex) -> Vec<Job> {
    let mut seen = std::collections::HashSet::new();
    index
        .objects
        .values()
        .filter(|o| seen.insert(o.hash.clone()))
        .map(|o| Job {
            url: format!("{}/{}/{}", mojang::RESOURCES_URL, &o.hash[..2], o.hash),
            dest: paths.asset_object(&o.hash),
            sha1: Some(o.hash.clone()),
            size: Some(o.size),
        })
        .collect()
}

/// Extract native libraries (`.dll`, `.so`, `.dylib`, `.jnilib`) for this version.
pub fn extract_natives(paths: &Paths, v: &VersionJson, env: &Env) -> Result<usize> {
    let out = paths.natives(&v.id);
    std::fs::create_dir_all(&out).at(&out)?;
    let mut count = 0;
    for lib in &v.libraries {
        for r in lib.resolve(env)? {
            if !r.native {
                continue;
            }
            let jar = paths.libraries().join(&r.path);
            let f = std::fs::File::open(&jar).at(&jar)?;
            let mut zip = zip::ZipArchive::new(f)?;
            for i in 0..zip.len() {
                let mut e = zip.by_index(i)?;
                let Some(name) = e.enclosed_name() else { continue };
                let name_s = name.to_string_lossy().replace('\\', "/");
                if e.is_dir()
                    || name_s.starts_with("META-INF/")
                    || r.extract_exclude.iter().any(|x| name_s.starts_with(x.as_str()))
                {
                    continue;
                }
                let is_native = [".dll", ".so", ".dylib", ".jnilib"]
                    .iter()
                    .any(|ext| name_s.ends_with(ext));
                if !is_native {
                    continue;
                }
                // Flatten: LWJGL looks for the libraries directly in the folder.
                let file_name = name.file_name().unwrap().to_owned();
                let dest = out.join(file_name);
                let mut buf = Vec::new();
                e.read_to_end(&mut buf).at(&jar)?;
                std::fs::write(&dest, buf).at(&dest)?;
                count += 1;
            }
        }
    }
    Ok(count)
}

pub struct Installer<'a> {
    pub paths: &'a Paths,
    pub dl: &'a Downloader,
    pub env: Env,
}

impl<'a> Installer<'a> {
    pub async fn manifest(&self) -> Result<VersionManifest> {
        let cache = self.paths.cache().join("version_manifest_v2.json");
        match self.dl.json::<VersionManifest>(mojang::VERSION_MANIFEST_URL).await {
            Ok(m) => {
                if let Some(p) = cache.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                let _ = std::fs::write(&cache, serde_json::to_vec(&m)?);
                Ok(m)
            }
            // Offline: fall back to the last manifest we saw.
            Err(e) => match std::fs::read(&cache) {
                Ok(b) => Ok(serde_json::from_slice(&b)?),
                Err(_) => Err(e),
            },
        }
    }

    async fn vanilla_json(&self, id: &str) -> Result<VersionJson> {
        let path = self.paths.version_json(id);
        if let Ok(b) = std::fs::read(&path) {
            if let Ok(v) = serde_json::from_slice(&b) {
                return Ok(v);
            }
        }
        let manifest = self.manifest().await?;
        let entry = manifest.find(id)?;
        self.dl
            .fetch_one(&Job {
                url: entry.url.clone(),
                dest: path.clone(),
                sha1: entry.sha1.clone(),
                size: None,
            })
            .await?;
        Ok(serde_json::from_slice(&std::fs::read(&path).at(&path)?)?)
    }

    /// Install everything a profile needs. Safe to call before every launch:
    /// verified files are skipped, so a second run does almost no work.
    pub async fn install(&self, profile: &mut Profile, progress: Option<ProgressFn>) -> Result<Installed> {
        let vanilla = self.vanilla_json(&profile.game_version).await?;
        let version = match profile.loader {
            Loader::Vanilla => vanilla,
            Loader::Fabric => {
                let loader = match &profile.loader_version {
                    Some(l) => l.clone(),
                    None => {
                        let l = fabric::latest_stable_loader(self.dl, &profile.game_version).await?;
                        profile.loader_version = Some(l.clone());
                        l
                    }
                };
                let id = fabric::version_id(&profile.game_version, &loader);
                let path = self.paths.version_json(&id);
                let child: VersionJson = match std::fs::read(&path) {
                    Ok(b) => serde_json::from_slice(&b)?,
                    Err(_) => {
                        let j = fabric::profile_json(self.dl, &profile.game_version, &loader).await?;
                        std::fs::create_dir_all(path.parent().unwrap()).at(&path)?;
                        std::fs::write(&path, serde_json::to_vec_pretty(&j)?).at(&path)?;
                        j
                    }
                };
                child.merge_onto(vanilla)
            }
            Loader::Forge => {
                return Err(Error::Invalid(
                    "Forge install is not implemented yet; use Fabric for 1.21.x".into(),
                ))
            }
        };

        let mut jobs = plan_jobs(self.paths, &version, &profile.game_version, &self.env)?;
        // Asset index first so we know the objects.
        if let Some(ai) = &version.asset_index {
            if let Some(pos) = jobs.iter().position(|j| j.dest == self.paths.asset_index(&ai.id)) {
                let job = jobs.remove(pos);
                self.dl.fetch_one(&job).await?;
            }
            let idx_path = self.paths.asset_index(&ai.id);
            let index: AssetIndex = serde_json::from_slice(&std::fs::read(&idx_path).at(&idx_path)?)?;
            jobs.extend(asset_jobs(self.paths, &index));
        }
        self.dl.run(jobs, progress).await?;
        extract_natives(self.paths, &version, &self.env)?;
        Ok(Installed {
            version,
            game_version: profile.game_version.clone(),
        })
    }
}

/// Read `fabric.mod.json` from a mod jar (used for imports and compatibility checks).
pub fn read_fabric_mod_json(jar: &Path) -> Result<Option<serde_json::Value>> {
    let f = std::fs::File::open(jar).at(jar)?;
    let mut zip = zip::ZipArchive::new(f)?;
    let Ok(mut e) = zip.by_name("fabric.mod.json") else {
        return Ok(None);
    };
    let mut s = String::new();
    e.read_to_string(&mut s).at(jar)?;
    // Some mods ship JSON with raw newlines in strings; be lenient.
    let cleaned: String = s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
    Ok(serde_json::from_str(&cleaned).ok())
}
