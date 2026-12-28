//! Performance presets: which optimization mods to install, which video
//! settings to apply, and which JVM flags to use.
//!
//! The mods are the community's proven optimizers, installed from Modrinth
//! with dependency checks, rather than re-implementations of them.

use crate::error::IoContext;
use crate::Result;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Modrinth slugs.
    pub mods: &'static [&'static str],
    /// `options.txt` key/value pairs.
    pub options: &'static [(&'static str, &'static str)],
}

/// Installed by every preset on Fabric.
pub const CORE_MODS: &[&str] = &[
    "fabric-api",
    "sodium",         // renderer rewrite: the biggest FPS win
    "lithium",        // game logic / tick optimizations
    "ferrite-core",   // memory use
    "modernfix",      // load time + memory
    "immediatelyfast",// immediate-mode rendering (HUD, text, entities)
    "entityculling",  // skip entities/block entities you can't see
    "moreculling",    // extra block face culling
    "dynamic-fps",    // stop rendering when minimized / unfocused
];

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "low-end",
        name: "Low-end PC",
        description: "Lowest load on CPU and GPU. Short view distance, fast graphics, minimal particles.",
        mods: &[],
        options: &[
            ("renderDistance", "6"),
            ("simulationDistance", "5"),
            ("entityDistanceScaling", "0.75"),
            ("graphicsMode", "0"),
            ("particles", "2"),
            ("ao", "false"),
            ("biomeBlendRadius", "0"),
            ("mipmapLevels", "0"),
            ("entityShadows", "false"),
            ("renderClouds", "\"false\""),
            ("enableVsync", "false"),
            ("maxFps", "120"),
        ],
    },
    Preset {
        id: "balanced",
        name: "Balanced",
        description: "Good looks with steady frame times for most PCs.",
        mods: &[],
        options: &[
            ("renderDistance", "12"),
            ("simulationDistance", "8"),
            ("entityDistanceScaling", "1.0"),
            ("graphicsMode", "1"),
            ("particles", "1"),
            ("ao", "true"),
            ("biomeBlendRadius", "2"),
            ("mipmapLevels", "4"),
            ("entityShadows", "true"),
            ("renderClouds", "\"fast\""),
            ("enableVsync", "false"),
            ("maxFps", "260"),
        ],
    },
    Preset {
        id: "pvp",
        name: "PvP / High FPS",
        description: "Highest, most stable FPS for PvP: clean visuals, decreased particles, uncapped frame rate.",
        mods: &["sodium-extra", "reeses-sodium-options"],
        options: &[
            ("renderDistance", "8"),
            ("simulationDistance", "6"),
            ("entityDistanceScaling", "1.0"),
            ("graphicsMode", "0"),
            ("particles", "1"),
            ("ao", "true"),
            ("biomeBlendRadius", "0"),
            ("mipmapLevels", "2"),
            ("entityShadows", "false"),
            ("renderClouds", "\"false\""),
            ("enableVsync", "false"),
            ("maxFps", "260"),
            ("bobView", "false"),
        ],
    },
    Preset {
        id: "quality",
        name: "Visual quality",
        description: "Long view distance, fancy graphics and shader support (Iris). Needs a strong GPU.",
        mods: &["sodium-extra", "reeses-sodium-options", "iris"],
        options: &[
            ("renderDistance", "20"),
            ("simulationDistance", "10"),
            ("entityDistanceScaling", "1.5"),
            ("graphicsMode", "1"),
            ("particles", "0"),
            ("ao", "true"),
            ("biomeBlendRadius", "5"),
            ("mipmapLevels", "4"),
            ("entityShadows", "true"),
            ("renderClouds", "\"true\""),
            ("enableVsync", "true"),
            ("maxFps", "260"),
        ],
    },
];

pub fn get(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// Mods to install for a preset (core + preset extras). "custom" = core only.
pub fn mods_for(id: Option<&str>) -> Vec<&'static str> {
    let mut v: Vec<&str> = CORE_MODS.to_vec();
    if let Some(p) = id.and_then(get) {
        v.extend(p.mods.iter().copied());
    }
    v
}

/// JVM flags.
///
/// * Java 21+ with 6 GB or more: generational ZGC — sub-millisecond pauses,
///   which removes most GC-caused frame spikes.
/// * Otherwise: G1 tuned the way Mojang's own launcher ships it, which keeps
///   pauses short without a large heap.
///
/// No flag here forces garbage collection during play.
pub fn jvm_flags(preset: Option<&str>, ram_mb: u32, java_major: u32) -> Vec<String> {
    let mut f: Vec<String> = Vec::new();
    let zgc = java_major >= 21 && ram_mb >= 6144 && preset != Some("low-end");
    if zgc {
        f.push("-XX:+UseZGC".into());
        if java_major < 23 {
            // Generational mode is the default from Java 23 and the flag is deprecated there.
            f.push("-XX:+ZGenerational".into());
        }
    } else {
        f.extend(
            [
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+UseG1GC",
                "-XX:G1NewSizePercent=20",
                "-XX:G1ReservePercent=20",
                "-XX:MaxGCPauseMillis=50",
                "-XX:G1HeapRegionSize=32M",
            ]
            .map(String::from),
        );
    }
    if java_major >= 9 {
        f.push("-XX:+UseStringDeduplication".into());
    }
    // Mods calling System.gc() cause visible hitches; let the collector decide.
    f.push("-XX:+DisableExplicitGC".into());
    f
}

/// Apply preset options to `options.txt`, changing only the keys the preset
/// sets. The previous file is kept as `options.txt.zmtq-backup`.
pub fn apply_options(game_dir: &Path, preset: &Preset) -> Result<()> {
    let file = game_dir.join("options.txt");
    let existing = std::fs::read_to_string(&file).unwrap_or_default();
    if !existing.is_empty() {
        let bak = game_dir.join("options.txt.zmtq-backup");
        std::fs::write(&bak, &existing).at(&bak)?;
    }
    let merged = merge_options(&existing, preset.options);
    std::fs::write(&file, merged).at(&file)
}

pub fn merge_options(existing: &str, set: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    for (k, v) in set {
        let prefix = format!("{k}:");
        match lines.iter_mut().find(|l| l.starts_with(&prefix)) {
            Some(l) => *l = format!("{k}:{v}"),
            None => lines.push(format!("{k}:{v}")),
        }
    }
    let mut s = lines.join("\n");
    s.push('\n');
    s
}
