import { ArrowRight, Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useToast } from "../components/Toast";
import { api, errorText, type PageSummary } from "../lib/api";
import { greeting, relativeDate, todayLabel } from "../lib/format";
import { spaceLabel } from "../lib/spaces";

const ROADMAP = [
  { phase: 2, title: "Organisation", text: "Actions du jour, petit mot, pense-bête, calendrier et rappels." },
  { phase: 3, title: "Connaissances", text: "Carnet de culture, frise, banque de thèmes, liens entre pages." },
  { phase: 4, title: "Anglais", text: "Séances, programme, flashcards, lectures par chapitre." },
  { phase: 5, title: "Claude", text: "Connexion directe et mode copier-coller, journal de l’IA." },
];

export function Home() {
  const [recent, setRecent] = useState<PageSummary[] | null>(null);
  const navigate = useNavigate();
  const toast = useToast();
  useEffect(() => { api.recentPages(6).then(setRecent).catch(() => setRecent([])); }, []);

  const newNote = async () => {
    try { const p = await api.createPage({ space: "notes" }); navigate(`/page/${p.id}`); } catch (e) { toast(errorText(e)); }
  };

  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <div className="eyebrow">{todayLabel()}</div>
          <h1>{greeting()}</h1>
        </div>
        <button className="btn btn-primary" onClick={newNote}><Plus size={16} strokeWidth={2} /> Nouvelle note</button>
      </div>

      <div className="grid-3">
        <section className="card span-2">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "baseline" }}>
            <h2>Dernières pages</h2>
            <Link to="/notes" style={{ fontSize: 12, color: "var(--muted)", textDecoration: "none" }}>Toutes les notes</Link>
          </div>
          {recent && recent.length === 0 && (
            <p style={{ color: "var(--muted)", margin: 0 }}>Vos pages récentes apparaîtront ici. Commencez par une note.</p>
          )}
          {recent?.map((p) => (
            <Link key={p.id} to={`/page/${p.id}`} className="list-row">
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className="list-title">{p.title || "Sans titre"}</div>
                <div className="list-excerpt">{p.excerpt || "Page vide"}</div>
              </div>
              <span className="list-meta" style={{ whiteSpace: "nowrap" }}>{spaceLabel(p.space)} · {relativeDate(p.updatedAt)}</span>
            </Link>
          ))}
        </section>

        <section className="card card-soft">
          <h2>Raccourcis</h2>
          <ul style={{ margin: 0, padding: 0, listStyle: "none", display: "flex", flexDirection: "column", gap: 12, fontSize: 13.5, color: "var(--text-2)" }}>
            <li><span className="kbd">Ctrl K</span>&nbsp; rechercher partout</li>
            <li><span className="kbd">Ctrl N</span>&nbsp; nouvelle note</li>
            <li><span className="kbd">/</span>&nbsp; insérer un bloc dans une page</li>
            <li>Glissez ou collez une image directement dans une page.</li>
          </ul>
        </section>

        <section className="card span-2" style={{ gridColumn: "1 / -1" }}>
          <h2>Bientôt dans Atlas</h2>
          <div className="grid-2" style={{ gridTemplateColumns: "repeat(4, minmax(0, 1fr))", gap: 16 }}>
            {ROADMAP.map((r) => (
              <div key={r.phase} style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <span className="pill pill-accent" style={{ alignSelf: "flex-start" }}>Phase {r.phase}</span>
                <strong style={{ fontWeight: 600 }}>{r.title}</strong>
                <span style={{ fontSize: 13, color: "var(--muted)" }}>{r.text}</span>
              </div>
            ))}
          </div>
          <Link to="/parametres" style={{ display: "inline-flex", alignItems: "center", gap: 6, marginTop: 16, fontSize: 13, color: "var(--accent-text)", textDecoration: "none" }}>
            Personnaliser l’apparence <ArrowRight size={14} />
          </Link>
        </section>
      </div>
    </div>
  );
}
