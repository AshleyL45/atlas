import { Bell, Repeat } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { agenda, type CalEvent, type Occurrence } from "../../lib/api";
import { useOnChange } from "../../lib/bus";
import { fr, timeOf } from "../../lib/dates";
import { EventModal } from "./EventModal";

export function OccurrenceRow({ o, onOpen, showDay = true }: { o: Occurrence; onOpen: (e: CalEvent) => void; showDay?: boolean }) {
  const day = o.start.slice(0, 10);
  return (
    <button type="button" className="event-row" onClick={() => onOpen(o.event)}>
      <span className={`kind-bar ${o.event.kind}`} />
      <span className="event-when" style={showDay ? undefined : { width: 74 }}>
        {showDay && <strong>{fr.shortDay(day)}</strong>}
        {o.event.allDay ? "Journée" : `${timeOf(o.start)}${o.end ? `–${timeOf(o.end)}` : ""}`}
      </span>
      <span style={{ flex: 1, minWidth: 0 }}>
        <span style={{ display: "block", fontWeight: 500 }}>{o.event.title}</span>
        <span className="list-meta">
          {[o.event.kind === "seance" ? "Séance" : o.event.kind === "rdv" ? "Rendez-vous" : "Événement", o.event.location].filter(Boolean).join(" · ")}
          {o.event.reminderMinutes !== null && <Bell size={11} aria-label="Rappel" style={{ marginLeft: 6, verticalAlign: -1 }} />}
          {o.event.recurrence && <Repeat size={11} aria-label="Se répète" style={{ marginLeft: 6, verticalAlign: -1 }} />}
        </span>
      </span>
    </button>
  );
}

export function UpcomingList({ limit = 4 }: { limit?: number }) {
  const [items, setItems] = useState<Occurrence[] | null>(null);
  const [open, setOpen] = useState<CalEvent | null>(null);
  const load = useCallback(() => { agenda.upcoming(limit).then(setItems).catch(() => setItems([])); }, [limit]);
  useEffect(load, [load]);
  useOnChange(["events"], load);
  if (!items) return null;
  return (
    <>
      {items.length === 0 ? <p className="muted small" style={{ margin: 0 }}>Aucun rendez-vous à venir.</p> : (
        <div>{items.map((o) => <OccurrenceRow key={`${o.event.id}-${o.start}`} o={o} onOpen={setOpen} />)}</div>
      )}
      {open && <EventModal date={open.start.slice(0, 10)} event={open} onClose={() => setOpen(null)} />}
    </>
  );
}
