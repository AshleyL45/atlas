import { ChevronDown, ChevronRight } from "lucide-react";
import { useMemo, useState } from "react";
import { CaptureInput, InboxRow, KIND_LABELS, useInbox } from "../components/daily/InboxList";
import type { InboxKind } from "../lib/api";

export function PenseBetePage() {
  const { items } = useInbox(true);
  const [filter, setFilter] = useState<InboxKind | null>(null);
  const [showDone, setShowDone] = useState(false);

  const { open, done, kinds } = useMemo(() => {
    const all = items ?? [];
    const f = (x: typeof all) => (filter ? x.filter((i) => i.kind === filter) : x);
    return {
      open: f(all.filter((i) => !i.doneAt)),
      done: f(all.filter((i) => i.doneAt)),
      kinds: Array.from(new Set(all.map((i) => i.kind).filter(Boolean))) as InboxKind[],
    };
  }, [items, filter]);

  return (
    <div className="page page-narrow fade-in">
      <div className="page-header">
        <div>
          <h1>Pense-bête</h1>
          <p>Notez d’abord, triez plus tard. Double-cliquez sur une note pour la modifier.</p>
        </div>
      </div>

      <CaptureInput autoFocus />
      <p className="muted small" style={{ margin: "8px 2px 20px" }}>
        Depuis n’importe où, même Atlas réduit : <span className="kbd">Ctrl Alt N</span>
      </p>

      {kinds.length > 0 && (
        <div className="chips" style={{ marginBottom: 12 }}>
          <button type="button" className="chip" aria-pressed={filter === null} onClick={() => setFilter(null)}>Tout</button>
          {kinds.map((k) => (
            <button key={k} type="button" className="chip" aria-pressed={filter === k} onClick={() => setFilter(filter === k ? null : k)}>{KIND_LABELS[k]}</button>
          ))}
        </div>
      )}

      {items && open.length === 0 && (
        <div className="empty" style={{ padding: 36 }}>
          <h3>Rien en attente</h3>
          <p>Une chose à acheter, une vidéo à regarder, une question pour votre prochain cours : notez-la ici en une seconde.</p>
        </div>
      )}
      <div>{open.map((it) => <InboxRow key={it.id} item={it} showDate />)}</div>

      {done.length > 0 && (
        <div style={{ marginTop: 28 }}>
          <button type="button" className="card-link" onClick={() => setShowDone(!showDone)} style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 13 }}>
            {showDone ? <ChevronDown size={14} /> : <ChevronRight size={14} />} Faits ({done.length})
          </button>
          {showDone && <div style={{ marginTop: 8 }}>{done.map((it) => <InboxRow key={it.id} item={it} showDate />)}</div>}
        </div>
      )}
    </div>
  );
}
