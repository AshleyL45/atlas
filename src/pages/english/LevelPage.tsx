// Niveau CECRL par compétence : toujours daté et justifié.
import { Plus } from "lucide-react";
import { useState } from "react";
import { Modal } from "../../components/culture/shared";
import { longDate, useEnglish, useLoad } from "../../components/learning/common";
import { useToast } from "../../components/Toast";
import { errorText } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { today } from "../../lib/dates";
import { LEVELS, SKILLS, actorLabel, learning, skillLabel, type Assessment } from "../../lib/learning";

export function LevelPage() {
  const en = useEnglish();
  const [all] = useLoad<Assessment[]>(en ? () => learning.assessments(en.id) : null, ["learning"], [en?.id]);
  const [adding, setAdding] = useState<string | null>(null);
  if (!en || !all) return null;
  const current = new Map<string, Assessment>();
  all.forEach((a) => { if (!current.has(a.skill)) current.set(a.skill, a); });

  return (
    <div>
      <p className="muted small" style={{ margin: "0 0 16px" }}>Chaque niveau est daté et argumenté. Aucun changement sans justification, et une compétence pas encore testée reste simplement « à évaluer ».</p>
      <div className="level-grid">
        {SKILLS.map(([k, label]) => {
          const a = current.get(k);
          return (
            <div key={k} className="level-card">
              <div className="toolbar" style={{ alignItems: "flex-start" }}>
                <div style={{ fontWeight: 600 }}>{label}</div>
                <span className={`level-badge${a ? "" : " empty"}`}>{a?.level ?? "À évaluer"}</span>
              </div>
              <div className="level-scale">{LEVELS.map((l) => <span key={l} className={a && LEVELS.indexOf(l as (typeof LEVELS)[number]) <= LEVELS.indexOf(a.level as (typeof LEVELS)[number]) ? "on" : ""} />)}</div>
              {a ? <p className="small" style={{ margin: "8px 0 0", lineHeight: 1.5 }}>{a.justification}<span className="muted"> · {longDate(a.date)}, par {actorLabel(a.assessedBy)}</span></p>
                : <p className="muted small" style={{ margin: "8px 0 0" }}>Pas encore évalué.</p>}
              <button className="btn btn-sm btn-ghost" style={{ marginTop: 8, marginLeft: -8 }} onClick={() => setAdding(k)}><Plus size={14} /> Nouvelle évaluation</button>
            </div>
          );
        })}
      </div>

      <h2 style={{ fontSize: 15, margin: "28px 0 10px" }}>Historique</h2>
      {all.length === 0 && <p className="muted small">Aucune évaluation pour l’instant.</p>}
      {all.map((a) => (
        <div key={a.id} className="list-row" style={{ cursor: "default" }}>
          <span className="level-badge">{a.level}</span>
          <div style={{ flex: 1, minWidth: 0 }}>
            <div className="list-title">{skillLabel(a.skill)}</div>
            <div className="list-excerpt" style={{ whiteSpace: "normal" }}>{a.justification}</div>
          </div>
          <span className="list-meta" style={{ whiteSpace: "nowrap" }}>{longDate(a.date)} · {actorLabel(a.assessedBy)}</span>
        </div>
      ))}
      {adding && <AssessmentModal subjectId={en.id} skill={adding} current={current.get(adding)?.level} onClose={() => setAdding(null)} />}
    </div>
  );
}

function AssessmentModal({ subjectId, skill, current, onClose }: { subjectId: string; skill: string; current?: string; onClose: () => void }) {
  const [level, setLevel] = useState(current ?? "A2");
  const [just, setJust] = useState("");
  const [date, setDate] = useState(today());
  const toast = useToast();
  const ok = async () => {
    try { await learning.addAssessment(subjectId, skill, level, just, date); notifyChange("learning"); onClose(); } catch (e) { toast(errorText(e)); }
  };
  return (
    <Modal title={`Évaluer : ${skillLabel(skill)}`} onClose={onClose} width={480}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={ok} disabled={just.trim().length < 10}>Enregistrer</button></div></>}>
      <div className="form">
        <div className="field"><span>Niveau</span>
          <div className="segmented">{LEVELS.map((l) => <button key={l} type="button" aria-pressed={level === l} onClick={() => setLevel(l)}>{l}</button>)}</div>
        </div>
        <label className="field"><span>Justification</span>
          <textarea className="input" style={{ height: 100, paddingTop: 8 }} value={just} onChange={(e) => setJust(e.target.value)} placeholder="Sur quoi repose cette évaluation : séance, exercice, conversation…" autoFocus />
        </label>
        <label className="field"><span>Date</span><input className="input" type="date" value={date} onChange={(e) => setDate(e.target.value)} /></label>
      </div>
    </Modal>
  );
}
