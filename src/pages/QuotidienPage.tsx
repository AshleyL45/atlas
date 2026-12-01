// Mon quotidien : les cases de chaque jour, le petit mot, mes actions et des
// statistiques douces (facultatives, jamais de série ni de score).
import { Archive, ArrowDown, ArrowUp, ChevronLeft, ChevronRight, Pencil, Plus, RotateCcw, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { DayNoteBox } from "../components/daily/DayNoteBox";
import { HabitChecklist } from "../components/daily/HabitChecklist";
import { HABIT_ICONS, HabitIcon } from "../components/daily/HabitIcon";
import { useToast } from "../components/Toast";
import { daily, errorText, type Habit, type Schedule, type Stats } from "../lib/api";
import { notifyChange, useOnChange } from "../lib/bus";
import { addDays, fr, startOfWeek, today } from "../lib/dates";
import { useSettings } from "../lib/settings";

const DAYS = ["L", "M", "M", "J", "V", "S", "D"];
const DAY_NAMES = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];

export function scheduleLabel(s: Schedule): string {
  if (s.type === "daily") return "Tous les jours";
  if (s.type === "once") return `Une fois, ${fr.dayMonth(s.date)}`;
  const days = [...s.days].sort();
  if (days.length === 5 && days.every((d, i) => d === i + 1)) return "En semaine";
  if (days.length === 2 && days[0] === 6 && days[1] === 7) return "Le week-end";
  return days.map((d) => DAY_NAMES[d - 1].slice(0, 3) + ".").join(" ");
}

function HabitModal({ habit, onClose }: { habit?: Habit; onClose: () => void }) {
  const toast = useToast();
  const [name, setName] = useState(habit?.name ?? "");
  const [icon, setIcon] = useState<string>(habit?.icon ?? "check");
  const [mode, setMode] = useState<Schedule["type"]>(habit?.schedule.type ?? "daily");
  const [days, setDays] = useState<number[]>(habit?.schedule.type === "weekdays" ? habit.schedule.days : [1, 3, 5]);
  const [date, setDate] = useState(habit?.schedule.type === "once" ? habit.schedule.date : today());

  const save = async () => {
    if (!name.trim()) { toast("Donnez un nom à l’action."); return; }
    if (mode === "weekdays" && days.length === 0) { toast("Choisissez au moins un jour."); return; }
    const schedule: Schedule = mode === "daily" ? { type: "daily" } : mode === "weekdays" ? { type: "weekdays", days: [...days].sort() } : { type: "once", date };
    try {
      if (habit) await daily.updateHabit(habit.id, { name: name.trim(), icon, schedule });
      else await daily.createHabit(name.trim(), icon, schedule);
      notifyChange("habits");
      onClose();
    } catch (e) { toast(errorText(e)); }
  };

  return (
    <div className="overlay" onMouseDown={onClose} onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="modal" role="dialog" aria-label={habit ? "Modifier l’action" : "Nouvelle action"} onMouseDown={(e) => e.stopPropagation()}>
        <header><h2>{habit ? "Modifier l’action" : "Nouvelle action"}</h2><button className="icon-btn" onClick={onClose} aria-label="Fermer"><X size={16} /></button></header>
        <form className="body form" style={{ paddingTop: 16 }} onSubmit={(e) => { e.preventDefault(); void save(); }}>
          <label className="field"><span>Nom</span>
            <input className="input" autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder="Ex. Lire, Marcher, Travailler sur un projet…" />
          </label>
          <div className="field"><span>Icône</span>
            <div className="icon-pick" role="group" aria-label="Icône">
              {Object.keys(HABIT_ICONS).map((k) => {
                const I = HABIT_ICONS[k];
                return <button key={k} type="button" aria-pressed={icon === k} aria-label={k} onClick={() => setIcon(k)}><I size={16} strokeWidth={1.8} /></button>;
              })}
            </div>
          </div>
          <div className="field"><span>Quand ?</span>
            <div className="segmented" role="group" style={{ alignSelf: "flex-start" }}>
              <button type="button" aria-pressed={mode === "daily"} onClick={() => setMode("daily")}>Tous les jours</button>
              <button type="button" aria-pressed={mode === "weekdays"} onClick={() => setMode("weekdays")}>Certains jours</button>
              <button type="button" aria-pressed={mode === "once"} onClick={() => setMode("once")}>Une seule fois</button>
            </div>
          </div>
          {mode === "weekdays" && (
            <div style={{ display: "flex", gap: 6 }} role="group" aria-label="Jours">
              {DAYS.map((d, i) => (
                <button key={i} type="button" className="day-toggle" aria-pressed={days.includes(i + 1)} aria-label={DAY_NAMES[i]}
                  onClick={() => setDays(days.includes(i + 1) ? days.filter((x) => x !== i + 1) : [...days, i + 1])}>{d}</button>
              ))}
            </div>
          )}
          {mode === "once" && <label className="field"><span>Date</span><input type="date" className="input" value={date} onChange={(e) => setDate(e.target.value)} /></label>}
          <button type="submit" hidden />
        </form>
        <footer><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={save}>{habit ? "Enregistrer" : "Ajouter"}</button></div></footer>
      </div>
    </div>
  );
}

