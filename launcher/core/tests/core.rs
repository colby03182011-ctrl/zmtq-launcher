use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::PathBuf;
use zmtq_core::auth::{Account, FileTokenStore, TokenStore};
use zmtq_core::download::{sha1_bytes, Downloader, Job};
use zmtq_core::install::{self, Installed};
use zmtq_core::modrinth::{self, Dependency, Version, VersionFile, VersionSource};
use zmtq_core::mojang::{Env, VersionJson};
use zmtq_core::paths::Paths;
use zmtq_core::profile::{Loader, ProfileStore};
use zmtq_core::{crash, launch, presets};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap()
}
fn vjson(name: &str) -> VersionJson {
    serde_json::from_str(&fixture(name)).unwrap()
}
fn env(os: &str) -> Env {
    Env { os: os.into(), arch: "x86_64".into(), features: HashSet::new() }
}
fn account() -> Account {
    Account {
        username: "zmtq".into(),
        uuid: "0123456789abcdef0123456789abcdef".into(),
        access_token: "SECRET_TOKEN".into(),
        xuid: Some("2535".into()),
        client_id: Some("cid".into()),
        expires_at: 0,
        skin_url: None,
        cape_url: None,
    }
}

// ---------------- version JSON + rules ----------------

#[test]
fn library_rules_pick_platform_natives() {
    let v = vjson("vanilla-1.21.11.json");
    let paths: Vec<String> = v
        .libraries
        .iter()
        .flat_map(|l| l.resolve(&env("windows")).unwrap())
        .map(|r| r.path)
        .collect();
    assert!(paths.iter().any(|p| p.ends_with("lwjgl-3.3.3-natives-windows.jar")));
    assert!(!paths.iter().any(|p| p.contains("natives-linux")));
    assert!(!paths.iter().any(|p| p.contains("objc-bridge")), "osx-only lib must be skipped on windows");
}

#[test]
fn fabric_merge_overrides_asm_and_keeps_vanilla_data() {
    let merged = vjson("fabric-profile.json").merge_onto(vjson("vanilla-1.21.11.json"));
    assert_eq!(merged.id, "fabric-loader-0.18.4-1.21.11");
    assert_eq!(merged.main_class.as_deref(), Some("net.fabricmc.loader.impl.launch.knot.KnotClient"));
    assert_eq!(merged.java_major(), 21);
    assert!(merged.asset_index.is_some());
    let asm: Vec<_> = merged.libraries.iter().filter(|l| l.name.starts_with("org.ow2.asm:asm:")).collect();
    assert_eq!(asm.len(), 1, "fabric's asm must replace vanilla's");
    assert_eq!(asm[0].name, "org.ow2.asm:asm:9.9");
    let jvm = &merged.arguments.as_ref().unwrap().jvm;
    assert!(jvm.len() > 1, "vanilla jvm args kept and fabric's appended");
}

#[test]
fn fabric_maven_library_urls() {
    let v = vjson("fabric-profile.json");
    let r = v.libraries[2].resolve(&env("linux")).unwrap();
    assert_eq!(
        r[0].url.as_deref(),
        Some("https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.18.4/fabric-loader-0.18.4.jar")
    );
}

#[test]
fn legacy_natives_resolve_with_arch() {
    let v = vjson("legacy-1.8.9.json");
    let all: Vec<_> = v.libraries.iter().flat_map(|l| l.resolve(&env("windows")).unwrap()).collect();
    let natives: Vec<_> = all.iter().filter(|r| r.native).collect();
    assert_eq!(natives.len(), 2);
    assert!(natives.iter().all(|n| !n.on_classpath));
    assert!(natives.iter().any(|n| n.path.contains("natives-windows-64")), "${{arch}} expands to 64");
    // lwjgl-platform has no main artifact: only the native jar.
    assert!(!all.iter().any(|r| r.path.ends_with("lwjgl-platform-2.9.4-nightly-20150209.jar")));
}

