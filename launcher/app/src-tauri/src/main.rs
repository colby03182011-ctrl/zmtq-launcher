//! Zmtq Launcher desktop shell: Tauri commands over `zmtq-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use zmtq_core::auth::{Account, DeviceCode, FileTokenStore, MicrosoftAuth, TokenStore};
use zmtq_core::download::{Downloader, Progress, ProgressFn};
use zmtq_core::install::Installer;
use zmtq_core::modrinth::{self, InstalledMod, Modrinth};
use zmtq_core::mojang::Env;
use zmtq_core::paths::Paths;
use zmtq_core::profile::{Loader, Profile, ProfileStore};
use zmtq_core::settings::Settings;
use zmtq_core::{java, launch, presets};

type Res<T> = Result<T, String>;
fn e<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

// ---------------------------------------------------------------- tokens ---

/// Windows Credential Manager on Windows; an owner-only file elsewhere.
fn token_store(paths: &Paths) -> Box<dyn TokenStore> {
    #[cfg(windows)]
    {
        let _ = paths;
        Box::new(KeyringStore)
    }
    #[cfg(not(windows))]
    {
        Box::new(FileTokenStore { path: paths.accounts_file() })
    }
}

#[cfg(windows)]
struct KeyringStore;
#[cfg(windows)]
impl TokenStore for KeyringStore {
    fn get(&self, uuid: &str) -> Option<String> {
        keyring::Entry::new("ZmtqLauncher", uuid).ok()?.get_password().ok()
    }
    fn set(&self, uuid: &str, token: &str) -> zmtq_core::Result<()> {
        keyring::Entry::new("ZmtqLauncher", uuid)
            .and_then(|k| k.set_password(token))
            .map_err(|x| zmtq_core::Error::Auth(x.to_string()))
    }
    fn remove(&self, uuid: &str) -> zmtq_core::Result<()> {
        if let Ok(k) = keyring::Entry::new("ZmtqLauncher", uuid) {
            let _ = k.delete_credential();
        }
        Ok(())
    }
}
#[allow(dead_code)]
fn _keep(_: FileTokenStore) {}

/// Public account info (no tokens) shown in the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccountMeta {
    username: String,
    uuid: String,
    skin_url: Option<String>,
    cape_url: Option<String>,
}

