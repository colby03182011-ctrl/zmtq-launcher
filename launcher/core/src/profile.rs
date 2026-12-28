//! Profiles (instances). Each profile is a fully separate game directory.

use crate::error::IoContext;
use crate::paths::Paths;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Vanilla,
    Fabric,
    /// Forge is modelled so profiles can carry it; installing it needs the
    /// Forge installer processors and is not implemented yet.
    Forge,
}

impl Loader {
    pub fn as_str(&self) -> &'static str {
        match self {
            Loader::Vanilla => "vanilla",
            Loader::Fabric => "fabric",
            Loader::Forge => "forge",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub game_version: String,
    pub loader: Loader,
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Path to `java`/`javaw`; `None` = auto-detect by the version's required major.
    #[serde(default)]
    pub java_path: Option<PathBuf>,
    #[serde(default = "default_ram")]
    pub ram_mb: u32,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    #[serde(default)]
    pub resolution: Option<(u32, u32)>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    /// Performance preset id (see `presets`).
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
}

fn default_ram() -> u32 {
    4096
}

/// Sub-folders every profile gets.
pub const PROFILE_DIRS: &[&str] = &[
    "mods",
    "resourcepacks",
    "shaderpacks",
    "saves",
    "config",
    "screenshots",
    "logs",
    "crash-reports",
];

pub struct ProfileStore {
    paths: Paths,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// File-system safe id from a display name: "My PvP 1.21!" -> "my-pvp-1-21".
pub fn slugify(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').to_string();
    if s.is_empty() {
        "profile".into()
    } else {
        s
    }
}

impl ProfileStore {
    pub fn new(paths: Paths) -> Self {
        Self { paths }
    }

    pub fn game_dir(&self, id: &str) -> PathBuf {
        self.paths.profile_dir(id)
    }

    fn file(&self, id: &str) -> PathBuf {
        self.game_dir(id).join("profile.json")
    }