#[test]
fn install_plan_dedupes_and_targets_shared_store() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path());
    let merged = vjson("fabric-profile.json").merge_onto(vjson("vanilla-1.21.11.json"));
    let jobs = install::plan_jobs(&paths, &merged, "1.21.11", &env("windows")).unwrap();
    let dests: HashSet<_> = jobs.iter().map(|j| j.dest.clone()).collect();
    assert_eq!(dests.len(), jobs.len());
    assert!(jobs.iter().any(|j| j.dest == paths.client_jar("1.21.11")));
    assert!(jobs.iter().any(|j| j.dest == paths.asset_index("29")));
    assert!(jobs.iter().all(|j| j.dest.starts_with(paths.meta())), "installs never write into profiles");
}

// ---------------- launch arguments ----------------

#[test]
fn launch_args_modern_fabric() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path());
    let store = ProfileStore::new(paths.clone());
    let mut p = store.create("PvP 1.21.11", "1.21.11", Loader::Fabric).unwrap();
    p.resolution = Some((1920, 1080));
    p.ram_mb = 6144;
    p.preset = Some("pvp".into());
    let installed = Installed {
        version: vjson("fabric-profile.json").merge_onto(vjson("vanilla-1.21.11.json")),
        game_version: "1.21.11".into(),
    };
    let cmd = launch::build(&paths, &installed, &p, &account(), "java".into(), &env("windows")).unwrap();
    let a = &cmd.args;
    let pos = |s: &str| a.iter().position(|x| x == s).unwrap_or_else(|| panic!("missing {s} in {a:?}"));

    assert!(a.contains(&"-Xmx6144M".to_string()));
    assert!(a.contains(&"-XX:+UseZGC".to_string()), "6 GB on Java 21 uses generational ZGC");
    assert!(pos("-cp") < pos("net.fabricmc.loader.impl.launch.knot.KnotClient"));
    let cp = &a[pos("-cp") + 1];
    assert!(cp.contains("asm-9.9.jar") && !cp.contains("asm-9.6.jar"));
    assert!(cp.contains("lwjgl-3.3.3-natives-windows.jar"));
    assert!(cp.ends_with("1.21.11.jar"));
    assert!(cp.contains(';'), "windows classpath separator");
    assert_eq!(a[pos("--width") + 1], "1920");
    assert!(!a.iter().any(|x| x == "--demo"));
    assert!(!a.iter().any(|x| x.contains("${")), "no unresolved placeholders: {a:?}");
    assert!(!a.iter().any(|x| x == "--quickPlayPath"));
    assert_eq!(a[pos("--gameDir") + 1], paths.profile_dir(&p.id).display().to_string());
    assert!(a.iter().any(|x| x.starts_with("-Dlog4j.configurationFile=")));
    assert!(cmd.redacted("SECRET_TOKEN").contains("<hidden>"));
    assert!(!cmd.redacted("SECRET_TOKEN").contains("SECRET_TOKEN"));
}

#[test]
fn launch_args_legacy_189() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path());
    let store = ProfileStore::new(paths.clone());
    let p = store.create("Hypixel 1.8.9", "1.8.9", Loader::Vanilla).unwrap();
    let installed = Installed { version: vjson("legacy-1.8.9.json"), game_version: "1.8.9".into() };
    let cmd = launch::build(&paths, &installed, &p, &account(), "java".into(), &env("linux")).unwrap();
    let a = &cmd.args;
    assert!(a.iter().any(|x| x.starts_with("-Djava.library.path=")));
    let cp = &a[a.iter().position(|x| x == "-cp").unwrap() + 1];
    assert!(!cp.contains("natives"), "legacy natives are extracted, not on the classpath");
    assert!(cp.contains(':'));
    assert!(a.contains(&"--userType".to_string()) && a.contains(&"msa".to_string()));
    assert!(a.contains(&"-XX:+UseG1GC".to_string()), "Java 8 never gets ZGC");
    assert!(!a.iter().any(|x| x.contains("${")));
}

#[test]
fn substitute_leaves_unknown_keys_visible() {
    let mut vars = std::collections::HashMap::new();
    vars.insert("a", "1".to_string());
    assert_eq!(launch::substitute("x${a}y${b}z", &vars), "x1y${b}z");
    assert_eq!(launch::substitute("open ${a", &vars), "open ${a");
}