fn meta_file(paths: &Paths) -> PathBuf {
    paths.root().join("accounts-meta.json")
}
fn load_meta(paths: &Paths) -> Vec<AccountMeta> {
    std::fs::read(meta_file(paths)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save_meta(paths: &Paths, m: &[AccountMeta]) -> Res<()> {
    std::fs::create_dir_all(paths.root()).map_err(e)?;
    std::fs::write(meta_file(paths), serde_json::to_vec_pretty(m).map_err(e)?).map_err(e)
}

// ----------------------------------------------------------------- state ---

struct AppState {
    paths: Paths,
    dl: Arc<Downloader>,
    pending_login: Mutex<Option<DeviceCode>>,
    running: Arc<AtomicBool>,
}

impl AppState {
    fn new() -> Self {
        let paths = Paths::new(Paths::default_root());
        let settings = Settings::load(&paths);
        let dl = Downloader::new(zmtq_core::http_client()).concurrency(settings.max_concurrent_downloads);
        Self { paths, dl: Arc::new(dl), pending_login: Mutex::new(None), running: Arc::new(AtomicBool::new(false)) }
    }
    fn store(&self) -> ProfileStore {
        ProfileStore::new(self.paths.clone())
    }
    fn settings(&self) -> Settings {
        Settings::load(&self.paths)
    }
}

// -------------------------------------------------------------- profiles ---

#[tauri::command]
async fn list_profiles(s: State<'_, AppState>) -> Res<Vec<Profile>> {
    s.store().list().map_err(e)
}

#[tauri::command]
async fn create_profile(s: State<'_, AppState>, name: String, game_version: String, loader: Loader) -> Res<Profile> {
    let st = s.store();
    let mut p = st.create(&name, &game_version, loader).map_err(e)?;
    let set = s.settings();
    p.ram_mb = set.default_ram_mb;
    p.jvm_args = set.default_jvm_args.clone();
    p.java_path = set.default_java.clone();
    p.resolution = set.default_resolution;
    st.save(&p).map_err(e)?;
    Ok(p)
}

#[tauri::command]
async fn update_profile(s: State<'_, AppState>, profile: Profile) -> Res<Profile> {
    let st = s.store();
    let current = st.get(&profile.id).map_err(e)?;
    // Version, loader and timestamps can't be changed from the editor.
    let p = Profile {
        game_version: current.game_version,
        loader: current.loader,
        loader_version: current.loader_version,
        created: current.created,
        last_played: current.last_played,
        ..profile
    };
    if p.name.trim().is_empty() {
        return Err("profile name is empty".into());
    }
    st.save(&p).map_err(e)?;
    Ok(p)
}

#[tauri::command]
async fn rename_profile(s: State<'_, AppState>, id: String, name: String) -> Res<Profile> {
    s.store().rename(&id, &name).map_err(e)
}

#[tauri::command]
async fn duplicate_profile(s: State<'_, AppState>, id: String, name: String) -> Res<Profile> {
    s.store().duplicate(&id, &name).map_err(e)
}

#[tauri::command]
async fn delete_profile(s: State<'_, AppState>, id: String, confirm_id: String) -> Res<()> {
    s.store().delete(&id, &confirm_id).map_err(e)
}

#[tauri::command]
async fn export_profile(app: AppHandle, s: State<'_, AppState>, id: String, include_saves: bool) -> Res<Option<String>> {
    let p = s.store().get(&id).map_err(e)?;
    let picked = app
        .dialog()
        .file()
        .set_file_name(format!("{}.zmtqprofile", p.id))
        .add_filter("Zmtq profile", &["zmtqprofile"])
        .blocking_save_file();
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
    s.store().export(&id, &path, include_saves).map_err(e)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
async fn import_profile(app: AppHandle, s: State<'_, AppState>) -> Res<Option<Profile>> {
    let picked = app
        .dialog()
        .file()
        .add_filter("Profiles and modpacks", &["zmtqprofile", "mrpack"])
        .blocking_pick_file();
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let p = if path.extension().is_some_and(|x| x == "mrpack") {
        modrinth::import_mrpack(&s.paths, &s.dl, &path).await.map_err(e)?
    } else {
        s.store().import(&path).map_err(e)?
    };
    Ok(Some(p))
}

#[tauri::command]
async fn open_profile_folder(app: AppHandle, s: State<'_, AppState>, id: String) -> Res<()> {
    let dir = s.store().game_dir(&id);
    app.opener().open_path(dir.display().to_string(), None::<&str>).map_err(e)
}

#[tauri::command]
async fn game_versions(s: State<'_, AppState>, releases_only: bool) -> Res<Vec<String>> {
    let inst = Installer { paths: &s.paths, dl: &s.dl, env: Env::current() };
    let m = inst.manifest().await.map_err(e)?;
    Ok(m.versions
        .iter()
        .filter(|v| !releases_only || v.kind == "release")
        .map(|v| v.id.clone())
        .collect())
}

#[tauri::command]
async fn repair_profile(s: State<'_, AppState>, id: String) -> Res<()> {
    let st = s.store();
    let mut p = st.get(&id).map_err(e)?;
    Installer { paths: &s.paths, dl: &s.dl, env: Env::current() }.install(&mut p, None).await.map_err(e)?;
    st.save(&p).map_err(e)
}

// -------------------------------------------------------------- settings ---

#[tauri::command]
async fn get_settings(s: State<'_, AppState>) -> Res<Settings> {
    Ok(s.settings())
}

#[tauri::command]
async fn save_settings(s: State<'_, AppState>, settings: Settings) -> Res<()> {
    settings.save(&s.paths).map_err(e)
}

#[tauri::command]
async fn list_presets() -> Res<Vec<serde_json::Value>> {
    Ok(presets::PRESETS
        .iter()
        .map(|p| serde_json::json!({"id": p.id, "name": p.name, "description": p.description, "mods": p.mods}))
        .collect())
}

#[derive(Serialize)]
struct InstallResult {
    installed: Vec<InstalledMod>,
    unavailable: Vec<String>,
    warnings: Vec<String>,
}

async fn install_projects(s: &AppState, id: &str, projects: Vec<String>) -> Res<InstallResult> {
    let st = s.store();
    let p = st.get(id).map_err(e)?;
    if p.loader == Loader::Vanilla {
        return Err("Vanilla profiles can't load mods. Create a Fabric profile.".into());
    }
    let gd = st.game_dir(id);
    let lock = modrinth::ModLock::load(&gd);
    let src = Modrinth { dl: &s.dl };
    let r = modrinth::resolve(&src, &projects, &lock.projects(), &p.game_version, p.loader.as_str())
        .await
        .map_err(e)?;
    let installed = modrinth::install_versions(&s.dl, &gd, &r.versions).await.map_err(e)?;
    Ok(InstallResult { installed, unavailable: r.unavailable, warnings: r.warnings })
}

#[tauri::command]
async fn apply_preset(s: State<'_, AppState>, id: String, preset: String) -> Res<InstallResult> {
    let pr = presets::get(&preset).ok_or("unknown preset")?;
    let mods: Vec<String> = presets::mods_for(Some(&preset)).iter().map(|x| x.to_string()).collect();
    let res = install_projects(&s, &id, mods).await?;
    let st = s.store();
    let mut p = st.get(&id).map_err(e)?;
    presets::apply_options(&st.game_dir(&id), pr).map_err(e)?;
    p.preset = Some(preset);
    st.save(&p).map_err(e)?;
    Ok(res)
}

// ------------------------------------------------------------------ mods ---

#[tauri::command]
async fn search_mods(s: State<'_, AppState>, query: String, game_version: String, loader: String, project_type: String) -> Res<modrinth::SearchResult> {
    Modrinth { dl: &s.dl }.search(&query, &game_version, &loader, &project_type, 0).await.map_err(e)
}

#[tauri::command]
async fn install_mods(s: State<'_, AppState>, id: String, projects: Vec<String>) -> Res<InstallResult> {
    install_projects(&s, &id, projects).await
}

#[tauri::command]
async fn list_mods(s: State<'_, AppState>, id: String) -> Res<Vec<InstalledMod>> {
    let gd = s.store().game_dir(&id);
    let mut lock = modrinth::ModLock::load(&gd);
    // Also show jars the user dropped into the folder by hand.
    if let Ok(rd) = std::fs::read_dir(gd.join("mods")) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let (file, enabled) = match name.strip_suffix(".disabled") {
                Some(f) => (f.to_string(), false),
                None => (name.clone(), true),
            };
            if file.ends_with(".jar") && !lock.mods.iter().any(|m| m.file_name == file) {
                lock.mods.push(InstalledMod {
                    file_name: file,
                    sha1: String::new(),
                    project_id: None,
                    version_id: None,
                    version_number: None,
                    title: None,
                    source: "manual".into(),
                    enabled,
                });
            }
        }
    }
    lock.mods.sort_by(|a, b| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()));
    Ok(lock.mods)
}

