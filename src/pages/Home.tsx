// Tableau de bord : où j'en suis aujourd'hui, en un coup d'œil.
import { Plus } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { DayNoteBox } from "../components/daily/DayNoteBox";
import { HabitChecklist, useDay } from "../components/daily/HabitChecklist";
import { CaptureInput, InboxRow, useInbox } from "../components/daily/InboxList";
import { UpcomingList } from "../components/daily/UpcomingList";
import { WeekStrip } from "../components/daily/WeekStrip";
import { useToast } from "../components/Toast";
import { EnglishHomeCard, ReadingHomeCard } from "../components/learning/HomeCards";
import { api, errorText, type PageSummary } from "../lib/api";
import { useOnChange } from "../lib/bus";
import { today } from "../lib/dates";
import { greeting, relativeDate, todayLabel } from "../lib/format";
import { spaceLabel } from "../lib/spaces";

function DoneCount({ date }: { date: string }) {
  const { day } = useDay(date);
  if (!day || day.habits.length === 0) return null;
  const n = day.habits.filter((h) => h.done).length;
  if (n === 0) return null;
  return <span className="muted small">{`${n} faite${n > 1 ? "s" : ""}`}</span>;
}

export function Home() {
  const [recent, setRecent] = useState<PageSummary[] | null>(null);
  const { items } = useInbox(false);
  const navigate = useNavigate();
  const toast = useToast();
  const date = today();

  const loadRecent = useCallback(() => {
    api.recentPages(5).then((r) => setRecent(r.filter((p) => p.space !== "journal"))).catch(() => setRecent([]));
  }, []);
  useEffect(loadRecent, [loadRecent]);
  useOnChange(["pages"], loadRecent);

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
        <section className="card">
          <div className="card-head">
            <h2>Aujourd’hui</h2>
            <DoneCount date={date} />
          </div>
          <HabitChecklist date={date} emptyHint={<>Aucune action prévue aujourd’hui. <Link to="/quotidien" className="card-link">Ajouter une action</Link></>} />
          <Link to="/quotidien" className="card-link" style={{ display: "inline-block", marginTop: 10, paddingLeft: 8 }}>Gérer mes actions</Link>
        </section>

        <div style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <section className="card">
            <div className="card-head"><h2>Petit mot du jour</h2></div>
            <DayNoteBox date={date} />
          </section>
          <section className="card">
            <div className="card-head">
              <h2>Cette semaine</h2>
              <Link to="/calendrier" className="card-link">Calendrier</Link>
            </div>
            <WeekStrip />
          </section>
        </div>

        <section className="card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          <div className="card-head" style={{ marginBottom: 0 }}>
            <h2>Pense-bête</h2>
            <Link to="/pense-bete" className="card-link">Tout voir</Link>
          </div>
          <CaptureInput />
          <div>
            {items?.slice(0, 5).map((it) => <InboxRow key={it.id} item={it} />)}
            {items && items.length === 0 && <p className="muted small" style={{ margin: "4px 0" }}>Rien en attente. Notez ici tout ce qui vous passe par la tête.</p>}
            {items && items.length > 5 && <Link to="/pense-bete" className="card-link">+ {items.length - 5} autre{items.length - 5 > 1 ? "s" : ""}</Link>}
          </div>
          <span className="muted small" style={{ marginTop: "auto" }}>Astuce : <span className="kbd">Ctrl Alt N</span> pour noter depuis n’importe où.</span>
        </section>

        <section className="card">
          <div className="card-head">
            <h2>À venir</h2>
            <Link to="/calendrier" className="card-link">Ajouter</Link>
          </div>
          <UpcomingList limit={4} />
        </section>

        <EnglishHomeCard />
        <ReadingHomeCard />

        <section className="card" style={{ gridColumn: "1 / -1" }}>
          <div className="card-head">
            <h2>Dernières pages</h2>
            <Link to="/notes" className="card-link">Toutes les notes</Link>
          </div>
          {recent && recent.length === 0 && <p className="muted small" style={{ margin: 0 }}>Vos pages récentes apparaîtront ici.</p>}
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
      </div>
    </div>
  );
}