// ---------------- profiles ----------------

#[test]
fn profiles_are_isolated_and_safe() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(Paths::new(dir.path()));
    let a = store.create("Survival", "1.21.11", Loader::Fabric).unwrap();
    let b = store.create("Survival", "1.21.11", Loader::Fabric).unwrap();
    assert_ne!(a.id, b.id, "same name gets a new folder, never shares one");
    std::fs::write(store.game_dir(&a.id).join("mods/a.jar"), b"A").unwrap();
    assert!(!store.game_dir(&b.id).join("mods/a.jar").exists());

    // duplicate copies files; editing the copy leaves the original alone
    let c = store.duplicate(&a.id, "Survival copy").unwrap();
    std::fs::write(store.game_dir(&c.id).join("mods/a.jar"), b"C").unwrap();
    assert_eq!(std::fs::read(store.game_dir(&a.id).join("mods/a.jar")).unwrap(), b"A");

    let r = store.rename(&a.id, "Main SMP").unwrap();
    assert_eq!(r.id, a.id);
    assert_eq!(store.get(&a.id).unwrap().name, "Main SMP");

    assert!(store.delete(&b.id, "wrong").is_err(), "unconfirmed delete refused");
    assert!(store.game_dir(&b.id).exists());
    store.delete(&b.id, &b.id).unwrap();
    assert!(!store.game_dir(&b.id).exists());
    assert_eq!(store.list().unwrap().len(), 2);
}

#[test]
fn profile_export_import_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(Paths::new(dir.path()));
    let a = store.create("Export me", "1.21.11", Loader::Fabric).unwrap();
    let gd = store.game_dir(&a.id);
    std::fs::write(gd.join("mods/m.jar"), b"jar").unwrap();
    std::fs::create_dir_all(gd.join("saves/World")).unwrap();
    std::fs::write(gd.join("saves/World/level.dat"), b"x").unwrap();
    std::fs::write(gd.join("logs/latest.log"), b"log").unwrap();
    let out = dir.path().join("p.zmtqprofile");
    store.export(&a.id, &out, false).unwrap();
    let b = store.import(&out).unwrap();
    assert_ne!(a.id, b.id);
    let gb = store.game_dir(&b.id);
    assert_eq!(std::fs::read(gb.join("mods/m.jar")).unwrap(), b"jar");
    assert!(!gb.join("saves/World/level.dat").exists(), "saves excluded unless asked");
    assert!(!gb.join("logs/latest.log").exists());
}

#[test]
fn import_rejects_zip_slip() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(Paths::new(dir.path()));
    let out = dir.path().join("evil.zmtqprofile");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&out).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("profile.json", o).unwrap();
        z.write_all(br#"{"id":"x","name":"Evil","gameVersion":"1.21.11","loader":"fabric"}"#).unwrap();
        z.start_file("../../escaped.txt", o).unwrap();
        z.write_all(b"pwn").unwrap();
        z.finish().unwrap();
    }
    store.import(&out).unwrap();
    assert!(!dir.path().join("escaped.txt").exists());
    assert!(!dir.path().parent().unwrap().join("escaped.txt").exists());
}

// ---------------- downloads (local HTTP server) ----------------

/// Minimal HTTP/1.1 server that serves fixed bodies, so download tests need no internet.
fn serve(routes: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let routes = routes.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                match routes.iter().find(|(p, _)| *p == path) {
                    Some((_, body)) => {
                        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                        let _ = s.write_all(body);
                    }
                    None => {
                        let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            });
        }
    });
    format!("http://{addr}")
}

fn local_client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}

