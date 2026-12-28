//! Finding a Java runtime, or installing Mojang's own runtime for the version.

use crate::download::{Downloader, Job};
use crate::error::IoContext;
use crate::paths::Paths;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const JAVA_RUNTIME_INDEX: &str = "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct JavaInstall {
    pub path: PathBuf,
    pub major: u32,
    pub version: String,
}

/// Parse the major version from `java -version` output.
/// `"21.0.5"` -> 21, `"1.8.0_402"` -> 8.
pub fn parse_major(version_output: &str) -> Option<(u32, String)> {
    let start = version_output.find('"')? + 1;
    let rest = &version_output[start..];
    let end = rest.find('"')?;
    let v = &rest[..end];
    let mut parts = v.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    let major = if first == 1 { parts.next()?.parse().ok()? } else { first };
    Some((major, v.to_string()))
}

fn java_exe_name() -> &'static str {
    if cfg!(windows) {
        "javaw.exe"
    } else {
        "java"
    }
}

/// Probe a java executable. Uses `java` (not `javaw`) for the probe on Windows
/// because `javaw` prints nothing.
pub fn probe(exe: &Path) -> Option<JavaInstall> {
    let probe_exe = if cfg!(windows) {
        exe.with_file_name("java.exe")
    } else {
        exe.to_path_buf()
    };
    let out = std::process::Command::new(&probe_exe).arg("-version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
    let (major, version) = parse_major(&text)?;
    Some(JavaInstall {
        path: exe.to_path_buf(),
        major,
        version,
    })
}

/// Candidate java executables on this machine.
pub fn candidates(paths: &Paths) -> Vec<PathBuf> {
    let exe = java_exe_name();
    let mut c = Vec::new();
    // Runtimes we installed ourselves.
    if let Ok(rd) = std::fs::read_dir(paths.meta().join("java")) {
        for e in rd.flatten() {
            c.push(e.path().join("bin").join(exe));
        }
    }
    if let Ok(home) = std::env::var("JAVA_HOME") {
        c.push(PathBuf::from(home).join("bin").join(exe));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            c.push(d.join(exe));
        }
    }
    #[cfg(windows)]
    for base in [
        r"C:\Program Files\Java",
        r"C:\Program Files\Eclipse Adoptium",
        r"C:\Program Files\Microsoft",
        r"C:\Program Files\Zulu",
        r"C:\Program Files\BellSoft",
    ] {
        if let Ok(rd) = std::fs::read_dir(base) {
            for e in rd.flatten() {
                c.push(e.path().join("bin").join(exe));
            }
        }
    }
    #[cfg(target_os = "linux")]
    if let Ok(rd) = std::fs::read_dir("/usr/lib/jvm") {
        for e in rd.flatten() {
            c.push(e.path().join("bin").join(exe));
        }
    }
    c.retain(|p| p.exists());
    c.dedup();
    c
}

pub fn detect_all(paths: &Paths) -> Vec<JavaInstall> {
    let mut seen = std::collections::HashSet::new();
    candidates(paths)
        .into_iter()
        .filter(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())))
        .filter_map(|p| probe(&p))
        .collect()
}

/// Best installed Java with exactly `major` (Minecraft is picky: 1.8.9 wants 8,
/// 1.21 wants 21).
pub fn find(paths: &Paths, major: u32) -> Option<JavaInstall> {
    detect_all(paths).into_iter().find(|j| j.major == major)
}

// ----- Mojang managed runtimes -----

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: ManifestRef,
    version: RuntimeVersion,
}
#[derive(Debug, Deserialize)]
struct ManifestRef {
    url: String,
    sha1: String,
}
#[derive(Debug, Deserialize)]
struct RuntimeVersion {
    name: String,
}
#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, RuntimeFile>,
}
#[derive(Debug, Deserialize)]
struct RuntimeFile {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    executable: bool,
    #[serde(default)]
    downloads: Option<RuntimeDownloads>,
}
#[derive(Debug, Deserialize)]
struct RuntimeDownloads {
    raw: crate::mojang::Download,
}

pub fn mojang_platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86") => "windows-x86",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", _) => "windows-x64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        (_, "x86") => "linux-i386",
        _ => "linux",
    }
}

/// Download Mojang's runtime `component` (e.g. `java-runtime-delta` for Java 21)
/// into `meta/java/<component>` and return its java executable.
pub async fn install_mojang_runtime(paths: &Paths, dl: &Downloader, component: &str) -> Result<JavaInstall> {
    let index: HashMap<String, HashMap<String, Vec<RuntimeEntry>>> = dl.json(JAVA_RUNTIME_INDEX).await?;
    let entry = index
        .get(mojang_platform())
        .and_then(|p| p.get(component))
        .and_then(|v| v.first())
        .ok_or_else(|| Error::Invalid(format!("no Mojang runtime {component} for {}", mojang_platform())))?;
    let manifest: RuntimeManifest = dl.json(&entry.manifest.url).await?;
    let _ = &entry.manifest.sha1;
    let root = paths.meta().join("java").join(component);
    let mut jobs = Vec::new();
    let mut executables = Vec::new();
    for (rel, f) in &manifest.files {
        let dest = root.join(rel);
        match f.kind.as_str() {
            "directory" => std::fs::create_dir_all(&dest).at(&dest)?,
            "file" => {
                if let Some(d) = &f.downloads {
                    jobs.push(Job {
                        url: d.raw.url.clone(),
                        dest: dest.clone(),
                        sha1: Some(d.raw.sha1.clone()),
                        size: Some(d.raw.size),
                    });
                }
                if f.executable {
                    executables.push(dest);
                }
            }
            _ => {} // links: only used on macOS bundles
        }
    }
    dl.run(jobs, None).await?;
    #[cfg(unix)]
    for e in executables {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&e, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = executables;
    let exe = root.join("bin").join(java_exe_name());
    probe(&exe).ok_or(Error::JavaNotFound(0)).map(|mut j| {
        j.version = entry.version.name.clone();
        j
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_versions() {
        assert_eq!(parse_major(r#"openjdk version "21.0.5" 2024-10-15"#).unwrap().0, 21);
        assert_eq!(parse_major(r#"java version "1.8.0_402""#).unwrap().0, 8);
        assert_eq!(parse_major(r#"openjdk version "17" 2021-09-14"#).unwrap().0, 17);
        assert!(parse_major("garbage").is_none());
    }
}
