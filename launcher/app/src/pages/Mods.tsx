import { useCallback, useEffect, useState } from "react";
import { api, InstalledMod, SearchHit } from "../api";
import { fmtNum, Icon, Switch } from "../components/ui";
import { errText, useStore } from "../store";

type Tab = "installed" | "browse";
const TYPES = [
  { id: "mod", label: "Mods" },
  { id: "resourcepack", label: "Resource packs" },
  { id: "shader", label: "Shaders" },
];

export function ModsPage() {
  const s = useStore();
  const p = s.selected;
  const [tab, setTab] = useState<Tab>("installed");
  const [mods, setMods] = useState<InstalledMod[]>([]);
  const [updates, setUpdates] = useState<Record<string, string>>({});
  const [q, setQ] = useState("");
  const [type, setType] = useState("mod");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [busy, setBusy] = useState<string>();

  const load = useCallback(async () => { if (p) setMods(await api.listMods(p.id)); }, [p]);
  useEffect(() => { load().catch(() => {}); }, [load]);

  useEffect(() => {
    if (tab !== "browse" || !p) return;
    const t = setTimeout(() => {
      api.searchMods(q, p.gameVersion, p.loader === "vanilla" ? "fabric" : p.loader, type).then((r) => setHits(r.hits)).catch((e) => s.toast(errText(e), "bad"));
    }, 250);
    return () => clearTimeout(t);
  }, [q, tab, p, type]);

  if (!p) return <div className="page"><h1>Mods</h1><div className="card empty">Create a profile first.</div></div>;

  async function install(h: SearchHit) {
    setBusy(h.project_id);
    try {
      const r = await api.installMods(p!.id, [h.project_id]);
      r.warnings.forEach((w) => s.toast(w));
      if (r.unavailable.length) s.toast(`${h.title} has no build for ${p!.gameVersion} ${p!.loader} (or a required dependency doesn't). Nothing was installed.`, "bad");
      else s.toast(`Installed ${r.installed.map((m) => m.title ?? m.fileName).join(", ")}`, "ok");
      await load();
    } catch (e) { s.toast(errText(e), "bad"); } finally { setBusy(undefined); }
  }
  const installed = new Set(mods.map((m) => m.projectId).filter(Boolean));

  return (
    <div className="page">
      <div className="row between">
        <div><h1>Mods</h1><p className="sub">For <b>{p.name}</b> · {p.gameVersion} · {p.loader}. Only builds made for this exact version are offered.</p></div>
        <div className="row">
          <button className="btn" onClick={async () => { try { const u = await api.checkUpdates(p.id); setUpdates(u); s.toast(Object.keys(u).length ? `${Object.keys(u).length} updates available` : "Everything is up to date", "ok"); } catch (e) { s.toast(errText(e), "bad"); } }}><Icon name="refresh" size={16} /> Check updates</button>
          <button className="btn" onClick={async () => { try { const info = await api.importLocalMod(p.id); if (info) { info.warnings.forEach((w) => s.toast(w, "bad")); await load(); } } catch (e) { s.toast(errText(e), "bad"); } }}><Icon name="upload" size={16} /> Add file</button>
        </div>
      </div>

      <div className="tabs">
        <button className={`tab ${tab === "installed" ? "on" : ""}`} onClick={() => setTab("installed")}>Installed ({mods.length})</button>
        <button className={`tab ${tab === "browse" ? "on" : ""}`} onClick={() => setTab("browse")}>Browse Modrinth</button>
      </div>

      {tab === "installed" && <div className="list">
        {mods.map((m) => (
          <div key={m.fileName} className={`item ${m.enabled ? "" : "off"}`}>
            <div className="icon-img" style={{ display: "grid", placeItems: "center" }}><Icon name="mods" /></div>
            <div className="grow">
              <div className="title">{m.title ?? m.fileName.replace(/\.jar$/, "")} {updates[m.sha1] && <span className="chip warn">update: {updates[m.sha1]}</span>}</div>
              <div className="desc mono">{m.fileName} {m.versionNumber ? `· ${m.versionNumber}` : ""} · {m.source}</div>
            </div>
            <Switch on={m.enabled} onChange={async (v) => { await api.toggleMod(p.id, m.fileName, v); await load(); }} />
            <button className="btn ghost danger" title="Remove" onClick={async () => { if (confirm(`Remove ${m.fileName} from ${p.name}?`)) { await api.removeMod(p.id, m.fileName); await load(); } }}><Icon name="trash" size={16} /></button>
          </div>
        ))}
        {!mods.length && <div className="card empty">No mods yet. Pick an FPS preset on Home, or browse Modrinth.</div>}
      </div>}

      {tab === "browse" && <>
        <div className="row" style={{ marginBottom: 12 }}>
          <div style={{ position: "relative", flex: 1 }}>
            <span style={{ position: "absolute", left: 11, top: 9, color: "var(--dim)" }}><Icon name="search" size={18} /></span>
            <input className="input" style={{ paddingLeft: 38 }} placeholder="Search Modrinth…" value={q} onChange={(e) => setQ(e.target.value)} />
          </div>
          <select className="select" style={{ width: 170 }} value={type} onChange={(e) => setType(e.target.value)}>{TYPES.map((t) => <option key={t.id} value={t.id}>{t.label}</option>)}</select>
        </div>
        <div className="list">
          {hits.map((h) => (
            <div key={h.project_id} className="item">
              {h.icon_url ? <img className="icon-img" src={h.icon_url} alt="" /> : <div className="icon-img" />}
              <div className="grow">
                <div className="title">{h.title} <span className="small muted">by {h.author}</span></div>
                <div className="desc">{h.description}</div>
                <div className="row small muted" style={{ marginTop: 4 }}><span>{fmtNum(h.downloads)} downloads</span>{h.license && <span className="chip">{h.license}</span>}</div>
              </div>
              <button className="btn primary" disabled={installed.has(h.project_id) || busy === h.project_id || type !== "mod"} onClick={() => install(h)}>
                {installed.has(h.project_id) ? "Installed" : busy === h.project_id ? "Installing…" : "Install"}
              </button>
            </div>
          ))}
          {!hits.length && <div className="card empty">No results.</div>}
        </div>
      </>}
    </div>
  );
}