#[tokio::test]
async fn downloads_verify_hashes_and_skip_good_files() {
    let good = b"hello minecraft".to_vec();
    let base = serve(vec![("/good.jar", good.clone()), ("/evil.jar", b"tampered".to_vec())]);
    let dir = tempfile::tempdir().unwrap();
    let dl = Downloader::new(local_client()).concurrency(4);

    let job = Job {
        url: format!("{base}/good.jar"),
        dest: dir.path().join("libs/good.jar"),
        sha1: Some(sha1_bytes(&good)),
        size: Some(good.len() as u64),
    };
    let p = dl.run(vec![job.clone()], None).await.unwrap();
    assert_eq!(p.files_done, 1);
    assert_eq!(std::fs::read(&job.dest).unwrap(), good);
    // second run: nothing downloaded
    assert!(!dl.fetch_one(&job).await.unwrap());

    let bad = Job {
        url: format!("{base}/evil.jar"),
        dest: dir.path().join("libs/evil.jar"),
        sha1: Some(sha1_bytes(&good)),
        size: None,
    };
    let err = dl.fetch_one(&bad).await.unwrap_err();
    assert!(matches!(err, zmtq_core::Error::HashMismatch { .. }));
    assert!(!bad.dest.exists(), "a file with the wrong hash is never kept");
    assert!(!dir.path().join("libs/evil.jar.part").exists());

    let missing = Job { url: format!("{base}/nope"), dest: dir.path().join("nope"), sha1: None, size: None };
    assert!(matches!(dl.fetch_one(&missing).await.unwrap_err(), zmtq_core::Error::Status { status: 404, .. }));
}

// ---------------- modrinth resolution ----------------

struct FakeModrinth(Vec<Version>);

fn ver(project: &str, id: &str, gv: &str, kind: &str, date: &str, deps: &[(&str, &str)]) -> Version {
    Version {
        id: id.into(),
        project_id: project.into(),
        name: format!("{project} {id}"),
        version_number: id.into(),
        version_type: kind.into(),
        game_versions: vec![gv.into()],
        loaders: vec!["fabric".into()],
        dependencies: deps
            .iter()
            .map(|(p, t)| Dependency { version_id: None, project_id: Some(p.to_string()), file_name: None, dependency_type: t.to_string() })
            .collect(),
        files: vec![VersionFile {
            url: format!("https://cdn.modrinth.com/{project}/{id}.jar"),
            filename: format!("{project}-{id}.jar"),
            primary: true,
            size: 1,
            hashes: Default::default(),
        }],
        date_published: date.into(),
    }
}

impl VersionSource for FakeModrinth {
    async fn versions(&self, project: &str, gv: &str, loader: &str) -> zmtq_core::Result<Vec<Version>> {
        Ok(self.0.iter().filter(|v| v.project_id == project && v.game_versions.iter().any(|g| g == gv) && v.loaders.iter().any(|l| l == loader)).cloned().collect())
    }
    async fn version(&self, id: &str) -> zmtq_core::Result<Version> {
        Ok(self.0.iter().find(|v| v.id == id).cloned().unwrap())
    }
}

fn fake() -> FakeModrinth {
    FakeModrinth(vec![
        ver("sodium", "s-old", "1.21.11", "release", "2026-01-01", &[]),
        ver("sodium", "s-new", "1.21.11", "release", "2026-06-01", &[]),
        ver("sodium", "s-beta", "1.21.11", "beta", "2026-07-01", &[]),
        ver("sodium", "s-wrong", "1.21.4", "release", "2026-08-01", &[]),
        ver("sodium-extra", "se1", "1.21.11", "release", "2026-05-01", &[("sodium", "required"), ("reeses", "optional")]),
        ver("fancy", "f1", "1.21.11", "release", "2026-05-01", &[("needs-missing", "required")]),
        ver("rival", "r1", "1.21.11", "release", "2026-05-01", &[("sodium", "incompatible")]),
    ])
}

#[tokio::test]
async fn resolver_prefers_newest_release_and_pulls_required_deps() {
    let r = modrinth::resolve(&fake(), &["sodium-extra".into()], &HashSet::new(), "1.21.11", "fabric").await.unwrap();
    let ids: Vec<_> = r.versions.iter().map(|v| v.id.as_str()).collect();
    assert_eq!(ids, vec!["se1", "s-new"], "newest release, not beta, not other game version");
    assert!(r.warnings.iter().any(|w| w.contains("optional")));
}