    fn unique_id(&self, name: &str) -> String {
        let base = slugify(name);
        let mut id = base.clone();
        let mut n = 2;
        while self.game_dir(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    pub fn create(&self, name: &str, game_version: &str, loader: Loader) -> Result<Profile> {
        if name.trim().is_empty() {
            return Err(Error::Invalid("profile name is empty".into()));
        }
        let id = self.unique_id(name);
        let p = Profile {
            id: id.clone(),
            name: name.trim().to_string(),
            game_version: game_version.to_string(),
            loader,
            loader_version: None,
            java_path: None,
            ram_mb: default_ram(),
            jvm_args: vec![],
            resolution: None,
            icon: None,
            banner: None,
            preset: None,
            created: now(),
            last_played: None,
        };
        let dir = self.game_dir(&id);
        for d in PROFILE_DIRS {
            std::fs::create_dir_all(dir.join(d)).at(dir.join(d))?;
        }
        self.save(&p)?;
        Ok(p)
    }

    pub fn save(&self, p: &Profile) -> Result<()> {
        let f = self.file(&p.id);
        std::fs::create_dir_all(f.parent().unwrap()).at(&f)?;
        let tmp = f.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(p)?).at(&tmp)?;
        std::fs::rename(&tmp, &f).at(&f)?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Profile> {
        let f = self.file(id);
        let bytes = std::fs::read(&f).map_err(|_| Error::ProfileNotFound(id.to_string()))?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub fn list(&self) -> Result<Vec<Profile>> {
        let dir = self.paths.profiles();
        if !dir.exists() {
            return Ok(vec![]);
        }
        let mut out = Vec::new();
        for e in std::fs::read_dir(&dir).at(&dir)? {
            let e = e.at(&dir)?;
            if let Some(id) = e.file_name().to_str() {
                if let Ok(p) = self.get(id) {
                    out.push(p);
                }
            }
        }
        // Most recently played first, then newest.
        out.sort_by_key(|p| std::cmp::Reverse(p.last_played.unwrap_or(p.created)));
        Ok(out)
    }

    /// Rename changes only the display name; the folder id stays stable so
    /// shortcuts and paths keep working.
    pub fn rename(&self, id: &str, new_name: &str) -> Result<Profile> {
        if new_name.trim().is_empty() {
            return Err(Error::Invalid("profile name is empty".into()));
        }
        let mut p = self.get(id)?;
        p.name = new_name.trim().to_string();
        self.save(&p)?;
        Ok(p)
    }

    /// Delete needs the caller to pass the id twice (the UI asks the user to
    /// confirm, then passes the confirmed id) so a stray call can't wipe saves.
    pub fn delete(&self, id: &str, confirm_id: &str) -> Result<()> {
        if id != confirm_id {
            return Err(Error::Invalid("delete not confirmed".into()));
        }
        self.get(id)?;
        let dir = self.game_dir(id);
        std::fs::remove_dir_all(&dir).at(&dir)
    }

    /// Copy a profile's whole folder (mods, configs, saves) under a new id.
    pub fn duplicate(&self, id: &str, new_name: &str) -> Result<Profile> {
        let src = self.get(id)?;
        let new_id = self.unique_id(new_name);
        copy_dir(&self.game_dir(id), &self.game_dir(&new_id))?;
        let mut p = src;
        p.id = new_id;
        p.name = new_name.trim().to_string();
        p.created = now();
        p.last_played = None;
        self.save(&p)?;
        Ok(p)
    }

    pub fn touch_played(&self, id: &str) -> Result<()> {
        let mut p = self.get(id)?;
        p.last_played = Some(now());
        self.save(&p)
    }

    /// Export to a `.zmtqprofile` zip. Saves are included only when asked,
    /// because worlds can be huge.
    pub fn export(&self, id: &str, out: &Path, include_saves: bool) -> Result<()> {
        self.get(id)?;
        let root = self.game_dir(id);
        let f = std::fs::File::create(out).at(out)?;
        let mut zip = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for entry in walk(&root)? {
            let rel = entry.strip_prefix(&root).unwrap();
            let rel_s = rel.to_string_lossy().replace('\\', "/");
            let top = rel_s.split('/').next().unwrap_or("");
            if matches!(top, "logs" | "crash-reports") || (top == "saves" && !include_saves) {
                continue;
            }
            zip.start_file(rel_s, opts)?;
            let mut buf = Vec::new();
            std::fs::File::open(&entry).at(&entry)?.read_to_end(&mut buf).at(&entry)?;
            zip.write_all(&buf).at(&entry)?;
        }
        zip.finish()?;
        Ok(())
    }

    /// Import a `.zmtqprofile`. Always creates a new profile; never merges into
    /// an existing one.
    pub fn import(&self, archive: &Path) -> Result<Profile> {
        let f = std::fs::File::open(archive).at(archive)?;
        let mut zip = zip::ZipArchive::new(f)?;
        let mut meta: Profile = {
            let mut e = zip
                .by_name("profile.json")
                .map_err(|_| Error::Invalid("archive has no profile.json".into()))?;
            let mut s = String::new();
            e.read_to_string(&mut s).at(archive)?;
            serde_json::from_str(&s)?
        };
        let id = self.unique_id(&meta.name);
        let dir = self.game_dir(&id);
        for i in 0..zip.len() {
            let mut e = zip.by_index(i)?;
            // enclosed_name rejects absolute paths and `..` (zip-slip).
            let Some(rel) = e.enclosed_name() else { continue };
            let dest = dir.join(rel);
            if e.is_dir() {
                std::fs::create_dir_all(&dest).at(&dest)?;
                continue;
            }
            if let Some(p) = dest.parent() {
                std::fs::create_dir_all(p).at(p)?;
            }
            let mut out = std::fs::File::create(&dest).at(&dest)?;
            std::io::copy(&mut e, &mut out).at(&dest)?;
        }
        for d in PROFILE_DIRS {
            std::fs::create_dir_all(dir.join(d)).at(dir.join(d))?;
        }
        meta.id = id;
        meta.created = now();
        meta.last_played = None;
        self.save(&meta)?;
        Ok(meta)
    }
}

fn walk(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).at(&d)? {
            let p = e.at(&d)?.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    Ok(out)
}

pub(crate) fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst).at(dst)?;
    for e in std::fs::read_dir(src).at(src)? {
        let e = e.at(src)?;
        let from = e.path();
        let to = dst.join(e.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            std::fs::copy(&from, &to).at(&from)?;
        }
    }
    Ok(())
}
