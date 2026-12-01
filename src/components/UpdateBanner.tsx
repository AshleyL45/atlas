// Bandeau discret quand une nouvelle version d'Atlas est disponible.
import { Download } from "lucide-react";
import { useEffect, useState } from "react";
import { api, errorText } from "../lib/api";
import { findUpdate, installUpdate, type Update } from "../lib/updater";

const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;

export function UpdateBanner() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [progress, setProgress] = useState<number | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let stop = false;
    const run = async () => {
      const s = await api.settings().catch(() => ({} as Record<string, unknown>));
      if (s.autoUpdate === false) return;
      const u = await findUpdate();
      if (!stop && u) setUpdate(u);
    };
    const first = window.setTimeout(run, 8000);
    const every = window.setInterval(run, CHECK_EVERY_MS);
    const manual = (e: Event) => setUpdate((e as CustomEvent<Update>).detail);
    window.addEventListener("atlas:update", manual);
    return () => { stop = true; window.clearTimeout(first); window.clearInterval(every); window.removeEventListener("atlas:update", manual); };
  }, []);

  if (!update) return null;
  const installing = progress !== undefined;
  return (
    <div className="update-banner" role="status">
      <Download size={16} strokeWidth={1.9} />
      <div style={{ flex: 1 }}>
        <b>Atlas {update.version} est disponible.</b>{" "}
        <span className="muted">
          {installing ? (progress === null ? "Téléchargement…" : `Téléchargement… ${progress} %`) : "Vos données ne sont pas touchées. Atlas redémarre tout seul."}
        </span>
        {error && <div className="small" style={{ color: "var(--danger)" }}>{error}</div>}
      </div>
      {!installing && (
        <>
          <button className="btn btn-sm btn-ghost" onClick={() => setUpdate(null)}>Plus tard</button>
          <button className="btn btn-sm btn-primary" onClick={async () => {
            setError(null);
            setProgress(null);
            try { await installUpdate(update, setProgress); } catch (e) { setProgress(undefined); setError(`Mise à jour impossible : ${errorText(e)}`); }
          }}>Mettre à jour</button>
        </>
      )}
    </div>
  );
}
