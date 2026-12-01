// Paramètres > Intelligence artificielle : connexion à Claude et autorisations.
import { Bot, Check, Copy, Link2, Unplug } from "lucide-react";
import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { ACCESS_LABELS, ai, type Access, type AiPermission, type ClaudeStatus } from "../lib/ai";
import { errorText } from "../lib/api";
import { useToast } from "./Toast";

export function AiSettings() {
  const [status, setStatus] = useState<ClaudeStatus | null>(null);
  const [perms, setPerms] = useState<AiPermission[]>([]);
  const [showManual, setShowManual] = useState(false);
  const toast = useToast();

  useEffect(() => {
    ai.claudeStatus().then(setStatus).catch(() => {});
    ai.permissions().then(setPerms).catch(() => {});
  }, []);

  const connect = async () => {
    try {
      const s = await ai.connectClaude();
      setStatus(s);
      toast("Atlas est connecté. Quittez complètement l’application Claude (clic droit sur son icône près de l’horloge, Quitter) puis rouvrez-la.");
    } catch (e) { toast(errorText(e)); }
  };
  const disconnect = async () => {
    try { setStatus(await ai.disconnectClaude()); toast("Atlas est déconnecté de Claude."); } catch (e) { toast(errorText(e)); }
  };
  const setAccess = async (space: string, access: Access) => {
    try {
      await ai.setPermission(space, access);
      setPerms((p) => p.map((x) => (x.space === space ? { ...x, access } : x)));
    } catch (e) { toast(errorText(e)); }
  };

  return (
    <section className="settings-section" id="ia">
      <h2>Intelligence artificielle</h2>
      <p>Claude, installé sur ce PC, peut lire et enrichir Atlas : préparer vos séances, enregistrer les comptes rendus, créer des flashcards ou des fiches. Rien ne quitte votre ordinateur en dehors de vos conversations avec Claude.</p>

      <div className="claude-card">
        <span className="claude-icon"><Bot size={20} strokeWidth={1.7} /></span>
        <div style={{ flex: 1, minWidth: 0 }}>
          <div className="label" style={{ display: "flex", alignItems: "center", gap: 8 }}>
            Application Claude
            {status?.connected && <span className="pill pill-accent"><Check size={12} /> Connectée</span>}
          </div>
          <div className="hint">
            {status?.connected
              ? "Dans Claude, dites par exemple « On fait ma séance d’anglais ». Si Atlas n’apparaît pas, quittez et rouvrez Claude."
              : status?.installed
                ? "Un clic suffit. Il faudra ensuite redémarrer l’application Claude."
                : "Installez d’abord l’application Claude pour Windows (claude.ai/download), lancez-la une fois, puis revenez ici."}
          </div>
        </div>
        {status?.connected
          ? <button className="btn btn-sm btn-ghost" onClick={disconnect}><Unplug size={14} /> Déconnecter</button>
          : <button className="btn btn-primary" onClick={connect}><Link2 size={15} /> Connecter Claude</button>}
      </div>
      <button className="link-btn" onClick={() => setShowManual(!showManual)}>{showManual ? "Masquer" : "Configuration manuelle"}</button>
      {showManual && status && (
        <div style={{ marginTop: 8 }}>
          <p className="hint" style={{ margin: "0 0 6px" }}>À coller dans Claude, Paramètres, Développeur, Modifier la configuration, si le bouton ne suffit pas.</p>
          <pre className="path-box" style={{ whiteSpace: "pre-wrap", fontSize: 12 }}>{status.manualConfig}</pre>
          <button className="btn btn-sm" onClick={() => navigator.clipboard.writeText(status.manualConfig).then(() => toast("Copié."))}><Copy size={14} /> Copier</button>
        </div>
      )}

      <h3 className="settings-sub">Ce que l’IA peut faire</h3>
      {perms.map((p) => (
        <div key={p.space} className="setting-row">
          <div><div className="label">{p.label}</div></div>
          <div className="segmented" aria-label={p.label}>
            {(Object.keys(ACCESS_LABELS) as Access[]).map((a) => (
              <button key={a} type="button" aria-pressed={p.access === a} onClick={() => setAccess(p.space, a)}>{a === "aucun" ? "Aucun" : a === "lecture" ? "Lecture" : "Écriture"}</button>
            ))}
          </div>
        </div>
      ))}
      <div className="setting-row">
        <div><div className="label">Journal de l’IA</div><div className="hint">Tout ce que l’IA a enregistré, avec un bouton pour l’annuler.</div></div>
        <Link className="btn btn-sm" to="/ia">Ouvrir le journal</Link>
      </div>
    </section>
  );
}
