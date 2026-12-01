// Cartes de l'accueil : anglais et lecture en cours.
import { BookOpen, Layers } from "lucide-react";
import { Link } from "react-router-dom";
import { learning, SESSION_KIND_LABELS, type Session } from "../../lib/learning";
import { useEnglish, useLoad } from "./common";

export function EnglishHomeCard() {
  const en = useEnglish();
  const [next] = useLoad<Session[]>(en ? () => learning.sessions(en.id, "prevue") : null, ["learning"], [en?.id]);
  const [due] = useLoad(() => learning.dueCount(), ["cards"]);
  const s = next?.[0];
  return (
    <section className="card">
      <div className="card-head"><h2>Prochaine séance d’anglais</h2><Link to="/anglais" className="card-link">Anglais</Link></div>
      {s ? (
        <Link to={`/anglais/seances/${s.id}`} className="list-row" style={{ margin: "0 -8px" }}>
          <div style={{ flex: 1, minWidth: 0 }}>
            <div className="list-title">{s.title}</div>
            <div className="list-meta">{SESSION_KIND_LABELS[s.kind]}{s.objective ? ` · ${s.objective}` : ""}</div>
          </div>
        </Link>
      ) : <p className="muted small" style={{ margin: 0 }}>Rien de prévu pour l’instant.</p>}
      {!!due && (
        <Link to="/anglais/flashcards/revision" className="btn btn-sm" style={{ marginTop: 12 }}><Layers size={14} /> {due} carte{due > 1 ? "s" : ""} à revoir</Link>
      )}
    </section>
  );
}

export function ReadingHomeCard() {
  const [books] = useLoad(() => learning.books(), ["reading"]);
  const b = books?.find((x) => x.status === "en_cours");
  return (
    <section className="card">
      <div className="card-head"><h2>Lecture en cours</h2><Link to="/anglais/lectures" className="card-link">Lectures</Link></div>
      {b ? (
        <Link to={`/anglais/lectures/${b.id}`} className="reading-mini">
          <BookOpen size={20} strokeWidth={1.6} />
          <div style={{ flex: 1 }}>
            <div style={{ fontWeight: 600 }}>{b.title}</div>
            <div className="muted small">{b.chaptersDone} chapitre{b.chaptersDone > 1 ? "s" : ""} lu{b.chaptersDone > 1 ? "s" : ""}{b.chaptersTotal ? ` sur ${b.chaptersTotal}` : ""}</div>
          </div>
        </Link>
      ) : <p className="muted small" style={{ margin: 0 }}>Aucune lecture en cours.</p>}
    </section>
  );
}
