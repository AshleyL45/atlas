// Programme : file de séances souple, rythme, propositions, erreurs, charte.
import { ArrowDown, ArrowUp, GripVertical, RotateCcw } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { Modal } from "../../components/culture/shared";
import { AutoText, QuickAdd, RemoveBtn, Section, shortDate, useEnglish, useLoad } from "../../components/learning/common";
import { useToast } from "../../components/Toast";
import { api, errorText } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import {
  PROPOSAL_STATUS_LABELS, SESSION_KIND_LABELS, indicativeDates, learning,
  type ErrorEntry, type LearningContext, type ProposalStatus, type Session, type SessionKind,
} from "../../lib/learning";

export function ProgrammePage() {
  const en = useEnglish();
  const toast = useToast();
  const [ctx] = useLoad<LearningContext>(en ? () => learning.context(en.id) : null, ["learning"], [en?.id]);
  const [proposals] = useLoad(en ? () => learning.proposals(en.id) : null, ["learning"], [en?.id]);
  const [planned] = useLoad<Session[]>(en ? () => learning.sessions(en.id, "prevue") : null, ["learning"], [en?.id]);
  const [queue, setQueue] = useState<Session[]>([]);
  const [dragId, setDragId] = useState<string | null>(null);
  const [newKind, setNewKind] = useState<SessionKind>("apprentissage");
  const [showResolved, setShowResolved] = useState(false);
  const [errors] = useLoad<ErrorEntry[]>(en ? () => learning.errors(en.id, showResolved) : null, ["learning"], [en?.id, showResolved]);
  const [addingError, setAddingError] = useState(false);

  useEffect(() => { if (planned) setQueue(planned); }, [planned]);
  const dates = useMemo(() => indicativeDates(queue.length, ctx?.rhythmPerWeek ?? 3), [queue.length, ctx?.rhythmPerWeek]);
  if (!en || !ctx) return null;

  const commit = async (next: Session[]) => {
    setQueue(next);
    try { await learning.reorder(next.map((s) => s.id)); notifyChange("learning"); } catch (e) { toast(errorText(e)); }
  };
  const move = (i: number, d: number) => {
    const j = i + d;
    if (j < 0 || j >= queue.length) return;
    const next = [...queue];
    [next[i], next[j]] = [next[j], next[i]];
    void commit(next);
  };
  const setRhythm = async (n: number) => { await api.setSetting("rhythmPerWeek", n); notifyChange("learning"); };

  return (
    <div className="grid-3 programme">
      <section className="card span-2">
        <div className="card-head">
          <h2>File des prochaines séances</h2>
          <div className="rhythm">
            <span className="muted small">Rythme</span>
            <div className="segmented">
              {[1, 2, 3, 4, 5].map((n) => <button key={n} type="button" aria-pressed={ctx.rhythmPerWeek === n} onClick={() => setRhythm(n)}>{n}</button>)}
            </div>
            <span className="muted small">par semaine</span>
          </div>
        </div>
        <p className="muted small" style={{ margin: "-4px 0 12px" }}>Glissez pour réorganiser. Les dates sont indicatives : si vous sautez une séance, tout glisse simplement, rien ne s’accumule.</p>
        {queue.length === 0 && <p className="muted small">La file est vide.</p>}
        <div>
          {queue.map((s, i) => (
            <div key={s.id} className={`queue-row${dragId === s.id ? " dragging" : ""}`} draggable
              onDragStart={(e) => { setDragId(s.id); e.dataTransfer.effectAllowed = "move"; }}
              onDragEnd={() => { if (dragId) void commit(queue); setDragId(null); }}
              onDragOver={(e) => {
                e.preventDefault();
                if (!dragId || dragId === s.id) return;
                const from = queue.findIndex((x) => x.id === dragId);
                const next = [...queue];
                const [m] = next.splice(from, 1);
                next.splice(i, 0, m);
                setQueue(next);
              }}>
              <GripVertical size={15} className="grip" />
              <span className="queue-num">{i + 1}</span>
              <Link to={`/anglais/seances/${s.id}`} style={{ flex: 1, minWidth: 0, textDecoration: "none", color: "inherit" }}>
                <div className="list-title" style={{ fontSize: 14 }}>{s.title}</div>
                <div className="list-meta">{SESSION_KIND_LABELS[s.kind]}{s.objective ? ` · ${s.objective}` : ""}</div>
              </Link>
              <span className="muted small" style={{ whiteSpace: "nowrap" }}>{dates[i]?.toLocaleDateString("fr-FR", { weekday: "short", day: "numeric", month: "short" })}</span>
              <button className="icon-btn" aria-label="Monter" title="Monter" onClick={() => move(i, -1)} disabled={i === 0}><ArrowUp size={14} /></button>
              <button className="icon-btn" aria-label="Descendre" title="Descendre" onClick={() => move(i, 1)} disabled={i === queue.length - 1}><ArrowDown size={14} /></button>
            </div>
          ))}
        </div>
        <div style={{ display: "flex", gap: 8, marginTop: 10, alignItems: "center" }}>
          <div style={{ flex: 1 }}>
            <QuickAdd placeholder="Ajouter une séance à la fin de la file" onAdd={async (title) => { await learning.createSession(en.id, { title, kind: newKind }); notifyChange("learning"); }} />
          </div>
          <select className="select" style={{ width: 160 }} value={newKind} onChange={(e) => setNewKind(e.target.value as SessionKind)} aria-label="Type de séance">
            {Object.entries(SESSION_KIND_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
        </div>
      </section>

      <Section title="Mes propositions" action={<span className="muted small">L’IA en tient compte</span>}>
        <QuickAdd placeholder="J’aimerais travailler…" onAdd={async (t) => { await learning.addProposal(en.id, t); notifyChange("learning"); }} />
        <div style={{ marginTop: 6 }}>
          {proposals?.length === 0 && <p className="muted small" style={{ margin: "6px 2px" }}>Un sujet, une notion, une envie : proposez, et la suite du programme s’adaptera.</p>}
          {proposals?.map((p) => (
            <div key={p.id} className="mini-row" style={{ alignItems: "flex-start" }}>
              <div style={{ flex: 1 }}>
                <div style={{ textDecoration: p.status === "ecartee" ? "line-through" : undefined, color: p.status === "ecartee" ? "var(--muted)" : undefined }}>{p.text}</div>
                {p.response && <div className="muted small">{p.response}</div>}
              </div>
              <select className="mini-select" value={p.status} aria-label="Statut" onChange={async (e) => { await learning.setProposal(p.id, e.target.value as ProposalStatus); notifyChange("learning"); }}>
                {Object.entries(PROPOSAL_STATUS_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
              </select>
              <RemoveBtn onClick={async () => { await learning.deleteProposal(p.id); notifyChange("learning"); }} />
            </div>
          ))}
        </div>
      </Section>

      <section className="card span-2">
        <div className="card-head">
          <h2>Journal d’erreurs</h2>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="chip" aria-pressed={showResolved} onClick={() => setShowResolved(!showResolved)}>Afficher les erreurs résolues</button>
            <button className="btn btn-sm" onClick={() => setAddingError(true)}>Ajouter</button>
          </div>
        </div>
        {errors && errors.length === 0 && <p className="muted small" style={{ margin: 0 }}>Aucune erreur en cours. Les erreurs récurrentes guideront les prochains cours.</p>}
        {errors && errors.length > 0 && (
          <table className="table err-table">
            <thead><tr><th>Notion</th><th>J’ai dit</th><th>Correct</th><th>Fois</th><th /></tr></thead>
            <tbody>
              {errors.map((e) => (
                <tr key={e.id} style={{ opacity: e.resolvedAt ? 0.55 : 1 }}>
                  <td>{e.notion}{e.explanation && <div className="muted small">{e.explanation}</div>}</td>
                  <td className="wrong">{e.wrong}</td>
                  <td className="right">{e.correct}</td>
                  <td className="muted">{e.count} <span className="small">({shortDate(e.lastSeen)})</span></td>
                  <td style={{ textAlign: "right" }}>
                    {e.resolvedAt
                      ? <button className="icon-btn" title="Remettre en cours" aria-label="Remettre en cours" onClick={async () => { await learning.resolveError(e.id, false); notifyChange("learning"); }}><RotateCcw size={14} /></button>
                      : <button className="btn btn-sm btn-ghost" onClick={async () => { await learning.resolveError(e.id, true); notifyChange("learning"); }}>Acquis</button>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      <Section title="Notions à revoir">
        <QuickAdd placeholder="Ajouter une notion" onAdd={async (t) => { await learning.addReviewNotion(en.id, t); notifyChange("learning"); }} />
        <div style={{ marginTop: 6 }}>
          {ctx.reviewNotions.map((n) => (
            <div key={n.id} className="mini-row">
              <button type="button" className="mini-check" aria-label="Revu" onClick={async () => { await learning.reviewNotionDone(n.id); notifyChange("learning"); }} />
              <span style={{ flex: 1 }}>{n.notion}</span>
            </div>
          ))}
        </div>
      </Section>

      <section className="card span-2">
        <div className="card-head"><h2>Charte pédagogique</h2><span className="muted small">Modifiable à tout moment, transmise à l’IA</span></div>
        <AutoText className="auto-text charter" value={ctx.charter} rows={6} onSave={async (v) => { await api.setSetting("charter", v); notifyChange("learning"); toast("Charte enregistrée."); }} />
      </section>

      {addingError && <AddErrorModal subjectId={en.id} onClose={() => setAddingError(false)} />}
    </div>
  );
}

function AddErrorModal({ subjectId, onClose }: { subjectId: string; onClose: () => void }) {
  const [f, setF] = useState({ notion: "", wrong: "", correct: "", explanation: "" });
  const toast = useToast();
  const ok = async () => {
    try {
      await learning.addError(subjectId, f.notion, f.wrong, f.correct, f.explanation || null);
      notifyChange("learning");
      onClose();
    } catch (e) { toast(errorText(e)); }
  };
  return (
    <Modal title="Nouvelle erreur" onClose={onClose} width={480}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={ok}>Ajouter</button></div></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void ok(); }}>
        <label className="field"><span>Notion</span><input className="input" autoFocus value={f.notion} onChange={(e) => setF({ ...f, notion: e.target.value })} placeholder="Present perfect" /></label>
        <div className="field-row">
          <label className="field"><span>J’ai dit</span><input className="input" value={f.wrong} onChange={(e) => setF({ ...f, wrong: e.target.value })} /></label>
          <label className="field"><span>Correct</span><input className="input" value={f.correct} onChange={(e) => setF({ ...f, correct: e.target.value })} /></label>
        </div>
        <label className="field"><span>Explication (facultatif)</span><input className="input" value={f.explanation} onChange={(e) => setF({ ...f, explanation: e.target.value })} /></label>
      </form>
    </Modal>
  );
}
