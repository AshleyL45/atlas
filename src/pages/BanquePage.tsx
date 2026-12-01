// Banque de thèmes : la réserve permanente de curiosité.
import { ArrowRight, Compass, Download, MoreHorizontal, Pencil, Plus, Search, Shuffle, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { PromptModal } from "../components/culture/shared";
import { ExploreModal, ImportBankModal, RandomThemeModal, ThemeEditModal } from "../components/culture/ThemeModals";
import { useToast } from "../components/Toast";
import { errorText, themes, type CardFormat, type Theme, type ThemeCategory } from "../lib/api";
import { notifyChange, useOnChange } from "../lib/bus";
import { FORMAT_LABELS, FORMATS, frTypo } from "../lib/culture";

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

function ThemeRow({ t, cat, cats }: { t: Theme; cat?: ThemeCategory; cats: ThemeCategory[] }) {
  const [menu, setMenu] = useState(false);
  const [editing, setEditing] = useState(false);
  const [exploring, setExploring] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const toast = useToast();
  useEffect(() => {
    if (!menu) return;
    const close = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setMenu(false); };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [menu]);
  const explored = !!t.pageId;
  return (
    <div className={`theme-row${explored ? " explored" : ""}`}>
      <span className={`fmt ${t.format ?? ""}`}>{t.format ? FORMAT_LABELS[t.format] : "À décider"}</span>
      <div className="t">
        <span onDoubleClick={() => setEditing(true)}>{frTypo(t.title)}</span>
        {(t.description || t.notes) && <div className="list-meta" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{t.description || t.notes}</div>}
      </div>
      {explored ? (
        <Link to={`/page/${t.pageId}`} className="btn btn-sm btn-ghost" style={{ color: "var(--accent-text)" }}>Fiche créée <ArrowRight size={13} /></Link>
      ) : (
        <div className="actions">
          <button className="btn btn-sm" onClick={() => setExploring(true)}><Compass size={14} /> Explorer</button>
        </div>
      )}
      <div style={{ position: "relative" }} ref={ref}>
        <button className="icon-btn" aria-label="Plus d’actions" aria-expanded={menu} onClick={() => setMenu(!menu)}><MoreHorizontal size={16} /></button>
        {menu && (
          <div className="menu" style={{ right: 0, top: 34 }} role="menu">
            <button role="menuitem" onClick={() => { setMenu(false); setEditing(true); }}><Pencil size={15} /> Modifier, ajouter des notes</button>
            {!explored && <button role="menuitem" onClick={() => { setMenu(false); setExploring(true); }}><Compass size={15} /> Explorer ce sujet</button>}
            <button role="menuitem" style={{ color: "var(--danger)" }} onClick={async () => {
              setMenu(false);
              try { await themes.remove(t.id); notifyChange("themes"); toast("Idée supprimée."); } catch (e) { toast(errorText(e)); }
            }}><Trash2 size={15} /> Supprimer</button>
          </div>
        )}
      </div>
      {editing && <ThemeEditModal theme={t} cats={cats} onClose={() => setEditing(false)} />}
      {exploring && <ExploreModal theme={t} category={cat} onClose={() => setExploring(false)} />}
    </div>
  );
}

export function BanquePage() {
  const [cats, setCats] = useState<ThemeCategory[]>([]);
  const [list, setList] = useState<Theme[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [hideExplored, setHideExplored] = useState(false);
  const [newTitle, setNewTitle] = useState("");
  const [newCat, setNewCat] = useState<string>("");
  const [newFormat, setNewFormat] = useState<string>("");
  const [modal, setModal] = useState<"random" | "import" | "category" | null>(null);
  const toast = useToast();

  const load = useCallback(() => {
    themes.categories().then(setCats).catch(() => {});
    themes.list().then(setList).catch(() => setList([]));
  }, []);
  useEffect(load, [load]);
  useOnChange(["themes"], load);
  useEffect(() => { if (selected) setNewCat(selected); }, [selected]);

  const add = async () => {
    const t = newTitle.trim();
    if (!t) return;
    try {
      await themes.add(t, newCat || null, (newFormat || null) as CardFormat | null);
      setNewTitle("");
      notifyChange("themes");
    } catch (e) { toast(errorText(e)); }
  };

  const shown = useMemo(() => {
    const q = norm(query.trim());
    return (list ?? []).filter((t) =>
      (!selected || t.categoryId === selected || (selected === "none" && !t.categoryId)) &&
      (!hideExplored || !t.pageId) &&
      (!q || norm(`${t.title} ${t.description ?? ""} ${t.notes ?? ""}`).includes(q)));
  }, [list, selected, query, hideExplored]);

  const grouped = useMemo(() => {
    const order = [...cats.map((c) => c.id), null];
    return order
      .map((id) => ({ cat: cats.find((c) => c.id === id), id, items: shown.filter((t) => (t.categoryId ?? null) === id) }))
      .filter((g) => g.items.length > 0);
  }, [shown, cats]);

  const total = list?.length ?? 0;
  const explored = list?.filter((t) => t.pageId).length ?? 0;
  const uncategorized = list?.filter((t) => !t.categoryId).length ?? 0;

  return (
    <div className="page fade-in" style={{ maxWidth: 1240 }}>
      <div className="page-header">
        <div>
          <h1>Banque de thèmes</h1>
          <p>{total === 0 ? "Votre réserve de curiosité : les sujets à explorer un jour." : `${total - explored} sujet${total - explored > 1 ? "s" : ""} à explorer · ${explored} déjà transformé${explored > 1 ? "s" : ""} en fiche`}</p>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn" onClick={() => setModal("import")}><Download size={15} /> Importer de Notion</button>
          <button className="btn btn-primary" onClick={() => setModal("random")} disabled={total === explored}><Shuffle size={15} /> Sujet au hasard</button>
        </div>
      </div>

      <form className="quick-add" onSubmit={(e) => { e.preventDefault(); void add(); }}>
        <Plus size={16} color="var(--muted)" style={{ marginLeft: 8 }} />
        <label className="sr-only" htmlFor="theme-new">Nouvelle idée</label>
        <input id="theme-new" value={newTitle} onChange={(e) => setNewTitle(e.target.value)} placeholder="Une nouvelle idée de sujet… (Entrée pour ajouter)" autoComplete="off" />
        <select value={newCat} onChange={(e) => setNewCat(e.target.value)} aria-label="Catégorie">
          <option value="">Sans catégorie</option>
          {cats.map((c) => <option key={c.id} value={c.id}>{c.emoji ? `${c.emoji} ` : ""}{c.name}</option>)}
        </select>
        <select value={newFormat} onChange={(e) => setNewFormat(e.target.value)} aria-label="Format">
          <option value="">Format à décider</option>
          {FORMATS.map((f) => <option key={f} value={f}>{FORMAT_LABELS[f]}</option>)}
        </select>
        <button type="submit" className="btn btn-primary btn-sm">Ajouter</button>
      </form>

      {list && total === 0 ? (
        <div className="empty">
          <h3>La banque est vide</h3>
          <p>Importez votre banque de thèmes depuis votre export Notion (environ 400 sujets), ou ajoutez une première idée ci-dessus.</p>
          <button className="btn btn-primary" onClick={() => setModal("import")}><Download size={15} /> Importer depuis Notion</button>
        </div>
      ) : (
        <div className="bank-layout">
          <nav className="cat-list" aria-label="Catégories">
            <button className="cat-item" aria-pressed={selected === null} onClick={() => setSelected(null)}><span className="emo">✦</span> Toutes <span className="n">{total}</span></button>
            {cats.map((c) => (
              <div key={c.id} className="cat-row">
                <button className="cat-item" aria-pressed={selected === c.id} onClick={() => setSelected(selected === c.id ? null : c.id)}>
                  <span className="emo">{c.emoji ?? "•"}</span><span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{c.name}</span><span className="n">{c.count}</span>
                </button>
                <button className="icon-btn cat-del" title="Supprimer la catégorie et ses idées" aria-label={`Supprimer la catégorie ${c.name} et ses idées`}
                  onClick={async () => {
                    if (!window.confirm(`Supprimer la catégorie « ${c.name} » et ses ${c.count} idée${c.count > 1 ? "s" : ""} ? Les idées déjà transformées en fiche sont conservées.`)) return;
                    try { await themes.deleteCategoryWithThemes(c.id); if (selected === c.id) setSelected(null); notifyChange("themes"); toast("Catégorie supprimée."); } catch (e) { toast(errorText(e)); }
                  }}><Trash2 size={13} /></button>
              </div>
            ))}
            {uncategorized > 0 && <button className="cat-item" aria-pressed={selected === "none"} onClick={() => setSelected(selected === "none" ? null : "none")}><span className="emo">·</span> Sans catégorie <span className="n">{uncategorized}</span></button>}
            <button className="cat-item" style={{ color: "var(--muted)" }} onClick={() => setModal("category")}><span className="emo">+</span> Nouvelle catégorie</button>
          </nav>

          <div>
            <div className="toolbar">
              <label className="input-with-icon" style={{ width: 340 }}>
                <Search size={15} strokeWidth={1.8} />
                <span className="sr-only">Rechercher une idée</span>
                <input className="input" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Rechercher une idée…" />
              </label>
              <label className="check-line">
                <button type="button" role="switch" aria-checked={hideExplored} className="toggle" onClick={() => setHideExplored(!hideExplored)} aria-label="Masquer les sujets explorés" />
                Masquer les sujets déjà explorés
              </label>
            </div>
            {shown.length === 0 && list && <p className="muted">Aucune idée ne correspond.</p>}
            {grouped.map((g) => (
              <section key={g.id ?? "none"} style={{ marginBottom: 24 }}>
                {!selected && <div className="group-title">{g.cat?.emoji} {g.cat?.name ?? "Sans catégorie"}<span className="count">{g.items.length}</span></div>}
                {g.items.map((t) => <ThemeRow key={t.id} t={t} cat={g.cat} cats={cats} />)}
              </section>
            ))}
          </div>
        </div>
      )}

      {modal === "random" && <RandomThemeModal onClose={() => setModal(null)} />}
      {modal === "import" && <ImportBankModal onClose={() => setModal(null)} />}
      {modal === "category" && (
        <PromptModal title="Nouvelle catégorie" label="Nom (vous pouvez commencer par un emoji, ex. « 🌍 Géographie »)" confirm="Créer" onClose={() => setModal(null)}
          onSubmit={async (v) => {
            const m = v.match(/^(\S+)\s+(.+)$/);
            const emoji = m && !/[\p{L}\p{N}]/u.test(m[1]) ? m[1] : null;
            try { await themes.createCategory(emoji ? m![2] : v, emoji); notifyChange("themes"); } catch (e) { toast(errorText(e)); }
          }} />
      )}
    </div>
  );
}
