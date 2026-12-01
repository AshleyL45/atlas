// Séances : la liste, et le compte rendu complet d'une séance.
import { Check, ChevronLeft, Plus, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { PromptModal } from "../../components/culture/shared";
import { AutoText, longDate, shortDate, useEnglish, useLoad } from "../../components/learning/common";
import { useToast } from "../../components/Toast";
import { errorText } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { today } from "../../lib/dates";
import {
  SESSION_FIELD_LABELS, SESSION_KIND_LABELS, SESSION_STATUS_LABELS, actorLabel, learning,
  type Session, type SessionKind, type SessionPatch, type SessionStatus, type SessionTextField,
} from "../../lib/learning";

export function SessionsPage() {
  const en = useEnglish();
  const [all] = useLoad<Session[]>(en ? () => learning.sessions(en.id) : null, ["learning"], [en?.id]);
  const [creating, setCreating] = useState(false);
  const navigate = useNavigate();
  const toast = useToast();
  if (!en || !all) return null;
  const done = all.filter((s) => s.status === "faite").sort((a, b) => (b.date ?? "").localeCompare(a.date ?? "") || (b.doneAt ?? "").localeCompare(a.doneAt ?? ""));
  const planned = all.filter((s) => s.status === "prevue");

  return (
    <div>
      <div className="toolbar" style={{ marginBottom: 16 }}>
        <span className="muted small">{done.length} séance{done.length > 1 ? "s" : ""} faite{done.length > 1 ? "s" : ""} · {planned.length} prévue{planned.length > 1 ? "s" : ""}</span>
        <button className="btn btn-primary btn-sm" onClick={() => setCreating(true)}><Plus size={15} /> Nouvelle séance</button>
      </div>
      {done.length === 0 && <div className="empty"><h3>Pas encore de compte rendu</h3><p>Après chaque séance, son compte rendu complet sera rangé ici.</p></div>}
      {done.map((s) => (
        <Link key={s.id} to={`/anglais/seances/${s.id}`} className="list-row">
          <div className="date-tile"><b>{s.date ? new Date(`${s.date}T12:00`).getDate() : "·"}</b><span>{s.date ? new Date(`${s.date}T12:00`).toLocaleDateString("fr-FR", { month: "short" }) : ""}</span></div>
          <div style={{ flex: 1, minWidth: 0 }}>
            <div className="list-title">{s.title}</div>
            <div className="list-excerpt">{s.appreciation || s.objective || ""}</div>
          </div>
          <span className="pill">{SESSION_KIND_LABELS[s.kind]}</span>
        </Link>
      ))}
      {planned.length > 0 && (
        <p className="muted small" style={{ marginTop: 20 }}>Les séances prévues se trouvent dans le <Link className="card-link" to="/anglais/programme">programme</Link>.</p>
      )}
      {creating && (
        <PromptModal title="Nouvelle séance" label="Titre" confirm="Créer" onClose={() => setCreating(false)}
          onSubmit={async (title) => {
            try { const s = await learning.createSession(en.id, { title }); notifyChange("learning"); navigate(`/anglais/seances/${s.id}`); } catch (e) { toast(errorText(e)); }
          }} />
      )}
    </div>
  );
}

const REPORT_GROUPS: { title: string; fields: SessionTextField[] }[] = [
  { title: "Préparation", fields: ["objective"] },
  { title: "Pendant la séance", fields: ["content", "notions", "exercises", "answers"] },
  { title: "Corrections", fields: ["errors", "corrections", "pronunciation"] },
  { title: "Bilan", fields: ["strengths", "difficulties", "understanding", "appreciation", "grade", "toReview", "recommendations"] },
];

export function SessionView() {
  const { id = "" } = useParams();
  const [s, setS] = useState<Session | null>(null);
  const [showAll, setShowAll] = useState(false);
  const toast = useToast();
  const navigate = useNavigate();
  useEffect(() => { learning.session(id).then(setS).catch((e) => toast(errorText(e))); }, [id, toast]);
  if (!s) return null;

  const save = async (patch: SessionPatch) => {
    try { const n = await learning.updateSession(s.id, patch); setS(n); notifyChange("learning"); } catch (e) { toast(errorText(e)); }
  };
  const filled = (f: SessionTextField) => !!(s[f] ?? "").trim();

  return (
    <div className="session-view">
      <Link to={s.status === "prevue" ? "/anglais/programme" : "/anglais/seances"} className="card-link back-link"><ChevronLeft size={14} /> {s.status === "prevue" ? "Programme" : "Séances"}</Link>
      <input className="session-title" value={s.title} aria-label="Titre de la séance" onChange={(e) => setS({ ...s, title: e.target.value })} onBlur={(e) => e.target.value.trim() && save({ title: e.target.value })} />
      <div className="props">
        <span className="k">Type</span>
        <div className="v"><select value={s.kind} onChange={(e) => save({ kind: e.target.value as SessionKind })}>
          {Object.entries(SESSION_KIND_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
        </select></div>
        <span className="k">Statut</span>
        <div className="v">
          <select value={s.status} onChange={(e) => save({ status: e.target.value as SessionStatus })}>
            {Object.entries(SESSION_STATUS_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
          {s.status === "prevue" && <button className="btn btn-sm" onClick={() => save({ status: "faite", date: s.date ?? today() })}><Check size={14} /> Marquer comme faite</button>}
        </div>
        <span className="k">Date</span>
        <div className="v"><input type="date" value={s.date ?? ""} onChange={(e) => save({ date: e.target.value || null })} />{s.date && <span className="muted small">{longDate(s.date)}</span>}</div>
        <span className="k">Durée</span>
        <div className="v"><input type="number" min={0} step={5} style={{ width: 90 }} value={s.durationMin ?? ""} placeholder="min"
          onChange={(e) => setS({ ...s, durationMin: e.target.value ? Number(e.target.value) : null })}
          onBlur={(e) => save({ durationMin: e.target.value ? Number(e.target.value) : null })} /><span className="muted small">minutes</span></div>
        <span className="k">Créée par</span>
        <div className="v muted small">{actorLabel(s.createdBy)}, le {shortDate(s.createdAt)}</div>
      </div>

      {REPORT_GROUPS.map((g) => {
        const visible = showAll ? g.fields : g.fields.filter((f) => filled(f) || f === "objective" || (s.status === "faite" && ["appreciation", "strengths", "difficulties", "toReview"].includes(f)));
        if (visible.length === 0) return null;
        return (
          <section key={g.title} className="report-group">
            <h3>{g.title}</h3>
            {visible.map((f) => (
              <div key={f} className="report-field">
                <label>{SESSION_FIELD_LABELS[f]}</label>
                <AutoText value={s[f]} onSave={(v) => save({ [f]: v })} placeholder="…" />
              </div>
            ))}
          </section>
        );
      })}
      <div style={{ display: "flex", gap: 8, marginTop: 18 }}>
        <button className="btn btn-sm" onClick={() => setShowAll(!showAll)}>{showAll ? "Masquer les rubriques vides" : "Afficher toutes les rubriques"}</button>
        <span style={{ flex: 1 }} />
        <button className="btn btn-sm btn-ghost" onClick={async () => {
          try { await learning.deleteSession(s.id); notifyChange("learning"); toast("Séance supprimée."); navigate(-1); } catch (e) { toast(errorText(e)); }
        }}><Trash2 size={14} /> Supprimer</button>
      </div>
    </div>
  );
}
