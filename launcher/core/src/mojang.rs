//! Mojang version manifest + version JSON model, rule evaluation, and
//! `inheritsFrom` merging (used by Fabric/Forge loader profiles).

use crate::maven::Coordinate;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net";

// ---------- manifest ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(rename = "releaseTime", default)]
    pub release_time: Option<String>,
}

impl VersionManifest {
    pub fn find(&self, id: &str) -> Result<&ManifestEntry> {
        self.versions
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| Error::VersionNotFound(id.to_string()))
    }
    pub fn releases(&self) -> impl Iterator<Item = &ManifestEntry> {
        self.versions.iter().filter(|v| v.kind == "release")
    }
}

// ---------- version json ----------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub main_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Arguments>,
    /// Pre-1.13 space separated game arguments (1.8.9 uses this).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft_arguments: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<HashMap<String, Download>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<Logging>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    #[serde(rename = "totalSize", default)]
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Download {
    #[serde(default)]
    pub path: Option<String>,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<Rule>>,
    /// Legacy natives map, e.g. `{"windows": "natives-windows-${arch}"}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extract: Option<Extract>,
    /// Maven repository base (Fabric-style libraries have no `downloads`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Download>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Download>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: Download,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: RuleAction,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

// ---------- environment & rules ----------

/// What the rules are evaluated against.
#[derive(Debug, Clone)]
pub struct Env {
    /// Mojang OS name: `windows`, `osx` or `linux`.
    pub os: String,
    /// `x86`, `x86_64`, `arm64`...
    pub arch: String,
    pub features: HashSet<String>,
}

impl Env {
    pub fn current() -> Self {
        let os = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "osx",
            _ => "linux",
        };
        let arch = match std::env::consts::ARCH {
            "x86" => "x86",
            "aarch64" => "arm64",
            other => other,
        };
        Self {
            os: os.to_string(),
            arch: arch.to_string(),
            features: HashSet::new(),
        }
    }

    pub fn with_feature(mut self, f: &str) -> Self {
        self.features.insert(f.to_string());
        self
    }

    /// `32` or `64`, used in legacy `${arch}` native classifiers.
    pub fn bits(&self) -> &'static str {
        if self.arch == "x86" {
            "32"
        } else {
            "64"
        }
    }
}

impl Rule {
    fn matches(&self, env: &Env) -> bool {
        if let Some(os) = &self.os {
            if let Some(name) = &os.name {
                if name != &env.os {
                    return false;
                }
            }
            if let Some(arch) = &os.arch {
                if arch != &env.arch {
                    return false;
                }
            }
            // os.version is a regex on the OS version; it is only used to
            // special-case old macOS, so it is treated as matching.
        }
        if let Some(features) = &self.features {
            for (k, want) in features {
                if env.features.contains(k) != *want {
                    return false;
                }
            }
        }
        true
    }
}

/// Mojang semantics: no rules = allowed; otherwise start disallowed and let
/// the last matching rule decide.
pub fn rules_allow(rules: Option<&[Rule]>, env: &Env) -> bool {
    let Some(rules) = rules else { return true };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for r in rules {
        if r.matches(env) {
            allowed = r.action == RuleAction::Allow;
        }
    }
    allowed
}

impl Argument {
    pub fn resolve(&self, env: &Env) -> Vec<String> {
        match self {
            Argument::Plain(s) => vec![s.clone()],
            Argument::Conditional { rules, value } => {
                if rules_allow(Some(rules), env) {
                    match value {
                        ArgValue::One(s) => vec![s.clone()],
                        ArgValue::Many(v) => v.clone(),
                    }
                } else {
                    vec![]
                }
            }
        }
    }
}

/// A library file resolved for this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLibrary {
    /// Path relative to the libraries folder, `/` separated.
    pub path: String,
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    /// True for native archives that are extracted instead of put on the classpath.
    pub native: bool,
    /// False only for legacy (1.8.9-era) native archives, which are extracted, not loaded.
    pub on_classpath: bool,
    pub extract_exclude: Vec<String>,
}

