import { useEffect, useRef, useState } from "react";
import { api, Profile } from "../api";
import { Icon } from "../components/ui";
import { VoxelArt } from "../components/VoxelArt";
import { errText, useStore } from "../store";

const loaderName = (p: Profile) => (p.loader === "fabric" ? "Fabric" : p.loader === "forge" ? "Forge" : "Vanilla");

/** Quick settings for the selected profile: FPS preset and memory. */
function QuickSettings({ p, onClose }: { p: Profile; onClose: () => void }) {
  const s = useStore();
  const ref = useRef<HTMLDivElement>(null);
  const busy = s.game !== "idle";
  useEffect(() => {
    const h = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) onClose(); };
    setTimeout(() => window.addEventListener("mousedown", h));
    return () => window.removeEventListener("mousedown", h);
  }, [onClose]);

  async function preset(id: string) {
    if (p.loader !== "fabric") return s.toast("Optimization mods need a Fabric profile.", "bad");
    s.toast("Installing optimization mods…");
    try {
      const r = await api.applyPreset(p.id, id);
      await s.reloadProfiles();
      s.toast(`Preset applied: ${r.installed.length} mods installed${r.unavailable.length ? `, ${r.unavailable.length} not out yet for ${p.gameVersion}` : ""}.`, "ok");
    } catch (e) { s.toast(errText(e), "bad"); }
  }
  async function ram(v: number) {
    try { await api.updateProfile({ ...p, ramMb: v }); await s.reloadProfiles(); } catch (e) { s.toast(errText(e), "bad"); }
  }

  return (
    <div className="quick" ref={ref}>
      <div className="quick-h">FPS preset</div>
      <div className="presets">
        {s.presets.map((x) => (
          <button key={x.id} className={`preset ${p.preset === x.id ? "on" : ""}`} disabled={busy} onClick={() => preset(x.id)} title={x.description}>
            <b>{x.name}</b><span>{x.description.split(".")[0]}.</span>
          </button>
        ))}
      </div>
      <div className="quick-h row between" style={{ marginTop: 14 }}><span>Memory</span><b style={{ color: "var(--text)" }}>{(p.ramMb / 1024).toFixed(1)} GB</b></div>
      <input type="range" min={1024} max={16384} step={512} value={p.ramMb} disabled={busy} onChange={(e) => ram(+e.target.value)} />
      <div className="row" style={{ marginTop: 12, justifyContent: "space-between" }}>
        <button className="btn ghost small" onClick={() => api.openFolder(p.id)}><Icon name="folder" size={15} /> Folder</button>
        <button className="btn ghost small" onClick={() => { onClose(); s.go("mods"); }}><Icon name="mods" size={15} /> Mods</button>
        <button className="btn ghost small" onClick={() => { onClose(); s.go("profiles"); }}><Icon name="settings" size={15} /> Edit</button>
      </div>
    </div>
  );
}

export function HomePage() {
  const s = useStore();
  const [quick, setQuick] = useState(false);
  const p = s.selected;
  const pct = s.progress && s.progress.files_total ? Math.round((s.progress.files_done / s.progress.files_total) * 100) : 0;
  const presetName = p?.preset ? s.presets.find((x) => x.id === p.preset)?.name : undefined;

  return (
    <div className="home">
      <div className="home-bg">
        <VoxelArt seed={p?.id ?? "zmtq"} detail={1.4} />
      </div>
      <div className="home-shade" />

      <section className="home-hero">
        {p ? <>
          <h1 className="home-title">{p.gameVersion} {loaderName(p)}</h1>
          <div className="home-sub">{p.name}{presetName ? ` · ${presetName}` : ""}</div>
          <div className="home-actions">
            <button className={`pill ${s.game}`} disabled={s.game !== "idle"} onClick={() => s.play()}>
              {s.game === "installing" ? `Preparing ${pct}%` : s.game === "running" ? "Running" : "Play"}
              {s.game === "installing" && <i style={{ width: `${pct}%` }} />}
            </button>
            <div style={{ position: "relative" }}>
              <button className="iconbtn glass" title="Quick settings" onClick={() => setQuick((q) => !q)}><Icon name="sliders" size={18} /></button>
              {quick && <QuickSettings p={p} onClose={() => setQuick(false)} />}
            </div>
          </div>
        </> : <>
          <h1 className="home-title">Welcome to Zmtq</h1>
          <div className="home-sub">Create a profile to start playing.</div>
          <div className="home-actions"><button className="pill" onClick={() => s.go("profiles")}>New profile</button></div>
        </>}
      </section>

      <section className="home-cards">
        {s.profiles.slice(0, 5).map((x) => (
          <button key={x.id} className={`pcard ${x.id === p?.id ? "sel" : ""}`} onClick={() => s.select(x.id)} onDoubleClick={() => s.play(x.id)} title={`${x.name} — double-click to play`}>
            <VoxelArt seed={x.id} detail={0.6} />
            <div className="pcard-shade" />
            <div className="pcard-label">
              <b>{x.gameVersion} {loaderName(x)}</b>
              <span>{x.name}</span>
            </div>
          </button>
        ))}
        <button className="pcard more" onClick={() => s.go("profiles")} title="All profiles">
          <Icon name="grid" size={30} />
        </button>
      </section>
    </div>
  );
}
