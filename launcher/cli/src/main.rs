//! `zmtq` — command-line front end for the launcher core.
//! Handy for scripting and for testing the backend without the GUI.

use std::path::PathBuf;
use std::sync::Arc;
use zmtq_core::auth::{FileTokenStore, MicrosoftAuth, TokenStore};
use zmtq_core::download::Downloader;
use zmtq_core::install::Installer;
use zmtq_core::modrinth::{self, Modrinth};
use zmtq_core::mojang::Env;
use zmtq_core::paths::Paths;
use zmtq_core::profile::{Loader, ProfileStore};
use zmtq_core::settings::Settings;
use zmtq_core::{crash, java, launch, presets};

const HELP: &str = "Zmtq Launcher CLI

USAGE: zmtq <command> [args]

  profiles                              list profiles
  create <name> <mc-version> [fabric|vanilla]
  rename <id> <new name>
  duplicate <id> <new name>
  delete <id> --confirm <id>
  export <id> <file.zmtqprofile> [--saves]
  import <file.zmtqprofile|file.mrpack>
  install <id>                          download/verify game files
  preset <id> <low-end|balanced|pvp|quality>   install optimization mods + apply settings
  search <query> [mc-version]           search Modrinth mods (Fabric)
  add <id> <modrinth-slug>...           install mods with dependencies
  mods <id>                             list installed mods
  toggle <id> <file.jar> <on|off>
  login                                 Microsoft sign-in (device code)
  launch <id>                           sign in from saved token and play
  java                                  list detected Java runtimes
  analyze <log-file>                    explain a crash log

Data folder: set ZMTQ_HOME to override (default: your app-data folder).";

fn paths() -> Paths {
    Paths::new(std::env::var_os("ZMTQ_HOME").map(PathBuf::from).unwrap_or_else(Paths::default_root))
}

fn die(msg: impl std::fmt::Display) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1)
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(args).await {
        die(e)
    }
}