#[tokio::test]
async fn resolver_never_installs_something_that_cannot_work() {
    let r = modrinth::resolve(&fake(), &["fancy".into(), "ghost".into()], &HashSet::new(), "1.21.11", "fabric").await.unwrap();
    assert!(r.versions.is_empty());
    assert_eq!(r.unavailable, vec!["fancy".to_string(), "ghost".to_string()]);
}

#[tokio::test]
async fn resolver_reports_incompatibility() {
    let installed: HashSet<String> = ["sodium".to_string()].into();
    let e = modrinth::resolve(&fake(), &["rival".into()], &installed, "1.21.11", "fabric").await.unwrap_err();
    assert!(matches!(e, zmtq_core::Error::Incompatible { .. }));
}

#[test]
fn fabric_version_predicates() {
    use modrinth::predicate_matches as m;
    assert_eq!(m("1.21.11", "1.21.11"), Some(true));
    assert_eq!(m("~1.21.11", "1.21.11"), Some(true));
    assert_eq!(m(">=1.21.6 <1.22", "1.21.11"), Some(true));
    assert_eq!(m("1.21.x", "1.21.11"), Some(true));
    assert_eq!(m("1.21.1", "1.21.11"), Some(false));
    assert_eq!(m("~1.20.4", "1.21.11"), Some(false));
    assert_eq!(m("1.20.4 || 1.21.11", "1.21.11"), Some(true));
    assert_eq!(m("weird^thing", "1.21.11"), None);
}

#[test]
fn local_import_warns_on_wrong_version_and_toggle_keeps_file() {
    let dir = tempfile::tempdir().unwrap();
    let jar = dir.path().join("oldmod.jar");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"{"id":"oldmod","name":"Old Mod","version":"1.0","depends":{"minecraft":"~1.20.4","fabric-api":"*","fabricloader":">=0.15"}}"#).unwrap();
        z.finish().unwrap();
    }
    let info = modrinth::inspect_local(&jar, "1.21.11").unwrap();
    assert_eq!(info.id.as_deref(), Some("oldmod"));
    assert_eq!(info.depends, vec!["fabric-api".to_string()]);
    assert!(info.warnings.iter().any(|w| w.contains("1.20.4")));

    let gd = dir.path().join("profile");
    let m = modrinth::import_local(&gd, &jar).unwrap();
    assert!(jar.exists(), "import copies, never moves the user's file");
    modrinth::set_enabled(&gd, &m.file_name, false).unwrap();
    assert!(gd.join("mods/oldmod.jar.disabled").exists());
    assert!(!modrinth::ModLock::load(&gd).mods[0].enabled);
    modrinth::set_enabled(&gd, &m.file_name, true).unwrap();
    assert!(gd.join("mods/oldmod.jar").exists());
}

#[test]
fn mrpack_validation() {
    let ok: modrinth::MrpackIndex = serde_json::from_str(r#"{
        "formatVersion":1,"game":"minecraft","versionId":"1.0","name":"Pack",
        "dependencies":{"minecraft":"1.21.11","fabric-loader":"0.18.4"},
        "files":[
          {"path":"mods/sodium.jar","hashes":{"sha1":"ab"},"downloads":["https://cdn.modrinth.com/data/x/sodium.jar"],"fileSize":5},
          {"path":"mods/server-only.jar","hashes":{"sha1":"cd"},"env":{"client":"unsupported","server":"required"},"downloads":["https://cdn.modrinth.com/data/y/s.jar"],"fileSize":5}
        ]}"#).unwrap();
    let (jobs, skipped) = modrinth::plan_mrpack(&ok, std::path::Path::new("/p")).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(skipped, vec!["mods/server-only.jar".to_string()]);

    let mut evil = ok.clone();
    evil.files[0].path = "../../windows/system32/x.dll".into();
    assert!(modrinth::plan_mrpack(&evil, std::path::Path::new("/p")).is_err());
    let mut offsite = ok.clone();
    offsite.files[0].downloads = vec!["https://evil.example.com/sodium.jar".into()];
    assert!(modrinth::plan_mrpack(&offsite, std::path::Path::new("/p")).is_err());
}

// ---------------- presets ----------------

