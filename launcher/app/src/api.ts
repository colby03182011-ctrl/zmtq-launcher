// Typed bridge to the Rust backend (Tauri commands in src-tauri/src/main.rs).
// When the page runs in a normal browser (npm run dev without Tauri) a small
// in-memory mock answers instead, so the UI can be designed without the backend.

import type { Event, UnlistenFn } from "@tauri-apps/api/event";

export type Loader = "vanilla" | "fabric" | "forge";

export interface Profile {
  id: string;
  name: string;
  gameVersion: string;
  loader: Loader;
  loaderVersion?: string | null;
  javaPath?: string | null;
  ramMb: number;
  jvmArgs: string[];
  resolution?: [number, number] | null;
  icon?: string | null;
  banner?: string | null;
  preset?: string | null;
  created: number;
  lastPlayed?: number | null;
}

export interface Settings {
  theme: string;
  accent: string;
  windowWidth: number;
  windowHeight: number;
  language: string;
  defaultRamMb: number;
  defaultJava?: string | null;
  defaultJvmArgs: string[];
  defaultResolution?: [number, number] | null;
  gameDir?: string | null;
  downloadDir?: string | null;
  autoUpdate: boolean;
  maxConcurrentDownloads: number;
  microsoftClientId: string;
  keepLauncherOpen: boolean;
  verboseLogging: boolean;
}

export interface Preset { id: string; name: string; description: string; mods: string[] }
export interface SearchHit { project_id: string; slug: string; title: string; description: string; author: string; downloads: number; icon_url?: string | null; license?: string | null }
export interface InstalledMod { fileName: string; sha1: string; projectId?: string | null; versionNumber?: string | null; title?: string | null; source: string; enabled: boolean }
export interface InstallResult { installed: InstalledMod[]; unavailable: string[]; warnings: string[] }
export interface Account { username: string; uuid: string; skinUrl?: string | null; capeUrl?: string | null }
export interface DeviceCode { user_code: string; verification_uri: string; message: string; expires_in: number }
export interface JavaInstall { path: string; major: number; version: string }
export interface Progress { files_done: number; files_total: number; bytes_done: number; bytes_total: number; skipped: number }
export interface Finding { kind: string; title: string; detail: string; steps: string[]; mods: string[] }
export interface GameExit { profileId: string; exitCode: number | null; logFile: string; crash?: { findings: Finding[]; crash_report_file?: string | null; log_file?: string | null } | null }
export interface LocalModInfo { id?: string | null; name?: string | null; version?: string | null; minecraft_requirement?: string | null; depends: string[]; warnings: string[] }

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  return mock(cmd, args ?? {}) as Promise<T>;
}

export async function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  if (inTauri) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(event, (e: Event<T>) => cb(e.payload));
  }
  mockListeners[event] = [...(mockListeners[event] ?? []), cb as (p: unknown) => void];
  return () => { mockListeners[event] = (mockListeners[event] ?? []).filter((f) => f !== cb); };
}

