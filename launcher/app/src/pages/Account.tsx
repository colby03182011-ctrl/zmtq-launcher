import { useEffect, useRef, useState } from "react";
import { api, DeviceCode, inTauri } from "../api";
import { Icon, Modal } from "../components/ui";
import { errText, useStore } from "../store";

/** Draws the face (and hat layer) from a 64x64 Minecraft skin texture. */
export function SkinFace({ url, size = 28 }: { url?: string | null; size?: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c || !url) return;
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      const g = c.getContext("2d")!;
      g.imageSmoothingEnabled = false;
      g.clearRect(0, 0, size, size);
      g.drawImage(img, 8, 8, 8, 8, 0, 0, size, size);
      g.drawImage(img, 40, 8, 8, 8, 0, 0, size, size);
    };
    img.src = url;
  }, [url, size]);
  if (!url) return <div style={{ width: size, height: size, borderRadius: 6, background: "var(--panel-2)", display: "grid", placeItems: "center" }}><Icon name="user" size={size * 0.6} /></div>;
  return <canvas ref={ref} width={size} height={size} style={{ borderRadius: 6, imageRendering: "pixelated" }} />;
}

export function AccountButton() {
  const s = useStore();
  const [open, setOpen] = useState(false);
  return (
    <>
      <button className="btn ghost" style={{ marginRight: 6, padding: "4px 10px" }} onClick={() => setOpen(true)}>
        <SkinFace url={s.account?.skinUrl} size={22} />
        <span className="small">{s.account ? s.account.username : "Sign in"}</span>
      </button>
      {open && <LoginModal onClose={() => setOpen(false)} />}
    </>
  );
}

function LoginModal({ onClose }: { onClose: () => void }) {
  const s = useStore();
  const [code, setCode] = useState<DeviceCode>();
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string>();

  async function start() {
    setErr(undefined); setBusy(true);
    try {
      const c = await api.loginStart();
      setCode(c);
      if (inTauri) {
        const { openUrl } = await import("@tauri-apps/plugin-opener");
        openUrl(c.verification_uri).catch(() => {});
      }
      const acc = await api.loginFinish();
      await s.reloadAccounts();
      s.toast(`Signed in as ${acc.username}`, "ok");
      onClose();
    } catch (e) { setErr(errText(e)); } finally { setBusy(false); }
  }

  return (
    <Modal onClose={onClose}>
      <h2>Microsoft account</h2>
      {s.accounts.map((a) => (
        <div key={a.uuid} className="item" style={{ margin: "12px 0" }}>
          <SkinFace url={a.skinUrl} size={36} />
          <div className="grow"><div className="title">{a.username}</div><div className="desc mono">{a.uuid}</div></div>
          <button className="btn danger" onClick={async () => { await api.logout(a.uuid); await s.reloadAccounts(); }}>Sign out</button>
        </div>
      ))}
      {!code && <p className="muted">You sign in on Microsoft's own page. Zmtq Launcher never sees your password; it keeps only a sign-in token in Windows Credential Manager.</p>}
      {code && <>
        <p className="muted">Open <b>{code.verification_uri}</b> (it should have opened in your browser) and enter this code:</p>
        <div className="code">{code.user_code}</div>
        <p className="muted small">Waiting for you to finish on Microsoft's page…</p>
      </>}
      {err && <p style={{ color: "var(--bad)" }}>{err}</p>}
      <div className="actions">
        <button className="btn" onClick={onClose}>Close</button>
        {!code && <button className="btn primary" disabled={busy} onClick={start}>{s.accounts.length ? "Add another account" : "Sign in with Microsoft"}</button>}
      </div>
    </Modal>
  );
}
