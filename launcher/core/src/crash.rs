//! Readable crash summaries. Never deletes or edits logs or mods; it only reads
//! them and points at the original files.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CrashKind {
    OutOfMemory,
    WrongJava,
    MissingDependency,
    IncompatibleMod,
    DuplicateMod,
    MixinFailure,
    MissingLibrary,
    InvalidJvmArgument,
    GraphicsDriver,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub kind: CrashKind,
    pub title: String,
    pub detail: String,
    pub steps: Vec<String>,
    /// Mod ids mentioned by the finding, if any.
    pub mods: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CrashReport {
    pub findings: Vec<Finding>,
    pub crash_report_file: Option<PathBuf>,
    pub log_file: Option<PathBuf>,
}

impl CrashReport {
    pub fn summary(&self) -> String {
        match self.findings.first() {
            Some(f) => f.title.clone(),
            None => "Minecraft closed with an error we don't recognise. The full log is kept.".into(),
        }
    }
}

fn after<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    text.find(marker).map(|i| text[i + marker.len()..].lines().next().unwrap_or("").trim())
}

/// Pull mod ids out of Fabric's "Mod resolution failed" block, e.g.
/// `- Mod 'Sodium' (sodium) 0.6.0 requires version 1.21.4 of 'Minecraft' (minecraft)`.
fn fabric_resolution_mods(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim_start();
        if !(l.starts_with("- Mod '") || l.starts_with("- Installed")) {
            continue;
        }
        if let (Some(a), Some(b)) = (l.find('('), l.find(')')) {
            if a < b {
                let id = &l[a + 1..b];
                if !id.is_empty() && !out.iter().any(|x: &String| x == id) {
                    out.push(id.to_string());
                }
            }
        }
    }
    out
}

pub fn analyze(text: &str) -> CrashReport {
    let mut f = Vec::new();
    let lower = text.to_lowercase();

    if text.contains("java.lang.OutOfMemoryError") || lower.contains("out of memory") {
        f.push(Finding {
            kind: CrashKind::OutOfMemory,
            title: "Minecraft ran out of memory".into(),
            detail: after(text, "java.lang.OutOfMemoryError").unwrap_or("").trim_start_matches(':').trim().to_string(),
            steps: vec![
                "Raise the profile's RAM by 1–2 GB (Profiles → Settings → Memory).".into(),
                "Keep at least 2–3 GB free for Windows; don't give Minecraft all your RAM.".into(),
                "Very high-resolution resource packs and shaders use a lot of memory.".into(),
            ],
            mods: vec![],
        });
    }

    if text.contains("UnsupportedClassVersionError") || text.contains("has been compiled by a more recent version of the Java Runtime") {
        f.push(Finding {
            kind: CrashKind::WrongJava,
            title: "This version needs a different Java".into(),
            detail: after(text, "UnsupportedClassVersionError").unwrap_or("").to_string(),
            steps: vec![
                "Set the profile's Java to Automatic so the launcher picks the right one.".into(),
                "Minecraft 1.21.x needs Java 21; 1.8.9 needs Java 8.".into(),
            ],
            mods: vec![],
        });
    }

    let fabric_fail = text.contains("Mod resolution encountered an incompatible mod set")
        || text.contains("Incompatible mods found!")
        || text.contains("ModResolutionException");
    if fabric_fail {
        let mods = fabric_resolution_mods(text);
        let missing = text.contains("which is missing!") || text.contains("requires any version of") && text.contains("missing");
        f.push(Finding {
            kind: if missing { CrashKind::MissingDependency } else { CrashKind::IncompatibleMod },
            title: if missing {
                "A mod is missing a dependency".into()
            } else {
                "Some mods don't work with this Minecraft version or with each other".into()
            },
            detail: text
                .lines()
                .filter(|l| l.trim_start().starts_with("- "))
                .take(8)
                .collect::<Vec<_>>()
                .join("\n"),
            steps: vec![
                "Open the Mod Manager: the mods named here are highlighted.".into(),
                "Install the missing dependency, or update the mod to a build for this version.".into(),
                "You can disable a mod instead of deleting it to test.".into(),
            ],
            mods,
        });
    }

    if text.contains("DuplicateModsFoundException") || text.contains("Found duplicate mods") || text.contains("duplicate mod") {
        f.push(Finding {
            kind: CrashKind::DuplicateMod,
            title: "The same mod is installed twice".into(),
            detail: after(text, "Duplicate").unwrap_or("").to_string(),
            steps: vec!["Keep one copy of the mod in the profile's mods folder and disable the other.".into()],
            mods: vec![],
        });
    }

    if text.contains("Mixin apply failed") || text.contains("MixinApplyError") || text.contains("InvalidInjectionException") {
        let culprit = after(text, "Mixin apply failed").unwrap_or("").to_string();
        f.push(Finding {
            kind: CrashKind::MixinFailure,
            title: "Two mods changed the same part of the game".into(),
            detail: culprit,
            steps: vec![
                "This is usually two mods that overlap (for example two rendering mods).".into(),
                "Disable recently added mods one at a time to find the pair.".into(),
            ],
            mods: vec![],
        });
    }

    if text.contains("java.lang.NoClassDefFoundError") || text.contains("java.lang.ClassNotFoundException") {
        let cls = after(text, "NoClassDefFoundError:")
            .or_else(|| after(text, "ClassNotFoundException:"))
            .unwrap_or("")
            .to_string();
        if !fabric_fail {
            f.push(Finding {
                kind: CrashKind::MissingLibrary,
                title: "A required library or mod is missing".into(),
                detail: cls,
                steps: vec![
                    "Use Profiles → Repair to re-verify game files.".into(),
                    "If the class belongs to a mod's API (e.g. fabric-api), install that mod.".into(),
                ],
                mods: vec![],
            });
        }
    }

    if text.contains("Unrecognized VM option")
        || text.contains("Could not create the Java Virtual Machine")
        || text.contains("Invalid maximum heap size")
        || text.contains("Unrecognized option")
    {
        f.push(Finding {
            kind: CrashKind::InvalidJvmArgument,
            title: "Java didn't accept the launch arguments".into(),
            detail: after(text, "Unrecognized VM option")
                .or_else(|| after(text, "Unrecognized option"))
                .or_else(|| after(text, "Invalid maximum heap size"))
                .unwrap_or("")
                .to_string(),
            steps: vec![
                "Check Profiles → Settings → JVM arguments for typos.".into(),
                "Flags like -XX:+ZGenerational only exist on newer Java versions.".into(),
            ],
            mods: vec![],
        });
    }

    if lower.contains("exception_access_violation")
        || lower.contains("atio6axx")
        || lower.contains("nvoglv")
        || lower.contains("ig9icd")
        || text.contains("GLFW error 65542")
        || text.contains("Pixel format not accelerated")
    {
        f.push(Finding {
            kind: CrashKind::GraphicsDriver,
            title: "The graphics driver crashed".into(),
            detail: String::new(),
            steps: vec![
                "Update your GPU driver from NVIDIA, AMD or Intel's site.".into(),
                "On laptops, make Java use the dedicated GPU in Windows graphics settings.".into(),
                "Try without shaders to see if a shader pack is the cause.".into(),
            ],
            mods: vec![],
        });
    }

    CrashReport {
        findings: f,
        crash_report_file: None,
        log_file: None,
    }
}

/// Newest `crash-*.txt` written after `since`.
pub fn newest_crash_report(dir: &Path, since: std::time::SystemTime) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?.modified().ok()?;
            (m >= since).then_some((m, e.path()))
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}
