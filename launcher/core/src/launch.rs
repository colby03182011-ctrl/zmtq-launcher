//! Building the Java command line and running the game.

use crate::auth::Account;
use crate::crash::{self, CrashReport};
use crate::error::IoContext;
use crate::install::Installed;
use crate::mojang::{Argument, Env};
use crate::paths::Paths;
use crate::presets;
use crate::profile::Profile;
use crate::Result;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct LaunchCommand {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

impl LaunchCommand {
    /// Command line with the access token hidden, safe to log or show.
    pub fn redacted(&self, token: &str) -> String {
        let mut s = self.java.display().to_string();
        for a in &self.args {
            s.push(' ');
            if !token.is_empty() && a.contains(token) {
                s.push_str("<hidden>");
            } else {
                s.push_str(a);
            }
        }
        s
    }
}

pub fn classpath_separator(env: &Env) -> &'static str {
    if env.os == "windows" {
        ";"
    } else {
        ":"
    }
}

/// Replace every `${key}` in `s` from `vars`. Unknown keys are left as-is so a
/// typo is visible instead of silently empty.
pub fn substitute(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                let key = &after[..end];
                match vars.get(key) {
                    Some(v) => out.push_str(v),
                    None => {
                        out.push_str("${");
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn build(
    paths: &Paths,
    installed: &Installed,
    profile: &Profile,
    account: &Account,
    java: PathBuf,
    env: &Env,
) -> Result<LaunchCommand> {
    let v = &installed.version;
    let game_dir = paths.profile_dir(&profile.id);
    let sep = classpath_separator(env);

    let mut env = env.clone();
    if profile.resolution.is_some() {
        env.features.insert("has_custom_resolution".into());
    }

    // Classpath: every non-legacy-native library, then the client jar.
    let mut cp: Vec<String> = Vec::new();
    for lib in &v.libraries {
        for r in lib.resolve(&env)? {
            if !r.on_classpath {
                continue;
            }
            let p = paths.libraries().join(&r.path).display().to_string();
            if !cp.contains(&p) {
                cp.push(p);
            }
        }
    }
    cp.push(paths.client_jar(&installed.game_version).display().to_string());
    let classpath = cp.join(sep);

    let (w, h) = profile.resolution.unwrap_or((854, 480));
    let assets_id = v
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| v.assets.clone())
        .unwrap_or_else(|| "legacy".into());

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", account.username.clone());
    vars.insert("version_name", v.id.clone());
    vars.insert("game_directory", game_dir.display().to_string());
    vars.insert("assets_root", paths.assets().display().to_string());
    vars.insert("game_assets", paths.assets().display().to_string());
    vars.insert("assets_index_name", assets_id);
    vars.insert("auth_uuid", account.uuid.clone());
    vars.insert("auth_access_token", account.access_token.clone());
    vars.insert("auth_session", account.access_token.clone());
    vars.insert("auth_xuid", account.xuid.clone().unwrap_or_default());
    vars.insert("clientid", account.client_id.clone().unwrap_or_default());
    vars.insert("user_type", "msa".into());
    vars.insert("user_properties", "{}".into());
    vars.insert("version_type", v.kind.clone().unwrap_or_else(|| "release".into()));
    vars.insert("natives_directory", paths.natives(&v.id).display().to_string());
    vars.insert("launcher_name", "zmtq-launcher".into());
    vars.insert("launcher_version", crate::LAUNCHER_VERSION.into());
    vars.insert("classpath", classpath);
    vars.insert("classpath_separator", sep.into());
    vars.insert("library_directory", paths.libraries().display().to_string());
    vars.insert("resolution_width", w.to_string());
    vars.insert("resolution_height", h.to_string());

    let mut args: Vec<String> = Vec::new();

    // Memory + GC first so user args can still override them.
    let ram = profile.ram_mb.max(1024);
    args.push(format!("-Xmx{ram}M"));
    args.push(format!("-Xms{}M", (ram / 2).max(512)));
    args.extend(presets::jvm_flags(profile.preset.as_deref(), ram, v.java_major()));
    args.extend(profile.jvm_args.iter().cloned());

    // Version JVM args (or the legacy defaults for 1.8.9-era JSON).
    match &v.arguments {
        Some(a) if !a.jvm.is_empty() => {
            for arg in &a.jvm {
                for s in arg.resolve(&env) {
                    args.push(substitute(&s, &vars));
                }
            }
        }
        _ => {
            for s in [
                "-Djava.library.path=${natives_directory}",
                "-Dminecraft.launcher.brand=${launcher_name}",
                "-Dminecraft.launcher.version=${launcher_version}",
                "-cp",
                "${classpath}",
            ] {
                args.push(substitute(s, &vars));
            }
        }
    }

    if let Some(lc) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let cfg = paths.assets().join("log_configs").join(lc.file.id_or_name());
        let mut lv = vars.clone();
        lv.insert("path", cfg.display().to_string());
        args.push(substitute(&lc.argument, &lv));
    }

    args.push(v.main_class.clone().unwrap_or_else(|| "net.minecraft.client.main.Main".into()));

    match (&v.arguments, &v.minecraft_arguments) {
        (Some(a), _) if !a.game.is_empty() => {
            for arg in &a.game {
                for s in arg.resolve(&env) {
                    args.push(substitute(&s, &vars));
                }
            }
        }
        (_, Some(legacy)) => {
            for s in legacy.split_whitespace() {
                args.push(substitute(s, &vars));
            }
            if profile.resolution.is_some() {
                args.extend(["--width".into(), w.to_string(), "--height".into(), h.to_string()]);
            }
        }
        _ => {}
    }

    // Strip quick-play / demo leftovers whose values we never set.
    args = strip_unset(args);

    Ok(LaunchCommand {
        java,
        args,
        cwd: game_dir,
    })
}

/// Remove `--flag ${unset}` pairs left over from optional features.
fn strip_unset(args: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(args.len());
    for a in args {
        if a.contains("${") {
            if out.last().is_some_and(|p| p.starts_with("--")) {
                out.pop();
            }
            continue;
        }
        out.push(a);
    }
    out
}

/// Outcome of a game session.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SessionResult {
    pub exit_code: Option<i32>,
    pub log_file: PathBuf,
    pub crash: Option<CrashReport>,
}