async fn run(args: Vec<String>) -> zmtq_core::Result<()> {
    let paths = paths();
    let settings = Settings::load(&paths);
    let store = ProfileStore::new(paths.clone());
    let dl = Downloader::new(zmtq_core::http_client()).concurrency(settings.max_concurrent_downloads);
    let a = |i: usize| args.get(i).map(String::as_str);

    match a(0) {
        None | Some("help" | "-h" | "--help") => println!("{HELP}"),
        Some("profiles") => {
            for p in store.list()? {
                println!("{:<24} {:<24} {} {}", p.id, p.name, p.game_version, p.loader.as_str());
            }
        }
        Some("create") => {
            let (Some(name), Some(v)) = (a(1), a(2)) else { die("usage: create <name> <mc-version> [fabric|vanilla]") };
            let loader = match a(3).unwrap_or("fabric") {
                "vanilla" => Loader::Vanilla,
                "fabric" => Loader::Fabric,
                other => die(format!("unsupported loader {other}")),
            };
            let mut p = store.create(name, v, loader)?;
            p.ram_mb = settings.default_ram_mb;
            store.save(&p)?;
            println!("created {} at {}", p.id, store.game_dir(&p.id).display());
        }
        Some("rename") => {
            let (Some(id), Some(n)) = (a(1), a(2)) else { die("usage: rename <id> <name>") };
            println!("{}", store.rename(id, n)?.name);
        }
        Some("duplicate") => {
            let (Some(id), Some(n)) = (a(1), a(2)) else { die("usage: duplicate <id> <name>") };
            println!("created {}", store.duplicate(id, n)?.id);
        }
        Some("delete") => {
            let (Some(id), Some("--confirm"), Some(c)) = (a(1), a(2), a(3)) else {
                die("deleting removes the profile's saves and mods. Run: delete <id> --confirm <id>")
            };
            store.delete(id, c)?;
            println!("deleted {id}");
        }
        Some("export") => {
            let (Some(id), Some(out)) = (a(1), a(2)) else { die("usage: export <id> <file>") };
            store.export(id, out.as_ref(), args.iter().any(|x| x == "--saves"))?;
            println!("exported to {out}");
        }
        Some("import") => {
            let Some(f) = a(1) else { die("usage: import <file>") };
            let p = if f.ends_with(".mrpack") {
                modrinth::import_mrpack(&paths, &dl, f.as_ref()).await?
            } else {
                store.import(f.as_ref())?
            };
            println!("imported as {} ({})", p.id, p.name);
        }
        Some("install") => {
            let Some(id) = a(1) else { die("usage: install <id>") };
            let mut p = store.get(id)?;
            install_profile(&paths, &dl, &mut p).await?;
            store.save(&p)?;
            println!("\n{} is ready", p.name);
        }
        Some("preset") => {
            let (Some(id), Some(pid)) = (a(1), a(2)) else { die("usage: preset <id> <preset>") };
            let preset = presets::get(pid).unwrap_or_else(|| die(format!("unknown preset {pid}")));
            let mut p = store.get(id)?;
            if p.loader != Loader::Fabric {
                die("optimization mods need a Fabric profile");
            }
            let gd = store.game_dir(id);
            let lock = modrinth::ModLock::load(&gd);
            let wanted: Vec<String> = presets::mods_for(Some(pid)).iter().map(|s| s.to_string()).collect();
            let src = Modrinth { dl: &dl };
            let res = modrinth::resolve(&src, &wanted, &lock.projects(), &p.game_version, "fabric").await?;
            for u in &res.unavailable {
                println!("skipped {u}: no build for {} yet", p.game_version);
            }
            let added = modrinth::install_versions(&dl, &gd, &res.versions).await?;
            for m in &added {
                println!("installed {}", m.file_name);
            }
            presets::apply_options(&gd, preset)?;
            p.preset = Some(pid.into());
            store.save(&p)?;
            println!("applied {} (old options.txt kept as options.txt.zmtq-backup)", preset.name);
        }
        Some("search") => {
            let Some(q) = a(1) else { die("usage: search <query> [mc-version]") };
            let gv = a(2).unwrap_or("1.21.11");
            let r = Modrinth { dl: &dl }.search(q, gv, "fabric", "mod", 0).await?;
            for h in r.hits {
                println!("{:<28} {:>10} dl  {}", h.slug, h.downloads, h.title);
            }
        }
        Some("add") => {
            let Some(id) = a(1) else { die("usage: add <id> <slug>...") };
            let p = store.get(id)?;
            let gd = store.game_dir(id);
            let wanted: Vec<String> = args[2..].to_vec();
            let lock = modrinth::ModLock::load(&gd);
            let res = modrinth::resolve(&Modrinth { dl: &dl }, &wanted, &lock.projects(), &p.game_version, p.loader.as_str()).await?;
            for w in &res.warnings {
                println!("note: {w}");
            }
            for u in &res.unavailable {
                println!("not installed: {u} has no compatible build");
            }
            for m in modrinth::install_versions(&dl, &gd, &res.versions).await? {
                println!("installed {}", m.file_name);
            }
        }
        Some("mods") => {
            let Some(id) = a(1) else { die("usage: mods <id>") };
            for m in modrinth::ModLock::load(&store.game_dir(id)).mods {
                println!("[{}] {:<40} {}", if m.enabled { "on " } else { "off" }, m.file_name, m.version_number.unwrap_or_default());
            }
        }
        Some("toggle") => {
            let (Some(id), Some(f), Some(s)) = (a(1), a(2), a(3)) else { die("usage: toggle <id> <file> <on|off>") };
            modrinth::set_enabled(&store.game_dir(id), f, s == "on")?;
        }
        Some("login") => {
            let auth = MicrosoftAuth::new(zmtq_core::http_client(), settings.microsoft_client_id.clone())?;
            let code = auth.start_device_code().await?;
            println!("{}", code.message);
            let (acc, refresh) = auth.finish_device_code(&code).await?;
            FileTokenStore { path: paths.accounts_file() }.set("default", &refresh)?;
            println!("signed in as {}", acc.username);
        }
        Some("launch") => {
            let Some(id) = a(1) else { die("usage: launch <id>") };
            let tokens = FileTokenStore { path: paths.accounts_file() };
            let refresh = tokens.get("default").unwrap_or_else(|| die("not signed in; run `zmtq login` first"));
            let auth = MicrosoftAuth::new(zmtq_core::http_client(), settings.microsoft_client_id.clone())?;
            let (account, new_refresh) = auth.refresh(&refresh).await?;
            tokens.set("default", &new_refresh)?;

            let mut p = store.get(id)?;
            let installed = install_profile(&paths, &dl, &mut p).await?;
            let major = installed.version.java_major();
            let java_path = match &p.java_path {
                Some(j) => j.clone(),
                None => match java::find(&paths, major) {
                    Some(j) => j.path,
                    None => {
                        let comp = installed.version.java_version.as_ref().map(|j| j.component.clone()).unwrap_or("java-runtime-delta".into());
                        println!("installing Java {major}...");
                        java::install_mojang_runtime(&paths, &dl, &comp).await?.path
                    }
                },
            };
            let cmd = launch::build(&paths, &installed, &p, &account, java_path, &Env::current())?;
            store.touch_played(id)?;
            println!("starting {} as {}", p.name, account.username);
            let res = launch::run(&cmd, |l| println!("{l}")).await?;
            if let Some(c) = res.crash {
                println!("\n== {} ==", c.summary());
                for f in &c.findings {
                    for s in &f.steps {
                        println!("  - {s}");
                    }
                }
                println!("full log: {}", res.log_file.display());
            }
        }
        Some("java") => {
            for j in java::detect_all(&paths) {
                println!("Java {:<3} {:<14} {}", j.major, j.version, j.path.display());
            }
        }
        Some("analyze") => {
            let Some(f) = a(1) else { die("usage: analyze <log>") };
            let text = std::fs::read_to_string(f).unwrap_or_else(|e| die(e));
            let r = crash::analyze(&text);
            println!("{}", serde_json::to_string_pretty(&r.findings).unwrap());
            if r.findings.is_empty() {
                println!("{}", r.summary());
            }
        }
        Some(other) => die(format!("unknown command {other}\n\n{HELP}")),
    }
    Ok(())
}

async fn install_profile(paths: &Paths, dl: &Downloader, p: &mut zmtq_core::profile::Profile) -> zmtq_core::Result<zmtq_core::install::Installed> {
    let installer = Installer { paths, dl, env: Env::current() };
    let progress: zmtq_core::download::ProgressFn = Arc::new(|pr| {
        eprint!("\r  {}/{} files ({} MB)   ", pr.files_done, pr.files_total, pr.bytes_done / 1_048_576);
    });
    installer.install(p, Some(progress)).await
}
