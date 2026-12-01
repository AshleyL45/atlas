// Calendrier : activités réalisées (pleines), séances prévues, rendez-vous.
// Vues mois, semaine et jour ; un clic sur une journée en montre le détail.
import { Check, ChevronLeft, ChevronRight, Lock, Plus } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router-dom";
import { useEnglish } from "../components/learning/common";
import { indicativeDates, learning, type Session } from "../lib/learning";
import { HabitIcon } from "../components/daily/HabitIcon";
import { EventModal } from "../components/daily/EventModal";
import { OccurrenceRow } from "../components/daily/UpcomingList";
import { agenda, daily, type CalEvent, type DayNote, type DoneEntry, type Occurrence } from "../lib/api";
import { useOnChange } from "../lib/bus";
import { addDays, addMonths, fr, monthGrid, sameMonth, startOfWeek, timeOf, today } from "../lib/dates";

type View = "mois" | "semaine" | "jour";

function DayDetail({ date, done, events, onOpen, onAdd }: {
  date: string; done: DoneEntry[]; events: Occurrence[]; onOpen: (e: CalEvent) => void; onAdd: () => void;
}) {
  const [note, setNote] = useState<DayNote | null>(null);
  useEffect(() => { daily.day(date).then((d) => setNote(d.note)).catch(() => setNote(null)); }, [date]);
  const myDone = done.filter((e) => e.date === date);
  const myEvents = events.filter((o) => o.start.slice(0, 10) === date);
  return (
    <>
      <div>
        <div className="muted small">{date === today() ? "Aujourd’hui" : fr.weekday(date)}</div>
        <h2 style={{ margin: "2px 0 0", fontSize: 20, fontWeight: 600 }}>{fr.dayMonth(date)}</h2>
      </div>
      <section className="card" style={{ padding: 16 }}>
        <div className="card-head" style={{ marginBottom: 4 }}><h2 style={{ fontSize: 13 }}>Réalisé</h2></div>
        {myDone.length === 0 ? <p className="muted small" style={{ margin: 0 }}>Rien de coché ce jour-là.</p> : myDone.map((e) => (
          <div key={e.habitId} className="done-pill"><Check size={13} color="var(--accent)" strokeWidth={2.5} /> {e.name} <span style={{ marginLeft: "auto" }}><HabitIcon name={e.icon} size={14} /></span></div>
        ))}
        <Link to={date === today() ? "/quotidien" : `/quotidien?jour=${date}`} className="card-link" style={{ display: "inline-block", marginTop: 8 }}>Modifier les cases de ce jour</Link>
      </section>
      <section className="card" style={{ padding: 16 }}>
        <div className="card-head" style={{ marginBottom: 0 }}>
          <h2 style={{ fontSize: 13 }}>Agenda</h2>
          <button className="card-link" onClick={onAdd} style={{ display: "inline-flex", alignItems: "center", gap: 4 }}><Plus size={12} /> Ajouter</button>
        </div>
        {myEvents.length === 0 ? <p className="muted small" style={{ margin: "6px 0 0" }}>Aucun événement.</p> : myEvents.map((o) => (
          <OccurrenceRow key={`${o.event.id}-${o.start}`} o={o} onOpen={onOpen} showDay={false} />
        ))}
      </section>
      <section className="card" style={{ padding: 16, background: "var(--bg-sidebar)" }}>
        <div className="private-tag" style={{ marginBottom: 6 }}><Lock size={11} /> Petit mot · privé</div>
        <p style={{ margin: 0, fontSize: 14, lineHeight: 1.55, color: note?.text ? "var(--text-2)" : "var(--muted)" }}>{note?.text || "Aucun mot ce jour-là."}</p>
      </section>
    </>
  );
}

function itemsFor(date: string, done: DoneEntry[], events: Occurrence[]) {
  return {
    done: done.filter((e) => e.date === date),
    events: events.filter((o) => o.start.slice(0, 10) === date),
  };
}

