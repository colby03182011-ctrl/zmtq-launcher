//! Zmtq Launcher core.
//!
//! Everything the launcher does lives here so the Tauri app, the CLI and the
//! tests all drive the same code. The Tauri shell is a thin layer of commands
//! on top of this crate (the same split the Modrinth App uses between its
//! `theseus` library and its GUI crate).

pub mod auth;
pub mod crash;
pub mod download;
pub mod error;
pub mod fabric;
pub mod install;
pub mod java;
pub mod launch;
pub mod maven;
pub mod modrinth;
pub mod mojang;
pub mod paths;
pub mod presets;
pub mod profile;
pub mod settings;

pub use error::{Error, Result};

/// Name used for the user agent and on-disk folders.
pub const LAUNCHER_NAME: &str = "Zmtq Launcher";
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// User agent sent to every web API (Modrinth asks for one that identifies the app).
pub fn user_agent() -> String {
    format!("zmtq/zmtq-launcher/{LAUNCHER_VERSION} (github.com/zmtq/zmtq-launcher)")
}

/// A shared HTTP client with sensible timeouts.
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(user_agent())
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .expect("http client")
}