#[test]
fn presets_only_touch_their_keys() {
    let merged = presets::merge_options("lang:en_us\nrenderDistance:32\nfov:0.5\n", presets::get("pvp").unwrap().options);
    assert!(merged.contains("lang:en_us") && merged.contains("fov:0.5"));
    assert!(merged.contains("renderDistance:8") && !merged.contains("renderDistance:32"));
    assert!(merged.contains("enableVsync:false"));
}

#[test]
fn preset_mod_lists_and_gc_flags() {
    let m = presets::mods_for(Some("quality"));
    assert!(m.contains(&"sodium") && m.contains(&"iris"));
    assert!(!presets::mods_for(Some("pvp")).contains(&"iris"));
    let low = presets::jvm_flags(Some("low-end"), 8192, 21);
    assert!(low.iter().any(|f| f == "-XX:+UseG1GC"));
    let hi = presets::jvm_flags(Some("pvp"), 8192, 25);
    assert!(hi.contains(&"-XX:+UseZGC".to_string()) && !hi.iter().any(|f| f == "-XX:+ZGenerational"));
    assert!(!hi.iter().any(|f| f.contains("System.gc") || f == "-XX:+ExplicitGCInvokesConcurrent"));
}

// ---------------- crash analysis ----------------

#[test]
fn crash_analysis_recognises_common_failures() {
    let r = crash::analyze(&fixture("crash-fabric-incompatible.log"));
    assert_eq!(r.findings[0].kind, crash::CrashKind::IncompatibleMod);
    assert!(r.findings[0].mods.contains(&"sodium".to_string()));
    assert_eq!(crash::analyze(&fixture("crash-oom.log")).findings[0].kind, crash::CrashKind::OutOfMemory);
    let j = crash::analyze(&fixture("crash-jvm-arg.log"));
    assert_eq!(j.findings[0].kind, crash::CrashKind::InvalidJvmArgument);
    assert!(j.findings[0].detail.contains("ZGenerational"));
    assert!(crash::analyze("all good").findings.is_empty());
}

/// End to end: run a real JVM through `launch::run`, have it "crash" with an
/// OutOfMemoryError, and check the launcher captures and explains it.
#[tokio::test]
async fn run_captures_logs_and_explains_crash() {
    if std::process::Command::new("javac").arg("-version").output().is_err() {
        eprintln!("javac not found, skipping");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("FakeGame.java");
    std::fs::write(&src, r#"public class FakeGame { public static void main(String[] a) {
        System.out.println("[Render thread/INFO]: Setting user: " + a[0]);
        System.err.println("java.lang.OutOfMemoryError: Java heap space");
        System.exit(-1); } }"#).unwrap();
    assert!(std::process::Command::new("javac").arg(&src).status().unwrap().success());

    let game_dir = dir.path().join("game");
    std::fs::create_dir_all(game_dir.join("crash-reports")).unwrap();
    let cmd = launch::LaunchCommand {
        java: "java".into(),
        args: vec!["-cp".into(), dir.path().display().to_string(), "FakeGame".into(), "zmtq".into()],
        cwd: game_dir.clone(),
    };
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let s2 = seen.clone();
    let res = launch::run(&cmd, move |l| s2.lock().unwrap().push(l.to_string())).await.unwrap();
    assert_ne!(res.exit_code, Some(0));
    assert!(seen.lock().unwrap().iter().any(|l| l.contains("Setting user: zmtq")));
    let crash = res.crash.unwrap();
    assert_eq!(crash.findings[0].kind, crash::CrashKind::OutOfMemory);
    assert!(std::fs::read_to_string(res.log_file).unwrap().contains("OutOfMemoryError"), "original log preserved");
}

#[test]
fn token_store_keeps_only_refresh_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let s = FileTokenStore { path: dir.path().join("accounts.json") };
    s.set("uuid1", "refresh-abc").unwrap();
    assert_eq!(s.get("uuid1").as_deref(), Some("refresh-abc"));
    s.remove("uuid1").unwrap();
    assert!(s.get("uuid1").is_none());
    // Account serialization never writes the access token.
    let json = serde_json::to_string(&account()).unwrap();
    assert!(!json.contains("SECRET_TOKEN"));
}
