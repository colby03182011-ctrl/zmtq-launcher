import { useEffect, useState } from "react";
import { api, JavaInstall, Loader, Profile } from "../api";
import { ago, Icon, Modal, ProfileIcon } from "../components/ui";
import { errText, useStore } from "../store";

export function ProfilesPage() {
  const s = useStore();
  const [creating, setCreating] = useState(false);
  const [deleting, setDeleting] = useState<Profile>();
  const p = s.selected;

  async function run(f: () => Promise<unknown>, ok?: string) {
    try { await f(); await s.reloadProfiles(); if (ok) s.toast(ok, "ok"); } catch (e) { s.toast(errText(e), "bad"); }
  }

  return (
    <div className="page">
      <div className="row between">
        <div><h1>Profiles</h1><p className="sub">Each profile has its own mods, settings, resource packs and worlds.</p></div>
        <div className="row">
          <button className="btn" onClick={() => run(() => api.importProfile(), "Profile imported")}><Icon name="upload" size={16} /> Import</button>
          <button className="btn primary" onClick={() => setCreating(true)}><Icon name="plus" size={16} /> New profile</button>
        </div>
      </div>

      <div className="split">
        <div className="list profile-list">
          {s.profiles.map((x) => (
            <div key={x.id} className={`item ${x.id === p?.id ? "sel" : ""}`} onClick={() => s.select(x.id)}>
              <ProfileIcon name={x.name} />
              <div className="grow"><div className="title">{x.name}</div><div className="desc">{x.gameVersion} · {x.loader} · {ago(x.lastPlayed)}</div></div>
            </div>
          ))}
          {!s.profiles.length && <div className="empty">No profiles yet.</div>}
        </div>
        {p ? <ProfileEditor key={p.id} p={p} onDelete={() => setDeleting(p)} run={run} /> : <div className="card empty">Select or create a profile.</div>}
      </div>

      {creating && <CreateModal onClose={() => setCreating(false)} />}
      {deleting && <DeleteModal p={deleting} onClose={() => setDeleting(undefined)} />}
    </div>
  );
}

function ProfileEditor({ p, onDelete, run }: { p: Profile; onDelete: () => void; run: (f: () => Promise<unknown>, ok?: string) => Promise<void> }) {
  const s = useStore();
  const [draft, setDraft] = useState(p);
  const [javas, setJavas] = useState<JavaInstall[]>([]);
  const [jvm, setJvm] = useState(p.jvmArgs.join(" "));
  useEffect(() => { api.detectJava().then(setJavas).catch(() => {}); }, []);
  const dirty = JSON.stringify(draft) !== JSON.stringify(p) || jvm !== p.jvmArgs.join(" ");

  return (
    <div className="card">
      <div className="row between" style={{ marginBottom: 16 }}>
        <div className="row"><ProfileIcon name={draft.name} size={48} /><div><h2 style={{ margin: 0 }}>{p.name}</h2><span className="small muted mono">{p.id}</span></div></div>
        <div className="row">
          <button className="btn ghost" title="Open folder" onClick={() => api.openFolder(p.id)}><Icon name="folder" size={16} /></button>
          <button className="btn ghost" title="Duplicate" onClick={() => run(() => api.duplicateProfile(p.id, `${p.name} copy`), "Profile duplicated")}><Icon name="copy" size={16} /></button>
          <button className="btn ghost" title="Export" onClick={() => run(async () => { const f = await api.exportProfile(p.id, false); if (f) s.toast(`Exported to ${f}`, "ok"); })}><Icon name="download" size={16} /></button>
          <button className="btn ghost" title="Repair game files" onClick={() => run(() => api.repair(p.id), "Files verified")}><Icon name="wrench" size={16} /></button>
          <button className="btn ghost danger" title="Delete" onClick={onDelete}><Icon name="trash" size={16} /></button>
        </div>
      </div>

      <div className="grid" style={{ gridTemplateColumns: "1fr 1fr" }}>
        <div className="field"><label className="label">Name</label><input className="input" value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} /></div>
        <div className="field"><label className="label">Minecraft / loader</label><div className="input muted">{p.gameVersion} · {p.loader}{p.loaderVersion ? ` ${p.loaderVersion}` : ""}</div></div>
        <div className="field">
          <label className="label">Java</label>
          <select className="select" value={draft.javaPath ?? ""} onChange={(e) => setDraft({ ...draft, javaPath: e.target.value || null })}>
            <option value="">Automatic (recommended)</option>
            {javas.map((j) => <option key={j.path} value={j.path}>Java {j.major} — {j.path}</option>)}
          </select>
        </div>
        <div className="field">
          <label className="label">Memory: {(draft.ramMb / 1024).toFixed(1)} GB</label>
          <input type="range" min={1024} max={16384} step={512} value={draft.ramMb} onChange={(e) => setDraft({ ...draft, ramMb: +e.target.value })} />
        </div>
        <div className="field">
          <label className="label">Window size (blank = default)</label>
          <div className="row">
            <input className="input" placeholder="width" value={draft.resolution?.[0] ?? ""} onChange={(e) => setDraft({ ...draft, resolution: e.target.value ? [+e.target.value || 854, draft.resolution?.[1] ?? 480] : null })} />
            <input className="input" placeholder="height" value={draft.resolution?.[1] ?? ""} onChange={(e) => setDraft({ ...draft, resolution: e.target.value ? [draft.resolution?.[0] ?? 854, +e.target.value || 480] : null })} />
          </div>
        </div>
        <div className="field"><label className="label">Extra JVM arguments</label><input className="input mono" placeholder="-Dfoo=bar" value={jvm} onChange={(e) => setJvm(e.target.value)} /></div>
      </div>
      <p className="small muted">The launcher already sets memory and a low-pause garbage collector for you. Only add JVM flags you understand; bad ones stop the game from starting (the crash screen will tell you which).</p>
      <div className="row" style={{ justifyContent: "flex-end" }}>
        <button className="btn" disabled={!dirty} onClick={() => { setDraft(p); setJvm(p.jvmArgs.join(" ")); }}>Reset</button>
        <button className="btn primary" disabled={!dirty} onClick={() => run(() => api.updateProfile({ ...draft, jvmArgs: jvm.split(/\s+/).filter(Boolean) }), "Saved")}>Save</button>
      </div>
    </div>
  );
}

