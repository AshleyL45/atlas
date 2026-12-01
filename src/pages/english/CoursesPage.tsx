// Cours et fiches d'une matière, rangés en dossiers.
import { ChevronDown, ChevronRight, FileText, Folder, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { Modal } from "../../components/culture/shared";
import { shortDate, useEnglish, useLoad } from "../../components/learning/common";
import { useToast } from "../../components/Toast";
import { errorText } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { COURSE_KIND_LABELS, COURSE_STATUS_LABELS, learning, type Course, type CourseKind, type CourseStatus } from "../../lib/learning";

export function EnglishCourses() {
  const en = useEnglish();
  return en ? <CourseTree subjectId={en.id} /> : null;
}

export function CourseTree({ subjectId }: { subjectId: string }) {
  const [courses] = useLoad<Course[]>(() => learning.courses(subjectId), ["learning", "pages"], [subjectId]);
  const [filter, setFilter] = useState<CourseStatus | null>(null);
  const [creating, setCreating] = useState<{ parentId: string | null; kind: CourseKind } | null>(null);
  const [closed, setClosed] = useState<Set<string>>(new Set());
  if (!courses) return null;

  const match = (c: Course) => !filter || c.status === filter;
  const children = (pid: string | null) => courses.filter((c) => c.parentId === pid);
  const folders = courses.filter((c) => c.kind === "dossier");

  const renderNode = (c: Course, depth: number): JSX.Element | null => {
    const kids = children(c.pageId);
    const isFolder = c.kind === "dossier";
    const visibleKids = kids.map((k) => renderNode(k, depth + 1)).filter(Boolean);
    if (!isFolder && !match(c)) return null;
    if (isFolder && filter && visibleKids.length === 0) return null;
    const open = !closed.has(c.pageId);
    return (
      <div key={c.pageId}>
        <div className="course-row" style={{ paddingLeft: 8 + depth * 22 }}>
          {isFolder ? (
            <button className="icon-btn" style={{ width: 22, height: 22 }} aria-label={open ? "Replier" : "Déplier"}
              onClick={() => setClosed((s) => { const n = new Set(s); if (n.has(c.pageId)) n.delete(c.pageId); else n.add(c.pageId); return n; })}>
              {open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
            </button>
          ) : <span style={{ width: 22 }} />}
          {isFolder ? <Folder size={16} strokeWidth={1.7} className="muted" /> : <FileText size={16} strokeWidth={1.7} className="muted" />}
          <Link to={`/page/${c.pageId}`} className="course-title">{c.title || "Sans titre"}</Link>
          {!isFolder && <span className="muted small">{COURSE_KIND_LABELS[c.kind]}</span>}
          {!isFolder && c.lastReview && <span className="muted small">revu le {shortDate(c.lastReview)}</span>}
          {!isFolder && <span className={`pill status-${c.status}`}>{COURSE_STATUS_LABELS[c.status]}</span>}
          {isFolder && <button className="icon-btn" title="Ajouter dans ce dossier" aria-label="Ajouter dans ce dossier" onClick={() => setCreating({ parentId: c.pageId, kind: "cours" })}><Plus size={14} /></button>}
        </div>
        {isFolder && open && visibleKids}
      </div>
    );
  };

  const roots = children(null).concat(courses.filter((c) => c.parentId && !courses.some((p) => p.pageId === c.parentId)));

  return (
    <div>
      <div className="toolbar" style={{ marginBottom: 14 }}>
        <div className="chips">
          <button className="chip" aria-pressed={filter === null} onClick={() => setFilter(null)}>Tout</button>
          {(Object.keys(COURSE_STATUS_LABELS) as CourseStatus[]).map((s) => (
            <button key={s} className="chip" aria-pressed={filter === s} onClick={() => setFilter(filter === s ? null : s)}>{COURSE_STATUS_LABELS[s]}</button>
          ))}
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn btn-sm" onClick={() => setCreating({ parentId: null, kind: "dossier" })}><Folder size={14} /> Nouveau dossier</button>
          <button className="btn btn-primary btn-sm" onClick={() => setCreating({ parentId: null, kind: "cours" })}><Plus size={15} /> Nouveau cours</button>
        </div>
      </div>
      {courses.length === 0 ? (
        <div className="empty"><h3>Aucun cours pour l’instant</h3><p>Créez un cours ou une fiche. Les tableaux de vocabulaire qu’il contient deviendront des flashcards.</p></div>
      ) : <div className="card" style={{ padding: 8 }}>{roots.map((c) => renderNode(c, 0))}</div>}
      {creating && <NewCourseModal subjectId={subjectId} folders={folders} initial={creating} onClose={() => setCreating(null)} />}
    </div>
  );
}

function NewCourseModal({ subjectId, folders, initial, onClose }: {
  subjectId: string; folders: Course[]; initial: { parentId: string | null; kind: CourseKind }; onClose: () => void;
}) {
  const [title, setTitle] = useState("");
  const [kind, setKind] = useState<CourseKind>(initial.kind);
  const [parentId, setParentId] = useState<string | null>(initial.parentId);
  const toast = useToast();
  const navigate = useNavigate();
  const ok = async () => {
    if (!title.trim()) return;
    try {
      const c = await learning.createCourse({ subjectId, title: title.trim(), kind, parentId });
      notifyChange("learning");
      onClose();
      if (kind !== "dossier") navigate(`/page/${c.pageId}`);
    } catch (e) { toast(errorText(e)); }
  };
  return (
    <Modal title={kind === "dossier" ? "Nouveau dossier" : "Nouveau cours"} onClose={onClose} width={460}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={ok}>Créer</button></div></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void ok(); }}>
        <label className="field"><span>Titre</span><input className="input" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} /></label>
        <div className="field-row">
          <label className="field"><span>Type</span>
            <select className="select" value={kind} onChange={(e) => setKind(e.target.value as CourseKind)}>
              {Object.entries(COURSE_KIND_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
            </select>
          </label>
          <label className="field"><span>Dans le dossier</span>
            <select className="select" value={parentId ?? ""} onChange={(e) => setParentId(e.target.value || null)}>
              <option value="">Aucun</option>
              {folders.map((f) => <option key={f.pageId} value={f.pageId}>{f.title}</option>)}
            </select>
          </label>
        </div>
      </form>
    </Modal>
  );
}
