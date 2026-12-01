// Création et modification d'un événement de l'agenda.
import { Trash2, X } from "lucide-react";
import { useState } from "react";
import { agenda, errorText, type CalEvent, type EventInput, type EventKind, type Recurrence } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { timeOf } from "../../lib/dates";
import { useToast } from "../Toast";

const KINDS: { id: EventKind; label: string }[] = [
  { id: "rdv", label: "Rendez-vous" },
  { id: "seance", label: "Séance" },
  { id: "autre", label: "Autre" },
];
const REMINDERS: { v: string; label: string }[] = [
  { v: "", label: "Aucun rappel" },
  { v: "0", label: "À l’heure" },
  { v: "10", label: "10 minutes avant" },
  { v: "30", label: "30 minutes avant" },
  { v: "60", label: "1 heure avant" },
  { v: "120", label: "2 heures avant" },
  { v: "1440", label: "La veille" },
];
const RECURRENCES: { v: "" | Recurrence; label: string }[] = [
  { v: "", label: "Ne se répète pas" },
  { v: "weekly", label: "Chaque semaine" },
  { v: "monthly", label: "Chaque mois" },
  { v: "yearly", label: "Chaque année" },
];

export function EventModal({ date, event, onClose }: { date: string; event?: CalEvent; onClose: () => void }) {
  const toast = useToast();
  const [title, setTitle] = useState(event?.title ?? "");
  const [day, setDay] = useState(event?.start.slice(0, 10) ?? date);
  const [allDay, setAllDay] = useState(event?.allDay ?? false);
  const [startTime, setStartTime] = useState(event && !event.allDay ? timeOf(event.start) : "10:00");
  const [endTime, setEndTime] = useState(event?.end && !event.allDay ? timeOf(event.end) : "");
  const [kind, setKind] = useState<EventKind>(event?.kind ?? "rdv");
  const [location, setLocation] = useState(event?.location ?? "");
  const [notes, setNotes] = useState(event?.notes ?? "");
  const [reminder, setReminder] = useState(event ? (event.reminderMinutes === null ? "" : String(event.reminderMinutes)) : "30");
  const [recurrence, setRecurrence] = useState<"" | Recurrence>(event?.recurrence ?? "");
  const [busy, setBusy] = useState(false);

  const save = async () => {
    if (!title.trim()) { toast("Donnez un titre à l’événement."); return; }
    if (!allDay && endTime && endTime < startTime) { toast("L’heure de fin est avant l’heure de début."); return; }
    const input: EventInput = {
      title: title.trim(),
      start: allDay ? day : `${day}T${startTime || "00:00"}`,
      end: allDay ? null : endTime ? `${day}T${endTime}` : null,
      allDay,
      kind,
      location: location.trim() || null,
      notes: notes.trim() || null,
      reminderMinutes: reminder === "" ? null : Number(reminder),
      recurrence: recurrence || null,
    };
    setBusy(true);
    try {
      if (event) await agenda.update(event.id, input);
      else await agenda.create(input);
      notifyChange("events");
      onClose();
    } catch (e) {
      toast(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const remove = async () => {
    if (!event) return;
    const msg = event.recurrence ? `Supprimer « ${event.title} » et toutes ses répétitions ?` : `Supprimer « ${event.title} » ?`;
    if (!window.confirm(msg)) return;
    try { await agenda.remove(event.id); notifyChange("events"); onClose(); } catch (e) { toast(errorText(e)); }
  };

  return (
    <div className="overlay" onMouseDown={onClose} onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="modal" role="dialog" aria-label={event ? "Modifier l’événement" : "Nouvel événement"} onMouseDown={(e) => e.stopPropagation()} style={{ maxHeight: "86vh" }}>
        <header>
          <h2>{event ? "Modifier l’événement" : "Nouvel événement"}</h2>
          <button className="icon-btn" onClick={onClose} aria-label="Fermer"><X size={16} /></button>
        </header>
        <form className="body form" style={{ paddingTop: 16 }} onSubmit={(e) => { e.preventDefault(); void save(); }}>
          <label className="field"><span>Titre</span>
            <input className="input" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Ex. Rendez-vous chez le médecin" />
          </label>
          <div className="segmented" role="group" aria-label="Type" style={{ alignSelf: "flex-start" }}>
            {KINDS.map((k) => <button key={k.id} type="button" aria-pressed={kind === k.id} onClick={() => setKind(k.id)}>{k.label}</button>)}
          </div>
          <div className="field-row">
            <label className="field"><span>Date</span><input type="date" className="input" value={day} onChange={(e) => setDay(e.target.value)} required /></label>
            <label className="check-line" style={{ alignSelf: "end", height: 38 }}>
              <button type="button" role="switch" aria-checked={allDay} className="toggle" onClick={() => setAllDay(!allDay)} aria-label="Toute la journée" />
              Toute la journée
            </label>
          </div>
          {!allDay && (
            <div className="field-row">
              <label className="field"><span>Début</span><input type="time" className="input" value={startTime} onChange={(e) => setStartTime(e.target.value)} required /></label>
              <label className="field"><span>Fin (facultatif)</span><input type="time" className="input" value={endTime} onChange={(e) => setEndTime(e.target.value)} /></label>
            </div>
          )}
          <label className="field"><span>Lieu (facultatif)</span><input className="input" value={location} onChange={(e) => setLocation(e.target.value)} /></label>
          <div className="field-row">
            <label className="field"><span>Rappel</span>
              <select className="select" value={reminder} onChange={(e) => setReminder(e.target.value)}>
                {REMINDERS.map((r) => <option key={r.v} value={r.v}>{r.label}</option>)}
              </select>
            </label>
            <label className="field"><span>Répétition</span>
              <select className="select" value={recurrence} onChange={(e) => setRecurrence(e.target.value as "" | Recurrence)}>
                {RECURRENCES.map((r) => <option key={r.v} value={r.v}>{r.label}</option>)}
              </select>
            </label>
          </div>
          <label className="field"><span>Notes (facultatif)</span><textarea className="input" value={notes} onChange={(e) => setNotes(e.target.value)} /></label>
          {event?.recurrence && <p className="muted small" style={{ margin: 0 }}>Les modifications s’appliquent à toutes les répétitions.</p>}
          <button type="submit" hidden />
        </form>
        <footer>
          {event ? <button className="btn btn-ghost btn-danger" onClick={remove}><Trash2 size={15} /> Supprimer</button> : <span />}
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn" onClick={onClose}>Annuler</button>
            <button className="btn btn-primary" onClick={save} disabled={busy}>{event ? "Enregistrer" : "Ajouter"}</button>
          </div>
        </footer>
      </div>
    </div>
  );
}
