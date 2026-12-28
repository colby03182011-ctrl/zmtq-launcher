//! Launcher-wide settings (`settings.json`).

use crate::error::IoContext;
use crate::paths::Paths;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub accent: String,
    pub window_width: u32,
    pub window_height: u32,
    pub language: String,
    /// Default for new profiles.
    pub default_ram_mb: u32,
    pub default_java: Option<PathBuf>,
    pub default_jvm_args: Vec<String>,
    pub default_resolution: Option<(u32, u32)>,
    /// Override where profiles live (default: inside the launcher folder).
    pub game_dir: Option<PathBuf>,
    pub download_dir: Option<PathBuf>,
    pub auto_update: bool,
    pub max_concurrent_downloads: usize,
    /// Azure application (client) id used for Microsoft sign-in. You must
    /// register your own app; see docs/AUTH.md.
    pub microsoft_client_id: String,
    pub keep_launcher_open: bool,
    pub verbose_logging: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "midnight".into(),
            accent: "#9B5CFF".into(),
            window_width: 1180,
            window_height: 720,
            language: "en".into(),
            default_ram_mb: 4096,
            default_java: None,
            default_jvm_args: vec![],
            default_resolution: None,
            game_dir: None,
            download_dir: None,
            auto_update: true,
            max_concurrent_downloads: 16,
            microsoft_client_id: String::new(),
            keep_launcher_open: false,
            verbose_logging: false,
        }
    }
}

impl Settings {
    pub fn load(paths: &Paths) -> Self {
        std::fs::read(paths.settings_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        let f = paths.settings_file();
        std::fs::create_dir_all(paths.root()).at(paths.root())?;
        std::fs::write(&f, serde_json::to_vec_pretty(self)?).at(&f)
    }
}