#[tauri::command]
async fn toggle_mod(s: State<'_, AppState>, id: String, file_name: String, enabled: bool) -> Res<()> {
    modrinth::set_enabled(&s.store().game_dir(&id), &file_name, enabled).map_err(e)
}

#[tauri::command]
async fn remove_mod(s: State<'_, AppState>, id: String, file_name: String) -> Res<()> {
    modrinth::remove(&s.store().game_dir(&id), &file_name).map_err(e)
}

#[tauri::command]
async fn import_local_mod(app: AppHandle, s: State<'_, AppState>, id: String) -> Res<Option<modrinth::LocalModInfo>> {
    let picked = app.dialog().file().add_filter("Mod jar", &["jar"]).blocking_pick_file();
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let p = s.store().get(&id).map_err(e)?;
    let info = modrinth::inspect_local(&path, &p.game_version).map_err(e)?;
    modrinth::import_local(&s.store().game_dir(&id), &path).map_err(e)?;
    Ok(Some(info))
}

#[tauri::command]
async fn check_mod_updates(s: State<'_, AppState>, id: String) -> Res<HashMap<String, String>> {
    let st = s.store();
    let p = st.get(&id).map_err(e)?;
    let lock = modrinth::ModLock::load(&st.game_dir(&id));
    let hashes: Vec<String> = lock.mods.iter().filter(|m| !m.sha1.is_empty()).map(|m| m.sha1.clone()).collect();
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let updates = Modrinth { dl: &s.dl }.check_updates(&hashes, &p.game_version, p.loader.as_str()).await.map_err(e)?;
    Ok(lock
        .mods
        .iter()
        .filter_map(|m| {
            let v = updates.get(&m.sha1)?;
            (Some(&v.id) != m.version_id.as_ref()).then(|| (m.sha1.clone(), v.version_number.clone()))
        })
        .collect())
}

