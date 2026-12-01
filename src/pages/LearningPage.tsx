// Mes apprentissages : les matières, et pour chacune ses dossiers, cours et fiches.
import { Archive, ChevronLeft, GraduationCap, Languages, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { PromptModal } from "../components/culture/shared";
import { useLoad } from "../components/learning/common";
import { useToast } from "../components/Toast";
import { errorText } from "../lib/api";
import { notifyChange } from "../lib/bus";
import { learning, type Subject } from "../lib/learning";
import { CourseTree } from "./english/CoursesPage";

export function LearningPage() {
  const [subjects] = useLoad<Subject[]>(() => learning.subjects(), ["learning"]);
  const [creating, setCreating] = useState(false);
  const navigate = useNavigate();
  const toast = useToast();
  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <h1>Mes apprentissages</h1>
          <p>Vos matières et formations, organisées en dossiers, cours et fiches.</p>
        </div>
        <button className="btn btn-primary" onClick={() => setCreating(true)}><Plus size={16} /> Nouvelle matière</button>
      </div>
      <div className="deck-grid">
        {subjects?.map((s) => (
          <Link key={s.id} to={s.isLanguage && s.name === "Anglais" ? "/anglais" : `/apprentissages/${s.id}`} className="deck-card subject-card">
            <span className="subject-icon">{s.isLanguage ? <Languages size={20} strokeWidth={1.7} /> : <GraduationCap size={20} strokeWidth={1.7} />}</span>
            <div className="deck-name">{s.name}</div>
            <div className="muted small">{s.isLanguage ? "Séances, programme, flashcards et lectures" : "Dossiers, cours et fiches"}</div>
          </Link>
        ))}
      </div>
      {creating && (
        <PromptModal title="Nouvelle matière" label="Nom de la matière" confirm="Créer" onClose={() => setCreating(false)}
          onSubmit={async (name) => { try { const s = await learning.createSubject(name); notifyChange("learning"); navigate(`/apprentissages/${s.id}`); } catch (e) { toast(errorText(e)); } }} />
      )}
    </div>
  );
}

export function SubjectPage() {
  const { id = "" } = useParams();
  const [subjects] = useLoad<Subject[]>(() => learning.subjects(true), ["learning"]);
  const [renaming, setRenaming] = useState(false);
  const navigate = useNavigate();
  const s = subjects?.find((x) => x.id === id);
  if (!subjects) return null;
  if (!s) return <div className="page"><div className="empty"><h3>Matière introuvable</h3><Link className="btn" to="/apprentissages">Retour</Link></div></div>;
  return (
    <div className="page fade-in">
      <Link to="/apprentissages" className="card-link back-link"><ChevronLeft size={14} /> Mes apprentissages</Link>
      <div className="page-header">
        <div><h1 onDoubleClick={() => setRenaming(true)} title="Double-cliquez pour renommer">{s.name}</h1></div>
        <button className="btn btn-sm btn-ghost" onClick={async () => { await learning.updateSubject(s.id, undefined, true); notifyChange("learning"); navigate("/apprentissages"); }}><Archive size={14} /> Archiver</button>
      </div>
      <CourseTree subjectId={s.id} />
      {renaming && <PromptModal title="Renommer la matière" label="Nom" initial={s.name} onClose={() => setRenaming(false)} onSubmit={async (n) => { await learning.updateSubject(s.id, n); notifyChange("learning"); }} />}
    </div>
  );
}
