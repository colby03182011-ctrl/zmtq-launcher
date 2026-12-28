//! Fabric loader install via the official Fabric meta API.

use crate::download::Downloader;
use crate::mojang::VersionJson;
use crate::Result;
use serde::{Deserialize, Serialize};

pub const FABRIC_META: &str = "https://meta.fabricmc.net/v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoaderEntry {
    pub loader: LoaderVersion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoaderVersion {
    pub version: String,
    #[serde(default)]
    pub stable: bool,
}

/// Loader versions that support `game_version`, newest first.
pub async fn loaders_for(dl: &Downloader, game_version: &str) -> Result<Vec<LoaderEntry>> {
    dl.json(&format!("{FABRIC_META}/versions/loader/{game_version}")).await
}

/// Newest stable loader for `game_version`.
pub async fn latest_stable_loader(dl: &Downloader, game_version: &str) -> Result<String> {
    let list = loaders_for(dl, game_version).await?;
    pick_loader(&list).ok_or_else(|| crate::Error::NoCompatibleVersion {
        project: "fabric-loader".into(),
        game_version: game_version.into(),
        loader: "fabric".into(),
    })
}

pub fn pick_loader(list: &[LoaderEntry]) -> Option<String> {
    list.iter()
        .find(|e| e.loader.stable)
        .or_else(|| list.first())
        .map(|e| e.loader.version.clone())
}

/// The launcher profile JSON for this game+loader; it `inheritsFrom` the vanilla version.
pub async fn profile_json(dl: &Downloader, game_version: &str, loader: &str) -> Result<VersionJson> {
    dl.json(&format!(
        "{FABRIC_META}/versions/loader/{game_version}/{loader}/profile/json"
    ))
    .await
}

pub fn version_id(game_version: &str, loader: &str) -> String {
    format!("fabric-loader-{loader}-{game_version}")
}
