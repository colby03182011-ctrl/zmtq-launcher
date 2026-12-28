import { createContext, ReactNode, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { api, on, Account, GameExit, Preset, Profile, Progress, Settings } from "./api";

export type Page = "home" | "profiles" | "mods" | "console" | "settings";
type Toast = { id: number; text: string; kind?: "ok" | "bad" };
type GameState = "idle" | "installing" | "running";

interface Store {
  page: Page;
  go: (p: Page) => void;
  profiles: Profile[];
  reloadProfiles: () => Promise<void>;
  selected?: Profile;
  select: (id: string) => void;
  settings?: Settings;
  setSettings: (s: Settings) => Promise<void>;
  presets: Preset[];
  accounts: Account[];
  reloadAccounts: () => Promise<void>;
  account?: Account;
  toast: (text: string, kind?: "ok" | "bad") => void;
  toasts: Toast[];
  game: GameState;
  progress?: Progress;
  log: string[];
  lastExit?: GameExit;
  play: (profileId?: string) => Promise<void>;
}

const Ctx = createContext<Store>(null!);
export const useStore = () => useContext(Ctx);
const errText = (e: unknown) => (typeof e === "string" ? e : (e as Error)?.message ?? String(e));

export function StoreProvider({ children }: { children: ReactNode }) {
  const [page, go] = useState<Page>("home");
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [selectedId, select] = useState<string>();
  const [settings, setSettingsState] = useState<Settings>();
  const [presets, setPresets] = useState<Preset[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [game, setGame] = useState<GameState>("idle");
  const [progress, setProgress] = useState<Progress>();
  const [log, setLog] = useState<string[]>([]);
  const [lastExit, setLastExit] = useState<GameExit>();

  const toast = useCallback((text: string, kind?: "ok" | "bad") => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, text, kind }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "bad" ? 7000 : 3500);
  }, []);

  const reloadProfiles = useCallback(async () => {
    const p = await api.profiles();
    setProfiles(p);
    select((cur) => (cur && p.some((x) => x.id === cur) ? cur : p[0]?.id));
  }, []);
  const reloadAccounts = useCallback(async () => setAccounts(await api.accounts()), []);

  useEffect(() => {
    reloadProfiles().catch((e) => toast(errText(e), "bad"));
    reloadAccounts().catch(() => {});
    api.settings().then(setSettingsState).catch(() => {});
    api.presets().then(setPresets).catch(() => {});
    const subs = [
      on<Progress>("install-progress", (p) => { setProgress(p); setGame((g) => (g === "idle" ? "installing" : g)); }),
      on<string>("game-started", () => setGame("running")),
      on<string>("game-log", (l) => setLog((x) => (x.length > 5000 ? [...x.slice(-4000), l] : [...x, l]))),
      on<GameExit>("game-exit", (e) => {
        setGame("idle");
        setProgress(undefined);
        setLastExit(e);
        if (e.crash && e.crash.findings.length) { toast(`Crash: ${e.crash.findings[0].title}`, "bad"); go("console"); }
        else if (e.exitCode !== 0 && e.exitCode !== null) { toast(`Minecraft closed with code ${e.exitCode}. The log is in Console.`, "bad"); }
        reloadProfiles();
      }),
    ];
    return () => { subs.forEach((s) => s.then((un) => un())); };
  }, [reloadProfiles, reloadAccounts, toast]);

  useEffect(() => {
    if (!settings) return;
    document.documentElement.style.setProperty("--accent", settings.accent);
    document.documentElement.dataset.theme = settings.theme;
  }, [settings]);

  const setSettings = useCallback(async (s: Settings) => { setSettingsState(s); await api.saveSettings(s); }, []);

  const play = useCallback(async (profileId?: string) => {
    const id = profileId ?? selectedId;
    if (!id) return toast("Create a profile first.", "bad");
    const acc = accounts[0];
    if (!acc && "__TAURI_INTERNALS__" in window) { toast("Sign in with your Microsoft account first (top right).", "bad"); return; }
    setLog([]);
    setLastExit(undefined);
    setGame("installing");
    try { await api.launch(id, acc?.uuid ?? ""); }
    catch (e) { setGame("idle"); setProgress(undefined); toast(errText(e), "bad"); }
  }, [selectedId, accounts, toast]);

  const value = useMemo<Store>(() => ({
    page, go, profiles, reloadProfiles, selected: profiles.find((p) => p.id === selectedId), select,
    settings, setSettings, presets, accounts, reloadAccounts, account: accounts[0], toast, toasts,
    game, progress, log, lastExit, play,
  }), [page, profiles, reloadProfiles, selectedId, settings, setSettings, presets, accounts, reloadAccounts, toast, toasts, game, progress, log, lastExit, play]);

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export { errText };