function HabitManager() {
  const [habits, setHabits] = useState<Habit[]>([]);
  const [editing, setEditing] = useState<Habit | "new" | null>(null);
  const [showArchived, setShowArchived] = useState(false);
  const toast = useToast();
  const load = useCallback(() => { daily.habits(true).then(setHabits).catch(() => {}); }, []);
  useEffect(load, [load]);
  useOnChange(["habits"], load);

  const active = habits.filter((h) => !h.archivedAt);
  const archived = habits.filter((h) => h.archivedAt);
  const run = async (fn: () => Promise<unknown>, msg?: string) => {
    try { await fn(); notifyChange("habits"); if (msg) toast(msg); } catch (e) { toast(errorText(e)); }
  };
  const move = (i: number, dir: -1 | 1) => {
    const other = active[i + dir];
    if (!other) return;
    const a = active[i];
    void run(async () => {
      await daily.updateHabit(a.id, { sortKey: other.sortKey });
      await daily.updateHabit(other.id, { sortKey: a.sortKey });
    });
  };

  return (
    <section className="card">
      <div className="card-head">
        <h2>Mes actions</h2>
        <button className="btn btn-sm" onClick={() => setEditing("new")}><Plus size={14} /> Ajouter</button>
      </div>
      <p className="muted small" style={{ margin: "0 0 6px" }}>Des repères, pas des obligations. Les journées passées gardent leurs cases.</p>
      {active.map((h, i) => (
        <div key={h.id} className="habit-edit-row">
          <HabitIcon name={h.icon} />
          <div className="name">
            <div style={{ fontWeight: 500 }}>{h.name}</div>
            <div className="list-meta">{scheduleLabel(h.schedule)}</div>
          </div>
          <button className="icon-btn" aria-label="Monter" disabled={i === 0} onClick={() => move(i, -1)}><ArrowUp size={14} /></button>
          <button className="icon-btn" aria-label="Descendre" disabled={i === active.length - 1} onClick={() => move(i, 1)}><ArrowDown size={14} /></button>
          <button className="icon-btn" aria-label="Modifier" onClick={() => setEditing(h)}><Pencil size={14} /></button>
          <button className="icon-btn" aria-label="Archiver" title="Archiver (l’historique est conservé)"
            onClick={() => run(() => daily.updateHabit(h.id, { archived: true }), `« ${h.name} » archivée. Son historique est conservé.`)}><Archive size={14} /></button>
        </div>
      ))}
      {archived.length > 0 && (
        <div style={{ marginTop: 12 }}>
          <button className="card-link" onClick={() => setShowArchived(!showArchived)}>{showArchived ? "Masquer" : "Voir"} les actions archivées ({archived.length})</button>
          {showArchived && archived.map((h) => (
            <div key={h.id} className="habit-edit-row" style={{ opacity: 0.75 }}>
              <HabitIcon name={h.icon} />
              <div className="name">{h.name}</div>
              <button className="btn btn-sm btn-ghost" onClick={() => run(() => daily.updateHabit(h.id, { archived: false }))}><RotateCcw size={13} /> Réactiver</button>
            </div>
          ))}
        </div>
      )}
      {editing && <HabitModal habit={editing === "new" ? undefined : editing} onClose={() => setEditing(null)} />}
    </section>
  );
}

