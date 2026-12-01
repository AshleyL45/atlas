// Pense-bête : capture immédiate, puis tri à son rythme.
import { Check, CornerDownLeft, FolderInput, MoreHorizontal, Tag, Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { errorText, inbox, type InboxItem, type InboxKind } from "../../lib/api";
import { notifyChange, useOnChange } from "../../lib/bus";
import { relativeDate } from "../../lib/format";
import { useToast } from "../Toast";

export const KIND_LABELS: Record<InboxKind, string> = {
  achat: "À acheter",
  video: "Vidéo",
  idee: "Idée",
  question: "Question",
  tache: "À faire",
  sujet: "Sujet à creuser",
  info: "À retenir",
};
const KINDS = Object.keys(KIND_LABELS) as InboxKind[];

export function useInbox(includeDone: boolean) {
  const [items, setItems] = useState<InboxItem[] | null>(null);
  const load = useCallback(() => { inbox.list(includeDone).then(setItems).catch(() => setItems([])); }, [includeDone]);
  useEffect(load, [load]);
  useOnChange(["inbox"], load);
  return { items, reload: load };
}

export function CaptureInput({ autoFocus, onAdded }: { autoFocus?: boolean; onAdded?: () => void }) {
  const [text, setText] = useState("");
  const toast = useToast();
  const submit = async () => {
    const t = text.trim();
    if (!t) return;
    setText("");
    try { await inbox.add(t); notifyChange("inbox"); onAdded?.(); } catch (e) { toast(errorText(e)); setText(t); }
  };
  return (
    <form className="capture" onSubmit={(e) => { e.preventDefault(); void submit(); }}>
      <label className="sr-only" htmlFor="capture-input">Noter quelque chose</label>
      <input id="capture-input" autoFocus={autoFocus} value={text} onChange={(e) => setText(e.target.value)} placeholder="Noter quelque chose…" autoComplete="off" />
      <button type="submit" className="icon-btn" aria-label="Ajouter" title="Entrée pour ajouter"><CornerDownLeft size={15} /></button>
    </form>
  );
}

function RowMenu({ item, onClose }: { item: InboxItem; onClose: () => void }) {
  const toast = useToast();
  const navigate = useNavigate();
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const close = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) onClose(); };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    setTimeout(() => document.addEventListener("mousedown", close));
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", close); document.removeEventListener("keydown", esc); };
  }, [onClose]);
  const act = async (fn: () => Promise<unknown>, msg?: string) => {
    onClose();
    try { await fn(); notifyChange("inbox"); if (msg) toast(msg); } catch (e) { toast(errorText(e)); }
  };
  return (
    <div className="menu" ref={ref} style={{ right: 0, top: 34 }} role="menu">
      <button role="menuitem" onClick={() => act(async () => {
        const id = await inbox.move(item.id, "notes");
        notifyChange("pages");
        navigate(`/page/${id}`);
      })}>
        <FolderInput size={15} /> Ranger dans les notes
      </button>
      <button role="menuitem" disabled title="Arrive en phase 3"><FolderInput size={15} /> Vers la banque de thèmes <span className="menu-hint">bientôt</span></button>
      <button role="menuitem" disabled title="Arrive en phase 4"><FolderInput size={15} /> Vers un cours <span className="menu-hint">bientôt</span></button>
      <div style={{ height: 1, background: "var(--border)", margin: "4px 2px" }} />
      <div style={{ padding: "6px 10px 4px", fontSize: 11, fontWeight: 600, color: "var(--muted)", textTransform: "uppercase", letterSpacing: ".05em" }}>Catégorie</div>
      <div className="chips" style={{ padding: "2px 8px 8px" }}>
        {KINDS.map((k) => (
          <button key={k} type="button" className="chip" aria-pressed={item.kind === k} style={{ width: "auto", padding: "0 10px" }}
            onClick={() => act(() => inbox.update(item.id, { kind: item.kind === k ? null : k }))}>{KIND_LABELS[k]}</button>
        ))}
      </div>
      <div style={{ height: 1, background: "var(--border)", margin: "4px 2px" }} />
      <button role="menuitem" style={{ color: "var(--danger)" }} onClick={() => act(() => inbox.remove(item.id), "Note supprimée.")}>
        <Trash2 size={15} /> Supprimer
      </button>
    </div>
  );
}

export function InboxRow({ item, showDate }: { item: InboxItem; showDate?: boolean }) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(item.text);
  const [menu, setMenu] = useState(false);
  const toast = useToast();
  const done = !!item.doneAt;

  const saveText = async () => {
    setEditing(false);
    const t = text.trim();
    if (!t || t === item.text) { setText(item.text); return; }
    try { await inbox.update(item.id, { text: t }); notifyChange("inbox"); } catch (e) { toast(errorText(e)); }
  };

  return (
    <div className={`inbox-row${done ? " done" : ""}`} style={{ position: "relative" }}>
      <button type="button" className="mini-check" aria-pressed={done} aria-label={done ? "Marquer comme à traiter" : "Marquer comme fait"}
        onClick={async () => { try { await inbox.update(item.id, { done: !done }); notifyChange("inbox"); } catch (e) { toast(errorText(e)); } }}>
        {done && <Check size={11} strokeWidth={3} />}
      </button>
      <div className="txt">
        {editing ? (
          <input className="inline-edit" autoFocus value={text} onChange={(e) => setText(e.target.value)} onBlur={saveText}
            onKeyDown={(e) => { if (e.key === "Enter") void saveText(); if (e.key === "Escape") { setText(item.text); setEditing(false); } }} aria-label="Modifier la note" />
        ) : (
          <span onDoubleClick={() => setEditing(true)} title="Double-cliquer pour modifier">{item.text}</span>
        )}
        {showDate && <div className="list-meta">{relativeDate(item.createdAt)}</div>}
      </div>
      {item.kind && <span className="pill" style={{ whiteSpace: "nowrap" }}><Tag size={11} />{KIND_LABELS[item.kind]}</span>}
      <div className="row-actions">
        <button type="button" className="icon-btn" aria-label="Plus d’actions" aria-haspopup="menu" aria-expanded={menu} onClick={() => setMenu((m) => !m)}>
          <MoreHorizontal size={16} />
        </button>
      </div>
      {menu && <RowMenu item={item} onClose={() => setMenu(false)} />}
    </div>
  );
}