impl Library {
    /// Returns the files this library contributes on `env` (zero, one or two).
    pub fn resolve(&self, env: &Env) -> Result<Vec<ResolvedLibrary>> {
        if !rules_allow(self.rules.as_deref(), env) {
            return Ok(vec![]);
        }
        let coord = Coordinate::parse(&self.name)?;
        let mut out = Vec::new();

        // Modern natives are separate libraries whose classifier starts with "natives-".
        let is_modern_native = coord
            .classifier
            .as_deref()
            .is_some_and(|c| c.starts_with("natives-"));

        let artifact = self.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        if let Some(a) = artifact {
            out.push(ResolvedLibrary {
                path: a.path.clone().unwrap_or_else(|| coord.path()),
                url: Some(a.url.clone()).filter(|u| !u.is_empty()),
                sha1: Some(a.sha1.clone()),
                size: Some(a.size),
                native: is_modern_native,
                on_classpath: true,
                extract_exclude: vec![],
            });
        } else if self.downloads.is_none() || self.natives.is_none() {
            // Maven-style (Fabric) library.
            let base = self.url.clone().unwrap_or_else(|| LIBRARIES_URL.to_string());
            let base = base.trim_end_matches('/');
            let path = coord.path();
            out.push(ResolvedLibrary {
                url: Some(format!("{base}/{path}")),
                path,
                sha1: self.sha1.clone(),
                size: self.size,
                native: is_modern_native,
                on_classpath: true,
                extract_exclude: vec![],
            });
        }

        // Legacy natives (1.8.9 era).
        if let Some(natives) = &self.natives {
            if let Some(classifier) = natives.get(&env.os) {
                let classifier = classifier.replace("${arch}", env.bits());
                let dl = self
                    .downloads
                    .as_ref()
                    .and_then(|d| d.classifiers.as_ref())
                    .and_then(|c| c.get(&classifier));
                let exclude = self.extract.as_ref().map(|e| e.exclude.clone()).unwrap_or_default();
                match dl {
                    Some(d) => out.push(ResolvedLibrary {
                        path: d.path.clone().unwrap_or_else(|| {
                            let mut c = coord.clone();
                            c.classifier = Some(classifier.clone());
                            c.path()
                        }),
                        url: Some(d.url.clone()),
                        sha1: Some(d.sha1.clone()),
                        size: Some(d.size),
                        native: true,
                        on_classpath: false,
                        extract_exclude: exclude,
                    }),
                    None => {
                        let mut c = coord.clone();
                        c.classifier = Some(classifier);
                        let base = self.url.clone().unwrap_or_else(|| LIBRARIES_URL.to_string());
                        let path = c.path();
                        out.push(ResolvedLibrary {
                            url: Some(format!("{}/{}", base.trim_end_matches('/'), path)),
                            path,
                            sha1: None,
                            size: None,
                            native: true,
                            on_classpath: false,
                            extract_exclude: exclude,
                        })
                    }
                }
            }
        }
        Ok(out)
    }
}

impl VersionJson {
    /// Merge a loader profile (`self`, which has `inheritsFrom`) onto its parent.
    ///
    /// Child libraries come first and replace parent libraries with the same
    /// group/artifact/classifier (that is how Fabric swaps in its own ASM).
    pub fn merge_onto(self, parent: VersionJson) -> VersionJson {
        let mut seen = HashSet::new();
        let mut libraries = Vec::new();
        for lib in self.libraries.into_iter().chain(parent.libraries) {
            let key = Coordinate::parse(&lib.name)
                .map(|c| c.identity())
                .unwrap_or_else(|_| lib.name.clone());
            if seen.insert(key) {
                libraries.push(lib);
            }
        }
        let arguments = match (parent.arguments, self.arguments) {
            (Some(p), Some(c)) => Some(Arguments {
                game: p.game.into_iter().chain(c.game).collect(),
                jvm: p.jvm.into_iter().chain(c.jvm).collect(),
            }),
            (p, c) => c.or(p),
        };
        VersionJson {
            id: self.id,
            inherits_from: None,
            kind: self.kind.or(parent.kind),
            main_class: self.main_class.or(parent.main_class),
            arguments,
            minecraft_arguments: self.minecraft_arguments.or(parent.minecraft_arguments),
            asset_index: self.asset_index.or(parent.asset_index),
            assets: self.assets.or(parent.assets),
            downloads: self.downloads.or(parent.downloads),
            java_version: self.java_version.or(parent.java_version),
            libraries,
            logging: self.logging.or(parent.logging),
        }
    }

    /// The Minecraft version this JSON ultimately launches (for Fabric profiles
    /// this is the parent id).
    pub fn java_major(&self) -> u32 {
        self.java_version.as_ref().map(|j| j.major_version).unwrap_or(8)
    }
}