/// Run the game, stream every log line to `on_line`, and wait for exit.
///
/// Waiting is event based (`child.wait()`), never a polling loop.
pub async fn run(
    cmd: &LaunchCommand,
    on_line: impl Fn(&str) + Send + Sync + 'static,
) -> Result<SessionResult> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::process::Command;

    let logs = cmd.cwd.join("logs");
    std::fs::create_dir_all(&logs).at(&logs)?;
    let log_file = logs.join("zmtq-launcher-session.log");
    let started = std::time::SystemTime::now();

    let mut child = Command::new(&cmd.java)
        .args(&cmd.args)
        .current_dir(&cmd.cwd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(false)
        .spawn()
        .at(&cmd.java)?;

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    for stream in [Box::new(stdout) as Box<dyn tokio::io::AsyncRead + Unpin + Send>, Box::new(stderr)] {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stream).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = tx.send(l);
            }
        });
    }
    drop(tx);

    let mut file = tokio::fs::File::create(&log_file).await.at(&log_file)?;
    let mut tail: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    while let Some(line) = rx.recv().await {
        on_line(&line);
        let _ = file.write_all(line.as_bytes()).await;
        let _ = file.write_all(b"\n").await;
        tail.push_back(line);
        if tail.len() > 4000 {
            tail.pop_front();
        }
    }
    let status = child.wait().await.at(&cmd.java)?;
    let code = status.code();

    let crash = if code == Some(0) {
        None
    } else {
        let mut text: String = tail.into_iter().collect::<Vec<_>>().join("\n");
        let newest = crash::newest_crash_report(&cmd.cwd.join("crash-reports"), started);
        if let Some(p) = &newest {
            if let Ok(s) = std::fs::read_to_string(p) {
                text.push('\n');
                text.push_str(&s);
            }
        }
        let mut r = crash::analyze(&text);
        r.crash_report_file = newest;
        r.log_file = Some(log_file.clone());
        Some(r)
    };
    Ok(SessionResult {
        exit_code: code,
        log_file,
        crash,
    })
}

#[allow(dead_code)]
fn _assert_arg_type(_: &Argument) {}
