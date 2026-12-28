import { useEffect, useState } from "react";
import { Settings } from "../api";
import { Switch } from "../components/ui";
import { useStore } from "../store";

const ACCENTS = ["#9B5CFF", "#5C8BFF", "#5CE1FF", "#3DDC97", "#FFB547", "#FF5C7A", "#FF7AD9"];
const THEMES = [{ id: "midnight", name: "Midnight" }, { id: "graphite", name: "Graphite" }, { id: "ocean", name: "Ocean" }];

export function SettingsPage() {
  const s = useStore();
  const [d, setD] = useState<Settings>();
  useEffect(() => { if (s.settings) setD(s.settings); }, [s.settings]);
  if (!d) return <div className="page"><h1>Settings</h1></div>;
  const set = (patch: Partial<Settings>) => { const n = { ...d, ...patch }; setD(n); s.setSettings(n); };

  return (
    <div className="page">
      <h1>Settings</h1>
      <p className="sub">Changes save automatically.</p>
      <div className="grid" style={{ gridTemplateColumns: "1fr 1fr" }}>
        <div className="card">
          <h3>Appearance</h3>
          <div className="field"><label className="label">Theme</label>
            <div className="row">{THEMES.map((t) => <button key={t.id} className={`btn ${d.theme === t.id ? "primary" : ""}`} onClick={() => set({ theme: t.id })}>{t.name}</button>)}</div></div>
          <div className="field"><label className="label">Accent colour</label>
            <div className="row wrap">
              {ACCENTS.map((a) => <button key={a} onClick={() => set({ accent: a })} style={{ width: 30, height: 30, borderRadius: 9, border: d.accent.toUpperCase() === a ? "2px solid #fff" : "2px solid transparent", background: a, cursor: "pointer" }} />)}
              <input type="color" value={d.accent} onChange={(e) => set({ accent: e.target.value })} style={{ width: 34, height: 30, background: "none", border: 0 }} />
            </div></div>
          <div className="field"><label className="label">Language</label>
            <select className="select" value={d.language} onChange={(e) => set({ language: e.target.value })}><option value="en">English</option></select></div>
          <div className="field"><label className="label">Launcher window size</label>
            <div className="row">
              <input className="input" value={d.windowWidth} onChange={(e) => set({ windowWidth: +e.target.value || 1180 })} />
              <input className="input" value={d.windowHeight} onChange={(e) => set({ windowHeight: +e.target.value || 720 })} />
            </div></div>
        </div>

        <div className="card">
          <h3>Game defaults</h3>
          <div className="field"><label className="label">Default memory for new profiles: {(d.defaultRamMb / 1024).toFixed(1)} GB</label>
            <input type="range" min={1024} max={16384} step={512} value={d.defaultRamMb} onChange={(e) => set({ defaultRamMb: +e.target.value })} /></div>
          <div className="field"><label className="label">Default JVM arguments</label>
            <input className="input mono" value={d.defaultJvmArgs.join(" ")} onChange={(e) => set({ defaultJvmArgs: e.target.value.split(/\s+/).filter(Boolean) })} /></div>
          <div className="field"><label className="label">Default Java (blank = automatic)</label>
            <input className="input mono" value={d.defaultJava ?? ""} onChange={(e) => set({ defaultJava: e.target.value || null })} /></div>
          <div className="field"><label className="label">Game folder (blank = inside the launcher folder)</label>
            <input className="input mono" value={d.gameDir ?? ""} onChange={(e) => set({ gameDir: e.target.value || null })} /></div>
          <div className="field"><label className="label">Parallel downloads: {d.maxConcurrentDownloads}</label>
            <input type="range" min={2} max={32} value={d.maxConcurrentDownloads} onChange={(e) => set({ maxConcurrentDownloads: +e.target.value })} /></div>
        </div>

        <div className="card">
          <h3>Behaviour</h3>
          {[
            ["autoUpdate", "Update the launcher automatically"],
            ["keepLauncherOpen", "Keep the launcher open while playing"],
            ["verboseLogging", "Verbose launcher logs"],
          ].map(([k, label]) => (
            <div key={k} className="row between field"><span>{label}</span><Switch on={(d as any)[k]} onChange={(v) => set({ [k]: v } as Partial<Settings>)} /></div>
          ))}
        </div>

        <div className="card">
          <h3>Microsoft sign-in</h3>
          <div className="field"><label className="label">Azure application (client) ID</label>
            <input className="input mono" placeholder="00000000-0000-0000-0000-000000000000" value={d.microsoftClientId} onChange={(e) => set({ microsoftClientId: e.target.value.trim() })} /></div>
          <p className="small muted">Every third-party launcher needs its own Azure app ID, and Mojang must approve it before it can sign in to Minecraft. See docs/AUTH.md for the steps.</p>
        </div>
      </div>
    </div>
  );
}
