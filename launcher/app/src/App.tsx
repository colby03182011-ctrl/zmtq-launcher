import { inTauri } from "./api";
import { Icon } from "./components/ui";
import { AccountButton } from "./pages/Account";
import { ConsolePage } from "./pages/Console";
import { HomePage } from "./pages/Home";
import { ModsPage } from "./pages/Mods";
import { ProfilesPage } from "./pages/Profiles";
import { SettingsPage } from "./pages/Settings";
import { Page, useStore } from "./store";

const NAV: { id: Page; label: string }[] = [
  { id: "home", label: "Home" },
  { id: "profiles", label: "Profiles" },
  { id: "mods", label: "Mods" },
  { id: "console", label: "Console" },
];

async function win(action: "minimize" | "toggleMaximize" | "close") {
  if (!inTauri) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  await getCurrentWindow()[action]();
}

export function Logo({ size = 26 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden>
      <defs><linearGradient id="lg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="var(--accent)" /><stop offset="1" stopColor="var(--accent-2)" /></linearGradient></defs>
      <rect width="32" height="32" rx="8" fill="url(#lg)" />
      <path d="M9 9h14l-9 11h9v3H9l9-11H9z" fill="#fff" />
    </svg>
  );
}

export function App() {
  const s = useStore();
  const home = s.page === "home";

  return (
    <div className={`shell ${home ? "on-home" : ""}`}>
      <header className="topbar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region onClick={() => s.go("home")}><Logo /> <span>ZMTQ</span></div>
        <nav className="tabs-top" data-tauri-drag-region>
          {NAV.map((n) => (
            <button key={n.id} className={`toptab ${s.page === n.id ? "on" : ""}`} onClick={() => s.go(n.id)}>{n.label}</button>
          ))}
        </nav>
        <div className="top-right">
          <button className={`iconbtn ${s.page === "settings" ? "on" : ""}`} title="Settings" onClick={() => s.go("settings")}><Icon name="settings" size={18} /></button>
          <AccountButton />
          <button className="iconbtn" onClick={() => win("minimize")} aria-label="Minimize"><Icon name="min" size={16} /></button>
          <button className="iconbtn" onClick={() => win("toggleMaximize")} aria-label="Maximize"><Icon name="max" size={13} /></button>
          <button className="iconbtn close" onClick={() => win("close")} aria-label="Close"><Icon name="close" size={16} /></button>
        </div>
      </header>

      <main className="main">
        {home && <HomePage />}
        {s.page === "profiles" && <ProfilesPage />}
        {s.page === "mods" && <ModsPage />}
        {s.page === "console" && <ConsolePage />}
        {s.page === "settings" && <SettingsPage />}
      </main>

      <div className="toasts">{s.toasts.map((t) => <div key={t.id} className={`toast ${t.kind ?? ""}`}>{t.text}</div>)}</div>
    </div>
  );
}
