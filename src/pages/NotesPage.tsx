import { Plus, Search } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useToast } from "../components/Toast";
import { api, errorText, type PageSummary } from "../lib/api";
import { relativeDate } from "../lib/format";

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

export function NotesPage() {
  const [notes, setNotes] = useState<PageSummary[] | null>(null);
  const [filter, setFilter] = useState("");
  const navigate = useNavigate();
  const toast = useToast();

  useEffect(() => { api.listPages("notes").then(setNotes).catch((e) => { toast(errorText(e)); setNotes([]); }); }, [toast]);

  const shown = useMemo(() => {
    const q = norm(filter.trim());
    if (!notes || !q) return notes;
    return notes.filter((n) => norm(`${n.title} ${n.excerpt}`).includes(q));
  }, [notes, filter]);

  const create = async () => {
    try {
      const p = await api.createPage({ space: "notes" });
      navigate(`/page/${p.id}`);
    } catch (e) {
      toast(errorText(e));
    }
  };

  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <h1>Notes personnelles</h1>
          <p>{notes ? `${notes.length} note${notes.length > 1 ? "s" : ""}` : " "}</p>
        </div>
        <div style={{ display: "flex", gap: 10 }}>
          <label className="input-with-icon" style={{ width: 280 }}>
            <Search size={15} strokeWidth={1.8} />
            <span className="sr-only">Filtrer les notes</span>
            <input className="input" value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filtrer…" />
          </label>
          <button className="btn btn-primary" onClick={create}><Plus size={16} strokeWidth={2} /> Nouvelle note</button>
        </div>
      </div>

      {shown && shown.length === 0 && !filter && (
        <div className="empty">
          <h3>Aucune note pour l’instant</h3>
          <p>Une idée, un brouillon, une liste : tout commence par une page blanche. Tapez « / » dans une note pour insérer titres, encadrés, tableaux ou images.</p>
          <button className="btn btn-primary" onClick={create}><Plus size={16} /> Écrire une première note</button>
        </div>
      )}
      {shown && shown.length === 0 && filter && <p style={{ color: "var(--muted)" }}>Aucune note ne correspond à « {filter} ».</p>}

      {shown && shown.length > 0 && (
        <div className="grid-3">
          {shown.map((n) => (
            <Link key={n.id} to={`/page/${n.id}`} className="note-card">
              <span className="title">{n.title || "Sans titre"}</span>
              <span className="excerpt">{n.excerpt || "Page vide"}</span>
              <span className="meta">Modifiée {relativeDate(n.updatedAt)}</span>
            </Link>
          ))}
        </div>
      )}
    </div>
  );
}
