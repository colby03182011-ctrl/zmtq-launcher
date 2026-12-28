import { useEffect, useRef } from "react";
import { useStore } from "../store";

export function ConsolePage() {
  const s = useStore();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.scrollTo(0, box.current.scrollHeight); }, [s.log.length]);
  const crash = s.lastExit?.crash;

  return (
    <div className="page">
      <h1>Console</h1>
      <p className="sub">Live game output. Logs and crash reports are kept in the profile folder; the launcher never deletes them.</p>
      {crash && (
        <div className="card crash" style={{ marginBottom: 16 }}>
          {crash.findings.length ? crash.findings.map((f) => (
            <div key={f.kind + f.title} style={{ marginBottom: 12 }}>
              <h4>{f.title}</h4>
              {f.detail && <pre className="mono small muted" style={{ whiteSpace: "pre-wrap", margin: 0 }}>{f.detail}</pre>}
              {f.mods.length > 0 && <div className="row wrap" style={{ marginTop: 6 }}>{f.mods.map((m) => <span key={m} className="chip warn">{m}</span>)}</div>}
              <ul>{f.steps.map((x) => <li key={x}>{x}</li>)}</ul>
            </div>
          )) : <h4>Minecraft closed with an error we don't recognise.</h4>}
          <div className="small muted mono">Log: {crash.log_file ?? s.lastExit?.logFile}{crash.crash_report_file ? ` · Crash report: ${crash.crash_report_file}` : ""}</div>
        </div>
      )}
      <div className="console" ref={box}>
        {s.log.length ? s.log.map((l, i) => <div key={i} className={/ERROR|Exception|FATAL/.test(l) ? "err" : /WARN/.test(l) ? "warn" : ""}>{l}</div>) : <span className="muted">Press Play to see the game log here.</span>}
      </div>
    </div>
  );
}
