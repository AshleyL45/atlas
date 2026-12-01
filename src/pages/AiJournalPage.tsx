// Journal de l'IA : tout ce qu'une IA a fait dans Atlas, annulable.
import { Bot, ChevronDown, ChevronRight, Undo2 } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useLoad } from "../components/learning/common";
import { useToast } from "../components/Toast";
import { ai, type AiAction } from "../lib/ai";
import { errorText } from "../lib/api";
import { notifyExternalChange } from "../lib/bus";

function who(actor: string) {
  if (actor === "ai:claude") return "Claude";
  if (actor === "ai:copier-coller") return "Compte rendu collé";
  return actor.startsWith("ai:") ? actor.slice(3) : actor;
}

function dayLabel(iso: string) {
  const d = new Date(iso);
  const today = new Date();
  const y = new Date(); y.setDate(today.getDate() - 1);
  if (d.toDateString() === today.toDateString()) return "Aujourd’hui";
  if (d.toDateString() === y.toDateString()) return "Hier";
  return d.toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" });
}

export function AiJournalPage() {
  const [actions, reload] = useLoad<AiAction[]>(() => ai.actions(300), ["pages", "learning", "cards", "themes", "culture", "inbox"]);
  const [open, setOpen] = useState<Set<string>>(new Set());
  const toast = useToast();

  const undo = async (a: AiAction) => {
    try {
      await ai.undo(a.id);
      toast("Action annulée.");
      notifyExternalChange();
      reload();
    } catch (e) { toast(errorText(e)); }
  };

  const groups: [string, AiAction[]][] = [];
  actions?.forEach((a) => {
    const k = dayLabel(a.at);
    const g = groups.find(([d]) => d === k);
    if (g) g[1].push(a); else groups.push([k, [a]]);
  });

  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <h1>Journal de l’IA</h1>
          <p>Tout ce que Claude a enregistré dans Atlas. Chaque action peut être annulée, et une page est sauvegardée avant chaque modification.</p>
        </div>
        <Link className="btn" to="/parametres">Autorisations</Link>
      </div>
      {actions && actions.length === 0 && (
        <div className="empty">
          <h3>Rien pour l’instant</h3>
          <p>Quand Claude enregistrera un compte rendu, des flashcards ou une fiche, vous le verrez ici.</p>
        </div>
      )}
      {groups.map(([day, list]) => (
        <section key={day} style={{ marginBottom: 26 }}>
          <h2 className="journal-day">{day}</h2>
          <div className="card" style={{ padding: 4 }}>
            {list.map((a) => {
              const expanded = open.has(a.id);
              return (
                <div key={a.id} className={`journal-row${a.undoneAt ? " undone" : ""}`}>
                  <span className="journal-icon"><Bot size={16} strokeWidth={1.8} /></span>
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <button type="button" className="journal-summary" onClick={() => setOpen((s) => { const n = new Set(s); if (n.has(a.id)) n.delete(a.id); else n.add(a.id); return n; })}>
                      {expanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                      <span>{a.summary}</span>
                    </button>
                    <div className="muted small" style={{ marginLeft: 20 }}>
                      {who(a.actor)} · {new Date(a.at).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}
                      {a.undoneAt && <> · annulée à {new Date(a.undoneAt).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}</>}
                    </div>
                    {expanded && (
                      <ul className="journal-details">
                        {a.details.map((d, i) => <li key={i}>{d}</li>)}
                      </ul>
                    )}
                  </div>
                  {!a.undoneAt && a.undoable && (
                    <button className="btn btn-sm btn-ghost" onClick={() => undo(a)}><Undo2 size={14} /> Annuler</button>
                  )}
                  {a.undoneAt && <span className="pill">Annulée</span>}
                </div>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}
