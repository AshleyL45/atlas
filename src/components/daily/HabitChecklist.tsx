// Les cases d'une journée. Cocher enregistre immédiatement, à la bonne date :
// l'historique et le calendrier se mettent à jour d'eux-mêmes.
import { Check } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { daily, errorText, type DayView } from "../../lib/api";
import { notifyChange, useOnChange } from "../../lib/bus";
import { useToast } from "../Toast";
import { HabitIcon } from "./HabitIcon";

export function useDay(date: string) {
  const [day, setDay] = useState<DayView | null>(null);
  const load = useCallback(() => { daily.day(date).then(setDay).catch(() => setDay(null)); }, [date]);
  useEffect(load, [load]);
  useOnChange(["habits"], load);
  return { day, setDay, reload: load };
}

export function HabitChecklist({ date, emptyHint }: { date: string; emptyHint?: React.ReactNode }) {
  const { day, setDay } = useDay(date);
  const toast = useToast();

  const toggle = async (habitId: string, done: boolean) => {
    // Affichage immédiat, puis enregistrement.
    setDay((d) => d && { ...d, habits: d.habits.map((h) => (h.habit.id === habitId ? { ...h, done } : h)) });
    try {
      await daily.setDone(habitId, date, done);
      notifyChange("habits");
    } catch (e) {
      toast(errorText(e));
      setDay((d) => d && { ...d, habits: d.habits.map((h) => (h.habit.id === habitId ? { ...h, done: !done } : h)) });
    }
  };

  if (!day) return null;
  if (day.habits.length === 0) return <p className="muted small" style={{ margin: "4px 0" }}>{emptyHint ?? "Rien de prévu ce jour-là."}</p>;
  return (
    <div role="group" aria-label="Actions du jour">
      {day.habits.map(({ habit, done }) => (
        <button key={habit.id} type="button" className="check-row" aria-pressed={done} onClick={() => toggle(habit.id, !done)}>
          <span className="checkbox"><Check size={13} strokeWidth={3} /></span>
          <span className="name">{habit.name}</span>
          <HabitIcon name={habit.icon} />
        </button>
      ))}
    </div>
  );
}