export const api = {
  profiles: () => call<Profile[]>("list_profiles"),
  createProfile: (name: string, gameVersion: string, loader: Loader) => call<Profile>("create_profile", { name, gameVersion, loader }),
  updateProfile: (profile: Profile) => call<Profile>("update_profile", { profile }),
  renameProfile: (id: string, name: string) => call<Profile>("rename_profile", { id, name }),
  duplicateProfile: (id: string, name: string) => call<Profile>("duplicate_profile", { id, name }),
  deleteProfile: (id: string, confirmId: string) => call<void>("delete_profile", { id, confirmId }),
  exportProfile: (id: string, includeSaves: boolean) => call<string | null>("export_profile", { id, includeSaves }),
  importProfile: () => call<Profile | null>("import_profile"),
  openFolder: (id: string) => call<void>("open_profile_folder", { id }),
  gameVersions: (releasesOnly: boolean) => call<string[]>("game_versions", { releasesOnly }),

  settings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  presets: () => call<Preset[]>("list_presets"),
  applyPreset: (id: string, preset: string) => call<InstallResult>("apply_preset", { id, preset }),

  searchMods: (query: string, gameVersion: string, loader: string, projectType = "mod") =>
    call<{ hits: SearchHit[]; total_hits: number }>("search_mods", { query, gameVersion, loader, projectType }),
  installMods: (id: string, projects: string[]) => call<InstallResult>("install_mods", { id, projects }),
  listMods: (id: string) => call<InstalledMod[]>("list_mods", { id }),
  toggleMod: (id: string, fileName: string, enabled: boolean) => call<void>("toggle_mod", { id, fileName, enabled }),
  removeMod: (id: string, fileName: string) => call<void>("remove_mod", { id, fileName }),
  importLocalMod: (id: string) => call<LocalModInfo | null>("import_local_mod", { id }),
  checkUpdates: (id: string) => call<Record<string, string>>("check_mod_updates", { id }),

  accounts: () => call<Account[]>("list_accounts"),
  loginStart: () => call<DeviceCode>("login_start"),
  loginFinish: () => call<Account>("login_finish"),
  logout: (uuid: string) => call<void>("logout", { uuid }),

  detectJava: () => call<JavaInstall[]>("detect_java"),
  launch: (id: string, uuid: string) => call<void>("launch", { id, uuid }),
  repair: (id: string) => call<void>("repair_profile", { id }),
};

// ------------------------------------------------------------------ mock ---

const mockListeners: Record<string, ((p: unknown) => void)[]> = {};
const emit = (e: string, p: unknown) => (mockListeners[e] ?? []).forEach((f) => f(p));
const now = () => Math.floor(Date.now() / 1000);
let mockProfiles: Profile[] = [
  { id: "pvp-1-21-11", name: "PvP 1.21.11", gameVersion: "1.21.11", loader: "fabric", ramMb: 4096, jvmArgs: [], preset: "pvp", created: now() - 9000, lastPlayed: now() - 600, icon: "sword" },
  { id: "survival", name: "Survival", gameVersion: "1.21.11", loader: "fabric", ramMb: 6144, jvmArgs: [], preset: "quality", created: now() - 90000, icon: "grass" },
  { id: "hypixel-1-8-9", name: "Hypixel 1.8.9", gameVersion: "1.8.9", loader: "vanilla", ramMb: 3072, jvmArgs: [], preset: "balanced", created: now() - 190000, icon: "bed" },
];
let mockSettings: Settings = { theme: "midnight", accent: "#9B5CFF", windowWidth: 1180, windowHeight: 720, language: "en", defaultRamMb: 4096, defaultJvmArgs: [], autoUpdate: true, maxConcurrentDownloads: 16, microsoftClientId: "", keepLauncherOpen: false, verboseLogging: false };
const mockMods: Record<string, InstalledMod[]> = {
  "pvp-1-21-11": ["fabric-api", "sodium", "lithium", "ferrite-core", "entityculling", "immediatelyfast", "zmtq-client"].map((s, i) => ({ fileName: `${s}.jar`, sha1: "", projectId: s, versionNumber: `0.${i + 1}.0`, title: s, source: s === "zmtq-client" ? "local" : "modrinth", enabled: true })),
};
const PRESETS: Preset[] = [
  { id: "low-end", name: "Low-end PC", description: "Lowest load on CPU and GPU. Short view distance, fast graphics, minimal particles.", mods: [] },
  { id: "balanced", name: "Balanced", description: "Good looks with steady frame times for most PCs.", mods: [] },
  { id: "pvp", name: "PvP / High FPS", description: "Highest, most stable FPS for PvP: clean visuals, decreased particles, uncapped frame rate.", mods: ["sodium-extra", "reeses-sodium-options"] },
  { id: "quality", name: "Visual quality", description: "Long view distance, fancy graphics and shader support (Iris).", mods: ["sodium-extra", "reeses-sodium-options", "iris"] },
];

