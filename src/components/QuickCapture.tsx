// Capture rapide (Ctrl+Alt+N, même quand Atlas est réduit) : une ligne, Entrée, c'est rangé.
import { StickyNote } from "lucide-react";
import { useState } from "react";
import { errorText, inbox } from "../lib/api";
import { notifyChange } from "../lib/bus";
import { useToast } from "./Toast";

export function QuickCapture({ onClose }: { onClose: () => void }) {
  const [text, setText] = useState("");
  const toast = useToast();
  const submit = async () => {
    const t = text.trim();
    if (!t) { onClose(); return; }
    try { await inbox.add(t); notifyChange("inbox"); toast("Noté dans le pense-bête."); onClose(); } catch (e) { toast(errorText(e)); }
  };
  return (
    <div className="overlay" onMouseDown={onClose}>
      <div className="palette" role="dialog" aria-label="Capture rapide" onMouseDown={(e) => e.stopPropagation()}>
        <form className="palette-input" onSubmit={(e) => { e.preventDefault(); void submit(); }}>
          <StickyNote size={17} strokeWidth={1.8} color="var(--muted)" />
          <input autoFocus value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === "Escape" && onClose()}
            placeholder="Noter dans le pense-bête…" aria-label="Noter dans le pense-bête" />
          <span className="kbd">Entrée</span>
        </form>
      </div>
    </div>
  );
}