// -------------------------------------------------------------- accounts ---

#[tauri::command]
async fn list_accounts(s: State<'_, AppState>) -> Res<Vec<AccountMeta>> {
    Ok(load_meta(&s.paths))
}

#[tauri::command]
async fn login_start(s: State<'_, AppState>) -> Res<DeviceCode> {
    let auth = MicrosoftAuth::new(zmtq_core::http_client(), s.settings().microsoft_client_id).map_err(e)?;
    let code = auth.start_device_code().await.map_err(e)?;
    *s.pending_login.lock().unwrap() = Some(code.clone());
    Ok(code)
}

#[tauri::command]
async fn login_finish(s: State<'_, AppState>) -> Res<AccountMeta> {
    let code = s.pending_login.lock().unwrap().take().ok_or("no sign-in in progress")?;
    let auth = MicrosoftAuth::new(zmtq_core::http_client(), s.settings().microsoft_client_id).map_err(e)?;
    let (acc, refresh) = auth.finish_device_code(&code).await.map_err(e)?;
    token_store(&s.paths).set(&acc.uuid, &refresh).map_err(e)?;
    let meta = AccountMeta { username: acc.username, uuid: acc.uuid, skin_url: acc.skin_url, cape_url: acc.cape_url };
    let mut all = load_meta(&s.paths);
    all.retain(|m| m.uuid != meta.uuid);
    all.insert(0, meta.clone());
    save_meta(&s.paths, &all)?;
    Ok(meta)
}

#[tauri::command]
async fn logout(s: State<'_, AppState>, uuid: String) -> Res<()> {
    token_store(&s.paths).remove(&uuid).map_err(e)?;
    let mut all = load_meta(&s.paths);
    all.retain(|m| m.uuid != uuid);
    save_meta(&s.paths, &all)
}

async fn fresh_account(paths: &Paths, uuid: &str) -> Res<Account> {
    let tokens = token_store(paths);
    let refresh = tokens.get(uuid).ok_or("Your sign-in expired. Please sign in again.")?;
    let auth = MicrosoftAuth::new(zmtq_core::http_client(), Settings::load(paths).microsoft_client_id).map_err(e)?;
    let (acc, new_refresh) = auth.refresh(&refresh).await.map_err(e)?;
    tokens.set(uuid, &new_refresh).map_err(e)?;
    Ok(acc)
}

// ---------------------------------------------------------------- launch ---

