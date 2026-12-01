// La semaine en cours : points pleins = réalisé, points vides = séance prévue,
// petits carrés gris = rendez-vous.
import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { agenda, daily, type DoneEntry, type Occurrence } from "../../lib/api";
import { useOnChange } from "../../lib/bus";
import { addDays, fr, startOfWeek, today } from "../../lib/dates";

export function WeekStrip() {
  const navigate = useNavigate();
  const t = today();
  const monday = startOfWeek(t);
  const days = Array.from({ length: 7 }, (_, i) => addDays(monday, i));
  const [done, setDone] = useState<DoneEntry[]>([]);
  const [events, setEvents] = useState<Occurrence[]>([]);

  const load = useCallback(() => {
    const sunday = addDays(monday, 6);
    daily.doneEntries(monday, sunday).then(setDone).catch(() => {});
    agenda.between(monday, sunday).then(setEvents).catch(() => {});
  }, [monday]);
  useEffect(load, [load]);
  useOnChange(["habits", "events"], load);

  return (
    <>
      <div className="week-strip">
        {days.map((d) => {
          const n = done.filter((e) => e.date === d).length;
          const ev = events.filter((o) => o.start.slice(0, 10) === d);
          const seances = ev.filter((o) => o.event.kind === "seance").length;
          const rdv = ev.length - seances;
          const dots = [
            ...Array.from({ length: Math.min(n, 3) }, (_, i) => <span key={`d${i}`} className="dot-done" />),
            ...Array.from({ length: Math.min(seances, 2) }, (_, i) => <span key={`s${i}`} className="dot-plan" />),
            ...Array.from({ length: Math.min(rdv, 2) }, (_, i) => <span key={`r${i}`} className="dot-rdv" />),
          ].slice(0, 4);
          return (
            <button key={d} type="button" className={`week-day${d === t ? " is-today" : ""}`} onClick={() => navigate(`/calendrier?jour=${d}`)}
              aria-label={`${fr.relativeDay(d)} : ${n} action${n > 1 ? "s" : ""} réalisée${n > 1 ? "s" : ""}, ${ev.length} événement${ev.length > 1 ? "s" : ""}`}>
              <span className="wd">{fr.weekdayShort(d).slice(0, 3)}</span>
              <span className="num">{Number(d.slice(8))}</span>
              <span className="dots">{dots}</span>
            </button>
          );
        })}
      </div>
      <div className="legend" style={{ marginTop: 10 }}>
        <span><span className="dot-done" />Réalisé</span>
        <span><span className="dot-plan" />Séance prévue</span>
        <span><span className="dot-rdv" />Rendez-vous</span>
      </div>
    </>
  );
}