async function mock(cmd: string, a: Record<string, any>): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 120));
  switch (cmd) {
    case "list_profiles": return [...mockProfiles].sort((x, y) => (y.lastPlayed ?? y.created) - (x.lastPlayed ?? x.created));
    case "create_profile": { const p: Profile = { id: a.name.toLowerCase().replace(/[^a-z0-9]+/g, "-"), name: a.name, gameVersion: a.gameVersion, loader: a.loader, ramMb: mockSettings.defaultRamMb, jvmArgs: [], created: now() }; mockProfiles.push(p); return p; }
    case "update_profile": mockProfiles = mockProfiles.map((p) => (p.id === a.profile.id ? a.profile : p)); return a.profile;
    case "rename_profile": { const p = mockProfiles.find((p) => p.id === a.id)!; p.name = a.name; return p; }
    case "duplicate_profile": { const s = mockProfiles.find((p) => p.id === a.id)!; const p = { ...s, id: s.id + "-copy", name: a.name, created: now(), lastPlayed: null }; mockProfiles.push(p); return p; }
    case "delete_profile": if (a.id !== a.confirmId) throw "delete not confirmed"; mockProfiles = mockProfiles.filter((p) => p.id !== a.id); return;
    case "game_versions": return ["1.21.11", "1.21.10", "1.21.8", "1.21.5", "1.21.4", "1.21.1", "1.20.6", "1.20.1", "1.8.9"];
    case "get_settings": return mockSettings;
    case "save_settings": mockSettings = a.settings; return;
    case "list_presets": return PRESETS;
    case "apply_preset": return { installed: [], unavailable: [], warnings: ["Preview mode: nothing was installed."] };
    case "search_mods": return { total_hits: 3, hits: [
      { project_id: "AANobbMI", slug: "sodium", title: "Sodium", description: "The fastest and most compatible rendering optimization mod for Minecraft.", author: "jellysquid3", downloads: 98000000, license: "Polyform-Shield-1.0.0" },
      { project_id: "gvQqBUqZ", slug: "lithium", title: "Lithium", description: "No-compromises game logic optimization mod.", author: "jellysquid3", downloads: 52000000, license: "LGPL-3.0-only" },
      { project_id: "NNAgCjsB", slug: "entityculling", title: "Entity Culling", description: "Using async path-tracing to hide Block-/Entities that are not visible.", author: "tr7zw", downloads: 31000000, license: "Custom" },
    ].filter((h) => !a.query || h.title.toLowerCase().includes(String(a.query).toLowerCase())) };
    case "install_mods": return { installed: [], unavailable: [], warnings: ["Preview mode: nothing was installed."] };
    case "list_mods": return mockMods[a.id] ?? [];
    case "toggle_mod": { const m = (mockMods[a.id] ?? []).find((m) => m.fileName === a.fileName); if (m) m.enabled = a.enabled; return; }
    case "remove_mod": mockMods[a.id] = (mockMods[a.id] ?? []).filter((m) => m.fileName !== a.fileName); return;
    case "check_mod_updates": return {};
    case "list_accounts": return [];
    case "login_start": return { user_code: "ZMTQ-PREV", verification_uri: "https://www.microsoft.com/link", message: "Preview", expires_in: 900 };
    case "login_finish": throw "Sign-in only works in the desktop app.";
    case "detect_java": return [{ path: "C:\\Program Files\\Eclipse Adoptium\\jdk-21\\bin\\javaw.exe", major: 21, version: "21.0.5" }];
    case "launch": {
      let d = 0; const total = 4211;
      const t = setInterval(() => { d = Math.min(total, d + 400); emit("install-progress", { files_done: d, files_total: total, bytes_done: d * 9000, bytes_total: total * 9000, skipped: 0 }); if (d >= total) { clearInterval(t); emit("game-log", "[Preview] the game only starts in the desktop app"); emit("game-exit", { profileId: a.id, exitCode: 0, logFile: "" }); } }, 150);
      return;
    }
    default: return null;
  }
}