const PERIODS = [
  { id: "4w", label: "4 semaines", weeks: 4 },
  { id: "3m", label: "3 mois", weeks: 13 },
  { id: "12m", label: "12 mois", weeks: 52 },
];

function StatsPanel() {
  const { settings, update } = useSettings();
  const [period, setPeriod] = useState("4w");
  const [stats, setStats] = useState<Stats | null>(null);
  const weeks = PERIODS.find((p) => p.id === period)!.weeks;
  const load = useCallback(() => {
    const to = addDays(startOfWeek(today()), 6);
    const from = addDays(startOfWeek(today()), -7 * (weeks - 1));
    daily.stats(from, to).then(setStats).catch(() => {});
  }, [weeks]);
  useEffect(() => { if (settings.showStats) load(); }, [load, settings.showStats]);
  useOnChange(["habits"], () => settings.showStats && load());

  if (!settings.showStats) {
    return <button className="card-link" onClick={() => update("showStats", true)}>Afficher les statistiques</button>;
  }
  const max = Math.max(7, ...(stats?.habits.flatMap((h) => h.weekly) ?? [0]));
  return (
    <section className="card">
      <div className="card-head">
        <h2>Mon rythme</h2>
        <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
          <div className="segmented" role="group" aria-label="Période">
            {PERIODS.map((p) => <button key={p.id} type="button" aria-pressed={period === p.id} onClick={() => setPeriod(p.id)}>{p.label}</button>)}
          </div>
          <button className="card-link" onClick={() => update("showStats", false)}>Masquer</button>
        </div>
      </div>
      {stats && (
        <>
          <p className="muted small" style={{ margin: "0 0 8px" }}>
            {stats.activeDays === 0 ? "Pas encore d’activité cochée sur cette période." : `Au moins une action faite ${stats.activeDays} jour${stats.activeDays > 1 ? "s" : ""} sur cette période. Chaque barre = une semaine.`}
          </p>
          {stats.habits.map((h) => (
            <div key={h.habitId} className="stat-row">
              <div className="stat-name"><HabitIcon name={h.icon} /> {h.name}</div>
              <div className="stat-count">{h.doneDays} jour{h.doneDays > 1 ? "s" : ""}</div>
              <div className="bars" aria-label={`Par semaine : ${h.weekly.join(", ")}`}>
                {h.weekly.map((n, i) => (
                  <span key={i} className={`bar${n === 0 ? " zero" : ""}`} style={{ height: `${Math.max(10, (n / max) * 100)}%` }} title={`Semaine du ${fr.dayMonthShort(stats.weeks[i])} : ${n} jour${n > 1 ? "s" : ""}`} />
                ))}
              </div>
            </div>
          ))}
        </>
      )}
    </section>
  );
}

export function QuotidienPage() {
  const [params, setParams] = useSearchParams();
  const date = params.get("jour") ?? today();
  const setDate = (d: string) => setParams(d === today() ? {} : { jour: d });
  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <div className="eyebrow">Mon quotidien</div>
          <h1>{fr.relativeDay(date)}</h1>
          {date !== today() && <p>{fr.full(date)}</p>}
        </div>
        <div className="date-nav">
          <button className="icon-btn" aria-label="Jour précédent" onClick={() => setDate(addDays(date, -1))}><ChevronLeft size={18} /></button>
          <button className="btn btn-sm" onClick={() => setDate(today())} disabled={date === today()}>Aujourd’hui</button>
          <button className="icon-btn" aria-label="Jour suivant" onClick={() => setDate(addDays(date, 1))}><ChevronRight size={18} /></button>
          <input type="date" className="input" style={{ width: 150, height: 32 }} value={date} onChange={(e) => e.target.value && setDate(e.target.value)} aria-label="Choisir une date" />
        </div>
      </div>
      <div className="grid-2" style={{ marginBottom: 20 }}>
        <div style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <section className="card">
            <div className="card-head"><h2>Mes cases</h2></div>
            <HabitChecklist date={date} />
          </section>
          <section className="card">
            <div className="card-head"><h2>Petit mot</h2></div>
            <DayNoteBox date={date} />
          </section>
        </div>
        <HabitManager />
      </div>
      <StatsPanel />
    </div>
  );
}
