import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { Archive, FolderOpen, History, RefreshCw, RotateCcw, Save, Trash2 } from "lucide-react";
import { findUpdate } from "../lib/updater";
import { useEffect, useState } from "react";
import { useToast } from "../components/Toast";
import { AiSettings } from "../components/AiSettings";
import { api, errorText, type AppInfo, type BackupInfo, type PageSummary } from "../lib/api";
import { backupLabel, bytes, relativeDate } from "../lib/format";
import { useSettings, type Accent, type ThemeChoice } from "../lib/settings";

const ACCENTS: { id: Accent; label: string; color: string }[] = [
  { id: "bleu", label: "Bleu", color: "#2f66d0" },
  { id: "ardoise", label: "Ardoise", color: "#4b5a70" },
  { id: "sauge", label: "Sauge", color: "#3f7a5e" },
  { id: "lavande", label: "Lavande", color: "#6a5bc2" },
];
const THEMES: { id: ThemeChoice; label: string }[] = [
  { id: "light", label: "Clair" },
  { id: "dark", label: "Sombre" },
  { id: "system", label: "Comme Windows" },
];

function Toggle({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return <button type="button" role="switch" aria-checked={checked} aria-label={label} className="toggle" onClick={() => onChange(!checked)} />;
}

export function SettingsPage() {
  const { settings, update } = useSettings();
  const toast = useToast();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [trash, setTrash] = useState<PageSummary[]>([]);

  const loadTrash = async () => {
    const out: PageSummary[] = [];
    for (const space of ["notes", "journal", "culture", "cours", "lecture"]) {
      const [all, live] = await Promise.all([api.listPages(space, true), api.listPages(space)]);
      const liveIds = new Set(live.map((p) => p.id));
      out.push(...all.filter((p) => !liveIds.has(p.id)));
    }
    setTrash(out);
  };

  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => {});
    api.backups().then(setBackups).catch(() => {});
    isEnabled().then(setAutostart).catch(() => setAutostart(null));
    loadTrash().catch(() => {});
  }, []);

  const setStartup = async (v: boolean) => {
    try { if (v) await enable(); else await disable(); setAutostart(await isEnabled()); }
    catch (e) { toast(`Réglage impossible : ${errorText(e)}`); }
  };

  const backupNow = async () => {
    try { const b = await api.backupNow(); toast(`Sauvegarde créée : ${b.fileName}`); setBackups(await api.backups()); }
    catch (e) { toast(errorText(e)); }
  };

  const [showBackups, setShowBackups] = useState(false);
  const [busy, setBusy] = useState(false);

  const restore = async (b: BackupInfo) => {
    if (!window.confirm(`Revenir à la sauvegarde du ${backupLabel(b.fileName)} ?\n\nTout ce qui a été fait depuis sera remplacé. L’état actuel est d’abord sauvegardé : vous pourrez y revenir.`)) return;
    try {
      setBusy(true);
      await api.restoreBackup(b.fileName);
      toast("Sauvegarde restaurée. Atlas se recharge…");
      window.setTimeout(() => window.location.reload(), 900);
    } catch (e) { setBusy(false); toast(errorText(e)); }
  };

  const exportAll = async () => {
    try {
      setBusy(true);
      const x = await api.exportAll();
      toast(`Export prêt : ${x.pages} pages, ${x.medias} fichiers (${bytes(x.size)}).`);
      await api.reveal(x.path).catch(() => {});
    } catch (e) { toast(errorText(e)); }
    finally { setBusy(false); }
  };

  const checkUpdate = async () => {
    setBusy(true);
    const u = await findUpdate();
    setBusy(false);
    if (u) window.dispatchEvent(new CustomEvent("atlas:update", { detail: u }));
    else toast("Atlas est à jour.");
  };

  return (
    <div className="page page-narrow fade-in">
      <div className="page-header"><div><h1>Paramètres</h1></div></div>

      <section className="settings-section">
        <h2>Apparence</h2>
        <p>Atlas reste sobre ; l’accent colore les éléments actifs.</p>
        <div className="setting-row">
          <div className="label">Thème</div>
          <div className="segmented" role="group" aria-label="Thème">
            {THEMES.map((t) => (
              <button key={t.id} type="button" aria-pressed={settings.theme === t.id} onClick={() => update("theme", t.id)}>{t.label}</button>
            ))}
          </div>
        </div>
        <div className="setting-row">
          <div className="label">Couleur d’accent</div>
          <div className="swatches" role="group" aria-label="Couleur d’accent">
            {ACCENTS.map((a) => (
              <button key={a.id} type="button" className="swatch" style={{ background: a.color }} aria-pressed={settings.accent === a.id}
                aria-label={a.label} title={a.label} onClick={() => update("accent", a.id)} />
            ))}
          </div>
        </div>
      </section>

      <section className="settings-section">
        <h2>Démarrage</h2>
        <p>Pour les rappels et notifications, Atlas peut rester discrètement près de l’horloge.</p>
        <div className="setting-row">
          <div><div className="label">Lancer Atlas au démarrage de Windows</div><div className="hint">Atlas s’ouvre réduit, sans fenêtre.</div></div>
          {autostart !== null && <Toggle checked={autostart} onChange={setStartup} label="Lancer au démarrage" />}
        </div>
        <div className="setting-row">
          <div><div className="label">Fermer = réduire près de l’horloge</div><div className="hint">Pour quitter vraiment : clic droit sur l’icône Atlas, puis « Quitter ».</div></div>
          <Toggle checked={settings.closeToTray} onChange={(v) => update("closeToTray", v)} label="Réduire à la fermeture" />
        </div>
      </section>

      <section className="settings-section">
        <h2>Rappels et capture</h2>
        <p>Les notifications Windows fonctionnent tant qu’Atlas tourne, même réduit près de l’horloge.</p>
        <div className="setting-row">
          <div><div className="label">Rappels des rendez-vous</div><div className="hint">Selon le rappel choisi pour chaque événement.</div></div>
          <Toggle checked={settings.remindersEnabled} onChange={(v) => update("remindersEnabled", v)} label="Rappels des rendez-vous" />
        </div>
        <div className="setting-row">
          <div><div className="label">Petit rappel de révision</div><div className="hint">Une notification par jour, seulement s’il y a des flashcards à revoir. Jamais d’insistance.</div></div>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            {settings.reviewReminder && (
              <input type="time" className="input" style={{ width: 110, height: 32 }} value={settings.reviewReminderTime}
                onChange={(e) => e.target.value && update("reviewReminderTime", e.target.value)} aria-label="Heure du rappel" />
            )}
            <Toggle checked={settings.reviewReminder} onChange={(v) => update("reviewReminder", v)} label="Rappel de révision" />
          </div>
        </div>
        <div className="setting-row">
          <div><div className="label">Nouvelles flashcards par jour</div><div className="hint">Les mots nouveaux arrivent par petites doses. Les cartes déjà vues reviennent toujours à leur date.</div></div>
          <select className="select" style={{ width: 90 }} value={settings.newCardsPerDay} onChange={(e) => update("newCardsPerDay", Number(e.target.value))} aria-label="Nouvelles cartes par jour">
            {[5, 10, 15, 20, 30, 50].map((n) => <option key={n} value={n}>{n}</option>)}
          </select>
        </div>
        <div className="setting-row">
          <div><div className="label">Statistiques de Mon quotidien</div><div className="hint">Purement informatives. Masquez-les si elles vous pèsent.</div></div>
          <Toggle checked={settings.showStats} onChange={(v) => update("showStats", v)} label="Afficher les statistiques" />
        </div>
        <div className="setting-row">
          <div><div className="label">Capture rapide</div><div className="hint">Noter dans le pense-bête depuis n’importe quelle application.</div></div>
          <span className="kbd" style={{ fontSize: 12, padding: "3px 8px" }}>Ctrl Alt N</span>
        </div>
      </section>

      <AiSettings />

      <section className="settings-section">
        <h2>Données</h2>
        <p>Tout est enregistré dans un seul dossier sur cet ordinateur. Pour changer de PC, copiez ce dossier.</p>
        {info && <div className="path-box">{info.dataDir}</div>}
        <div style={{ display: "flex", gap: 10, margin: "14px 0 6px" }}>
          <button className="btn" onClick={() => api.openDataDir().catch((e) => toast(errorText(e)))}><FolderOpen size={15} /> Ouvrir le dossier</button>
          <button className="btn" onClick={backupNow}><Save size={15} /> Sauvegarder maintenant</button>
          <button className="btn" onClick={exportAll} disabled={busy} title="Toutes vos pages en Markdown, les images et les données, dans un fichier ZIP"><Archive size={15} /> Tout exporter</button>
        </div>
        <div className="setting-row" style={{ alignItems: "flex-start" }}>
          <div>
            <div className="label">Sauvegardes</div>
            <div className="hint">Une copie automatique par jour, les 14 dernières sont conservées.</div>
          </div>
          <div style={{ textAlign: "right", fontSize: 13, color: "var(--muted)" }}>
            {backups.length === 0 ? "Aucune pour l’instant" : (
              <>
                <div>{backups.length} sauvegarde{backups.length > 1 ? "s" : ""}</div>
                <div>Dernière : {backupLabel(backups[0].fileName)} · {bytes(backups[0].size)}</div>
                <button className="link-btn" style={{ marginTop: 4 }} onClick={() => setShowBackups(!showBackups)}>{showBackups ? "Masquer" : "Revenir à une sauvegarde…"}</button>
              </>
            )}
          </div>
        </div>
        {showBackups && (
          <div className="backup-list">
            {backups.map((b) => (
              <div key={b.fileName} className="list-row" style={{ cursor: "default", padding: "8px 10px" }}>
                <History size={15} className="muted" />
                <div style={{ flex: 1 }}>
                  <div className="list-title" style={{ fontSize: 13.5 }}>{backupLabel(b.fileName)}</div>
                  <div className="list-meta">{b.fileName.includes("avant-restauration") ? "Avant une restauration" : b.automatic ? "Automatique" : "Manuelle"} · {bytes(b.size)}</div>
                </div>
                <button className="btn btn-sm" disabled={busy} onClick={() => restore(b)}><RotateCcw size={14} /> Restaurer</button>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="settings-section">
        <h2>Corbeille</h2>
        <p>Les pages supprimées restent ici jusqu’à leur suppression définitive.</p>
        {trash.length === 0 ? <p style={{ color: "var(--muted)", margin: 0 }}>La corbeille est vide.</p> : trash.map((p) => (
          <div key={p.id} className="list-row" style={{ cursor: "default" }}>
            <div style={{ flex: 1 }}>
              <div className="list-title">{p.title || "Sans titre"}</div>
              <div className="list-meta">Modifiée {relativeDate(p.updatedAt)}</div>
            </div>
            <button className="btn btn-sm" onClick={async () => { await api.restorePage(p.id); toast("Page restaurée."); loadTrash(); }}>
              <RotateCcw size={14} /> Restaurer
            </button>
            <button className="btn btn-sm btn-ghost btn-danger" onClick={async () => {
              if (!window.confirm(`Supprimer définitivement « ${p.title || "Sans titre"} » ? Cette action est irréversible.`)) return;
              try { await api.deletePageForever(p.id); loadTrash(); } catch (e) { toast(errorText(e)); }
            }}>
              <Trash2 size={14} /> Supprimer
            </button>
          </div>
        ))}
      </section>

      <section className="settings-section">
        <h2>À propos</h2>
        <p>Atlas {info?.version ?? ""} · vos données restent sur cet ordinateur, sans compte ni abonnement.</p>
        <div className="setting-row">
          <div><div className="label">Mises à jour automatiques</div><div className="hint">Atlas vérifie de temps en temps s’il existe une nouvelle version et vous la propose. Rien n’est installé sans votre accord.</div></div>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <button className="btn btn-sm" onClick={checkUpdate} disabled={busy}><RefreshCw size={14} /> Vérifier</button>
            <Toggle checked={settings.autoUpdate} onChange={(v) => update("autoUpdate", v)} label="Mises à jour automatiques" />
          </div>
        </div>
      </section>
    </div>
  );
}