export function CalendarPage() {
  const [params, setParams] = useSearchParams();
  const selected = params.get("jour") ?? today();
  const view = (params.get("vue") as View) ?? "mois";
  const [done, setDone] = useState<DoneEntry[]>([]);
  const [events, setEvents] = useState<Occurrence[]>([]);
  const [modal, setModal] = useState<{ date: string; event?: CalEvent } | null>(null);
  const [sessions, setSessions] = useState<Session[]>([]);
  const [rhythm, setRhythm] = useState(3);
  const en = useEnglish();
  const navigate = useNavigate();

  const set = (patch: { jour?: string; vue?: View }) => {
    const next = { jour: patch.jour ?? selected, vue: patch.vue ?? view };
    setParams({ ...(next.jour !== today() ? { jour: next.jour } : {}), ...(next.vue !== "mois" ? { vue: next.vue } : {}) });
  };

  const range = useMemo(() => {
    if (view === "mois") { const g = monthGrid(selected); return { from: g[0], to: g[g.length - 1], days: g }; }
    if (view === "semaine") { const m = startOfWeek(selected); const days = Array.from({ length: 7 }, (_, i) => addDays(m, i)); return { from: days[0], to: days[6], days }; }
    return { from: selected, to: selected, days: [selected] };
  }, [view, selected]);

  const load = useCallback(() => {
    daily.doneEntries(range.from, range.to).then(setDone).catch(() => {});
    agenda.between(range.from, range.to).then(setEvents).catch(() => {});
  }, [range.from, range.to]);
  useEffect(load, [load]);
  useOnChange(["habits", "events"], load);

  // Séances d'anglais : faites (à leur date) et prévues (dates indicatives du programme).
  const loadSessions = useCallback(() => {
    if (!en) return;
    learning.context(en.id).then((c) => setRhythm(c.rhythmPerWeek)).catch(() => {});
    learning.sessions(en.id).then(setSessions).catch(() => {});
  }, [en]);
  useEffect(loadSessions, [loadSessions]);
  useOnChange(["learning"], loadSessions);
  const allEvents = useMemo(() => {
    const planned = sessions.filter((s) => s.status === "prevue").sort((a, b) => (a.queuePos ?? 0) - (b.queuePos ?? 0));
    const dates = indicativeDates(planned.length, rhythm);
    const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const asOcc = (s: Session, date: string, prevue: boolean): Occurrence => ({
      start: `${date}T00:00`, end: null,
      event: { id: `session:${s.id}`, title: `Anglais · ${s.title.replace(/^Séance [^:]{1,12}:\s*/, "")}${prevue ? " (indicatif)" : ""}`, start: `${date}T00:00`, end: null, allDay: true, kind: "seance", location: null, notes: null, reminderMinutes: null, recurrence: null },
    });
    const extra: Occurrence[] = [
      ...sessions.filter((s) => s.status === "faite" && s.date).map((s) => asOcc(s, s.date as string, false)),
      ...planned.map((s, i) => asOcc(s, s.date ?? iso(dates[i]), !s.date)),
    ].filter((o) => o.start.slice(0, 10) >= range.from && o.start.slice(0, 10) <= range.to);
    return [...events, ...extra];
  }, [events, sessions, rhythm, range.from, range.to]);
  const openEvent = (date: string, ev: CalEvent) => {
    if (ev.id.startsWith("session:")) navigate(`/anglais/seances/${ev.id.slice(8)}`);
    else setModal({ date, event: ev });
  };

  const step = (dir: 1 | -1) => {
    if (view === "mois") set({ jour: addMonths(selected, dir) });
    else set({ jour: addDays(selected, view === "semaine" ? 7 * dir : dir) });
  };
  const title = view === "mois" ? fr.monthYear(selected)
    : view === "semaine" ? `Semaine du ${fr.dayMonth(range.from)}`
    : fr.relativeDay(selected);

  return (
    <div className="page fade-in" style={{ maxWidth: 1320 }}>
      <div className="cal-layout">
        <div className="cal-main">
          <div className="cal-toolbar">
            <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <h1>{title}</h1>
              <button className="icon-btn" aria-label="Précédent" onClick={() => step(-1)}><ChevronLeft size={18} /></button>
              <button className="icon-btn" aria-label="Suivant" onClick={() => step(1)}><ChevronRight size={18} /></button>
              <button className="btn btn-sm" onClick={() => set({ jour: today() })}>Aujourd’hui</button>
            </div>
            <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
              <div className="segmented" role="group" aria-label="Vue">
                {(["jour", "semaine", "mois"] as View[]).map((v) => (
                  <button key={v} type="button" aria-pressed={view === v} onClick={() => set({ vue: v })}>{v.charAt(0).toUpperCase() + v.slice(1)}</button>
                ))}
              </div>
              <button className="btn btn-primary btn-sm" onClick={() => setModal({ date: selected })}><Plus size={14} /> Événement</button>
            </div>
          </div>
          <div className="legend" style={{ marginBottom: 12 }}>
            <span><span className="dot-done" />Réalisé</span>
            <span><span className="dot-plan" />Séance prévue</span>
            <span><span className="dot-rdv" />Rendez-vous</span>
          </div>

          {view === "mois" && (
            <div className="cal-grid">
              <div className="cal-head">{["Lun.", "Mar.", "Mer.", "Jeu.", "Ven.", "Sam.", "Dim."].map((d) => <div key={d}>{d}</div>)}</div>
              <div className="cal-cells">
                {range.days.map((d) => {
                  const it = itemsFor(d, done, allEvents);
                  const lines = [
                    ...it.events.map((o) => ({ key: `e${o.event.id}${o.start}`, dot: o.event.kind === "seance" ? "dot-plan" : "dot-rdv", time: o.event.allDay ? "" : timeOf(o.start), text: o.event.title })),
                    ...it.done.map((e) => ({ key: `d${e.habitId}`, dot: "dot-done", time: "", text: e.name })),
                  ];
                  return (
                    <button key={d} type="button" className={`cal-cell${sameMonth(d, selected) ? "" : " other"}${d === today() ? " is-today" : ""}${d === selected ? " selected" : ""}`}
                      onClick={() => set({ jour: d })} onDoubleClick={() => setModal({ date: d })} aria-label={`${fr.relativeDay(d)}, ${lines.length} élément${lines.length > 1 ? "s" : ""}`}>
                      <span className="cal-num">{Number(d.slice(8))}</span>
                      {lines.slice(0, 3).map((l) => (
                        <span key={l.key} className="cal-item"><span className={l.dot} />{l.time && <span className="t">{l.time}</span>}<span>{l.text}</span></span>
                      ))}
                      {lines.length > 3 && <span className="cal-more">+ {lines.length - 3}</span>}
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {view === "semaine" && (
            <div className="week-cols">
              {range.days.map((d) => {
                const it = itemsFor(d, done, allEvents);
                return (
                  <div key={d} role="button" tabIndex={0} className={`week-col${d === today() ? " is-today" : ""}${d === selected ? " selected" : ""}`}
                    onClick={() => set({ jour: d })} onDoubleClick={() => setModal({ date: d })} onKeyDown={(e) => e.key === "Enter" && set({ jour: d })}>
                    <div className="week-col-head"><span className="wd">{fr.weekdayShort(d)}</span><span className="num">{Number(d.slice(8))}</span></div>
                    {it.events.map((o) => (
                      <button key={`${o.event.id}${o.start}`} type="button" className={`ev-pill ${o.event.kind}`} style={{ textAlign: "left", borderTop: "none", borderRight: "none", borderBottom: "none", cursor: "pointer", color: "var(--text)", font: "inherit", fontSize: 12 }}
                        onClick={(e) => { e.stopPropagation(); openEvent(d, o.event); }}>
                        <span className="t">{o.event.allDay ? "Journée" : `${timeOf(o.start)}${o.end ? `–${timeOf(o.end)}` : ""}`}</span>{o.event.title}
                      </button>
                    ))}
                    {it.done.map((e) => <div key={e.habitId} className="done-pill"><span className="dot-done" /> {e.name}</div>)}
                  </div>
                );
              })}
            </div>
          )}

          {view === "jour" && (
            <div style={{ maxWidth: 560, display: "flex", flexDirection: "column", gap: 14 }}>
              <DayDetail date={selected} done={done} events={allEvents} onOpen={(ev) => openEvent(selected, ev)} onAdd={() => setModal({ date: selected })} />
            </div>
          )}
        </div>

        {view !== "jour" && (
          <aside className="cal-aside" aria-label="Détail de la journée">
            <DayDetail date={selected} done={done} events={allEvents} onOpen={(ev) => openEvent(selected, ev)} onAdd={() => setModal({ date: selected })} />
          </aside>
        )}
      </div>
      {modal && <EventModal date={modal.date} event={modal.event} onClose={() => setModal(null)} />}
    </div>
  );
}