#[tauri::command]
async fn detect_java(s: State<'_, AppState>) -> Res<Vec<java::JavaInstall>> {
    let paths = s.paths.clone();
    tauri::async_runtime::spawn_blocking(move || java::detect_all(&paths)).await.map_err(e)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExit {
    profile_id: String,
    exit_code: Option<i32>,
    log_file: String,
    crash: Option<zmtq_core::crash::CrashReport>,
}

/// Starts the launch in the background and returns at once; progress, log
/// lines and the exit arrive as events.
#[tauri::command]
async fn launch(app: AppHandle, s: State<'_, AppState>, id: String, uuid: String) -> Res<()> {
    if s.running.swap(true, Ordering::SeqCst) {
        return Err("A game is already starting or running.".into());
    }
    let paths = s.paths.clone();
    let dl = s.dl.clone();
    let running = s.running.clone();
    tauri::async_runtime::spawn(async move {
        let result = run_game(&app, &paths, &dl, &id, &uuid).await;
        running.store(false, Ordering::SeqCst);
        match result {
            Ok(exit) => {
                let _ = app.emit("game-exit", exit);
            }
            Err(msg) => {
                let _ = app.emit("game-log", format!("[Zmtq Launcher] {msg}"));
                let _ = app.emit("game-exit", GameExit { profile_id: id, exit_code: None, log_file: String::new(), crash: None });
                let _ = app.emit("launch-error", msg);
            }
        }
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.unminimize();
        }
    });
    Ok(())
}

async fn run_game(app: &AppHandle, paths: &Paths, dl: &Downloader, id: &str, uuid: &str) -> Res<GameExit> {
    let store = ProfileStore::new(paths.clone());
    let account = fresh_account(paths, uuid).await?;
    let mut profile = store.get(id).map_err(e)?;

    let a2 = app.clone();
    let progress: ProgressFn = Arc::new(move |p: Progress| {
        let _ = a2.emit("install-progress", p);
    });
    let installed = Installer { paths, dl, env: Env::current() }.install(&mut profile, Some(progress)).await.map_err(e)?;
    store.save(&profile).map_err(e)?;

    let major = installed.version.java_major();
    let java_path = match &profile.java_path {
        Some(j) if j.exists() => j.clone(),
        _ => match java::find(paths, major) {
            Some(j) => j.path,
            None => {
                let _ = app.emit("game-log", format!("[Zmtq Launcher] Installing Java {major}…"));
                let comp = installed
                    .version
                    .java_version
                    .as_ref()
                    .map(|j| j.component.clone())
                    .unwrap_or_else(|| "java-runtime-delta".into());
                java::install_mojang_runtime(paths, dl, &comp).await.map_err(e)?.path
            }
        },
    };

    let cmd = launch::build(paths, &installed, &profile, &account, java_path, &Env::current()).map_err(e)?;
    let _ = app.emit("game-log", format!("[Zmtq Launcher] {}", cmd.redacted(&account.access_token)));
    store.touch_played(id).map_err(e)?;
    let _ = app.emit("game-started", id.to_string());

    if !Settings::load(paths).keep_launcher_open {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.minimize();
        }
    }
    let a3 = app.clone();
    let res = launch::run(&cmd, move |line| {
        let _ = a3.emit("game-log", line.to_string());
    })
    .await
    .map_err(e)?;
    Ok(GameExit {
        profile_id: id.to_string(),
        exit_code: res.exit_code,
        log_file: res.log_file.display().to_string(),
        crash: res.crash,
    })
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            list_profiles,
            create_profile,
            update_profile,
            rename_profile,
            duplicate_profile,
            delete_profile,
            export_profile,
            import_profile,
            open_profile_folder,
            game_versions,
            repair_profile,
            get_settings,
            save_settings,
            list_presets,
            apply_preset,
            search_mods,
            install_mods,
            list_mods,
            toggle_mod,
            remove_mod,
            import_local_mod,
            check_mod_updates,
            list_accounts,
            login_start,
            login_finish,
            logout,
            detect_java,
            launch,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Zmtq Launcher");
}