function CreateModal({ onClose }: { onClose: () => void }) {
  const s = useStore();
  const [name, setName] = useState("");
  const [versions, setVersions] = useState<string[]>([]);
  const [version, setVersion] = useState("1.21.11");
  const [loader, setLoader] = useState<Loader>("fabric");
  useEffect(() => { api.gameVersions(true).then((v) => { setVersions(v); if (v.length && !v.includes(version)) setVersion(v[0]); }).catch(() => setVersions(["1.21.11"])); }, []);
  async function create() {
    try {
      const p = await api.createProfile(name || `${loader === "fabric" ? "Fabric" : "Vanilla"} ${version}`, version, loader);
      await s.reloadProfiles(); s.select(p.id); s.toast(`Created ${p.name}`, "ok"); onClose();
    } catch (e) { s.toast(errText(e), "bad"); }
  }
  return (
    <Modal onClose={onClose}>
      <h2>New profile</h2>
      <p className="muted small">Files download the first time you press Play.</p>
      <div className="field"><label className="label">Name</label><input className="input" autoFocus placeholder={`Fabric ${version}`} value={name} onChange={(e) => setName(e.target.value)} /></div>
      <div className="grid" style={{ gridTemplateColumns: "1fr 1fr" }}>
        <div className="field"><label className="label">Minecraft version</label>
          <select className="select" value={version} onChange={(e) => setVersion(e.target.value)}>{versions.map((v) => <option key={v}>{v}</option>)}</select></div>
        <div className="field"><label className="label">Loader</label>
          <select className="select" value={loader} onChange={(e) => setLoader(e.target.value as Loader)}>
            <option value="fabric">Fabric</option><option value="vanilla">Vanilla</option>
            <option value="forge" disabled>Forge (coming later)</option>
          </select></div>
      </div>
      <div className="actions"><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" onClick={create}>Create</button></div>
    </Modal>
  );
}

function DeleteModal({ p, onClose }: { p: Profile; onClose: () => void }) {
  const s = useStore();
  const [typed, setTyped] = useState("");
  return (
    <Modal onClose={onClose}>
      <h2>Delete “{p.name}”?</h2>
      <p className="muted">This removes the profile folder, including its worlds, mods and screenshots. It can't be undone. Export it first if you want a backup.</p>
      <div className="field"><label className="label">Type <b className="mono">{p.name}</b> to confirm</label><input className="input" value={typed} onChange={(e) => setTyped(e.target.value)} /></div>
      <div className="actions">
        <button className="btn" onClick={onClose}>Cancel</button>
        <button className="btn danger solid" disabled={typed !== p.name} onClick={async () => {
          try { await api.deleteProfile(p.id, p.id); await s.reloadProfiles(); s.toast("Profile deleted"); onClose(); } catch (e) { s.toast(errText(e), "bad"); }
        }}>Delete forever</button>
      </div>
    </Modal>
  );
}
