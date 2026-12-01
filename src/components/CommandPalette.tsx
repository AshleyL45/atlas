// Recherche rapide (Ctrl+K) : retrouver une page ou aller dans un espace.
import { BookOpen, FileText, Lightbulb, Plus, Search } from "lucide-react";
import { Fragment, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { api, themes, type SearchHit, type Theme } from "../lib/api";
import { SETTINGS_SPACE, SPACES, spaceLabel } from "../lib/spaces";

interface Item {
  key: string;
  group: string;
  icon: ReactNode;
  title: ReactNode;
  sub?: ReactNode;
  run: () => void;
}

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** Transforme « [[mot]] » renvoyé par la recherche en surlignage. */
function highlight(snippet: string): ReactNode {
  return snippet.split(/(\[\[.*?\]\])/g).map((part, i) =>
    part.startsWith("[[") ? <mark key={i}>{part.slice(2, -2)}</mark> : <Fragment key={i}>{part}</Fragment>,
  );
}

export function CommandPalette({ onClose }: { onClose: () => void }) {
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [ideas, setIdeas] = useState<Theme[]>([]);
  const [index, setIndex] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const q = query.trim();
    if (!q) { setHits([]); setIdeas([]); return; }
    const t = window.setTimeout(() => {
      api.search(q, 12).then((h) => setHits(h.filter((x) => x.space !== "journal"))).catch(() => setHits([]));
      themes.search(q, 5).then(setIdeas).catch(() => setIdeas([]));
    }, 120);
    return () => window.clearTimeout(t);
  }, [query]);

  const go = (path: string) => { navigate(path); onClose(); };

  const items = useMemo<Item[]>(() => {
    const q = norm(query.trim());
    const out: Item[] = hits.map((h) => ({
      key: `p-${h.id}`,
      group: "Pages",
      icon: <FileText size={16} strokeWidth={1.8} />,
      title: h.title || "Sans titre",
      sub: <>{spaceLabel(h.space)} · {highlight(h.snippet)}</>,
      run: () => go(`/page/${h.id}`),
    }));
    for (const t of ideas) {
      out.push({
        key: `t-${t.id}`,
        group: "Banque de thèmes",
        icon: <Lightbulb size={16} strokeWidth={1.8} />,
        title: t.title,
        sub: t.pageId ? "Déjà transformé en fiche" : "Idée à explorer",
        run: () => go(t.pageId ? `/page/${t.pageId}` : "/themes"),
      });
    }
    out.push({
      key: "new-card",
      group: "Actions",
      icon: <BookOpen size={16} strokeWidth={1.8} />,
      title: query.trim() ? `Nouvelle fiche « ${query.trim()} »` : "Nouvelle fiche du carnet",
      run: () => go(`/culture?nouvelle=${encodeURIComponent(query.trim() || "1")}`),
    });
    out.push({
      key: "new-note",
      group: "Actions",
      icon: <Plus size={16} strokeWidth={1.8} />,
      title: query.trim() ? `Nouvelle note « ${query.trim()} »` : "Nouvelle note",
      run: async () => {
        const p = await api.createPage({ space: "notes", title: query.trim() || undefined });
        go(`/page/${p.id}`);
      },
    });
    for (const s of [...SPACES, SETTINGS_SPACE]) {
      if (q && !norm(s.label).includes(q)) continue;
      const Icon = s.icon;
      out.push({ key: s.path, group: "Aller à", icon: <Icon size={16} strokeWidth={1.8} />, title: s.label, run: () => go(s.path) });
    }
    return out;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hits, ideas, query]);

  useEffect(() => setIndex(0), [items.length, query]);
  useEffect(() => {
    listRef.current?.querySelector<HTMLElement>(`[data-i="${index}"]`)?.scrollIntoView({ block: "nearest" });
  }, [index]);

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowDown") { e.preventDefault(); setIndex((i) => Math.min(i + 1, items.length - 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setIndex((i) => Math.max(i - 1, 0)); }
    else if (e.key === "Enter") { e.preventDefault(); items[index]?.run(); }
  };

  let lastGroup = "";
  return (
    <div className="overlay" onMouseDown={onClose}>
      <div className="palette" role="dialog" aria-label="Recherche rapide" onMouseDown={(e) => e.stopPropagation()} onKeyDown={onKey}>
        <div className="palette-input">
          <Search size={17} strokeWidth={1.8} color="var(--muted)" />
          <input autoFocus value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Rechercher une page, un mot, un espace…" aria-label="Rechercher" />
          <span className="kbd">Échap</span>
        </div>
        <div className="palette-list" ref={listRef} role="listbox">
          {items.map((it, i) => {
            const header = it.group !== lastGroup ? <div className="palette-group">{it.group}</div> : null;
            lastGroup = it.group;
            return (
              <Fragment key={it.key}>
                {header}
                <button type="button" data-i={i} role="option" aria-selected={i === index} className="palette-item"
                  onMouseEnter={() => setIndex(i)} onClick={it.run}>
                  {it.icon}
                  <span style={{ minWidth: 0, display: "flex", flexDirection: "column" }}>
                    <span>{it.title}</span>
                    {it.sub && <span className="sub">{it.sub}</span>}
                  </span>
                </button>
              </Fragment>
            );
          })}
          {query.trim() && hits.length === 0 && <div className="palette-empty">Aucune page ne contient « {query.trim()} ».</div>}
        </div>
      </div>
    </div>
  );
}
