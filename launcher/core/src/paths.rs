//! On-disk layout.
//!
//! ```text
//! <root>/
//!   settings.json          launcher settings
//!   meta/versions/<id>/    version JSON + client jar (shared by every profile)
//!   meta/libraries/        maven-layout library jars (shared)
//!   meta/assets/           asset indexes + objects (shared)
//!   meta/natives/<id>/     extracted natives per version
//!   profiles/<id>/         one isolated .minecraft per profile
//!     profile.json
//!     mods/ resourcepacks/ shaderpacks/ saves/ config/ logs/ crash-reports/
//!   cache/                 downloads and API cache
//!   logs/                  launcher logs
//! ```
//!
//! Shared, content-addressed data (libraries, assets, jars) is stored once.
//! Everything the player changes lives under the profile's own folder, so
//! profiles never overwrite each other's files.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `%APPDATA%\ZmtqLauncher` on Windows, `~/.local/share/ZmtqLauncher` on Linux,
    /// `~/Library/Application Support/ZmtqLauncher` on macOS.
    pub fn default_root() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ZmtqLauncher")
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    pub fn meta(&self) -> PathBuf {
        self.root.join("meta")
    }
    pub fn versions(&self) -> PathBuf {
        self.meta().join("versions")
    }
    pub fn version_dir(&self, id: &str) -> PathBuf {
        self.versions().join(id)
    }
    pub fn version_json(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.json"))
    }
    pub fn client_jar(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.jar"))
    }
    pub fn libraries(&self) -> PathBuf {
        self.meta().join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.meta().join("assets")
    }
    pub fn asset_index(&self, id: &str) -> PathBuf {
        self.assets().join("indexes").join(format!("{id}.json"))
    }
    pub fn asset_object(&self, hash: &str) -> PathBuf {
        self.assets().join("objects").join(&hash[..2]).join(hash)
    }
    pub fn natives(&self, version_id: &str) -> PathBuf {
        self.meta().join("natives").join(version_id)
    }
    pub fn profiles(&self) -> PathBuf {
        self.root.join("profiles")
    }
    pub fn profile_dir(&self, id: &str) -> PathBuf {
        self.profiles().join(id)
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }
}
