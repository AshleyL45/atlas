// Carnet de culture : ma bibliothèque personnelle de connaissances.
import { Clock, Download, LayoutGrid, List, Plus, Search, Shuffle, Table2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router-dom";
import { CoverArt, NewCardModal, useCultureMeta } from "../components/culture/shared";
import { NotionCardImport } from "../components/culture/NotionCardImport";
import { RandomThemeModal } from "../components/culture/ThemeModals";
import { api, culture, type CardFormat, type CultureCard } from "../lib/api";
import { useOnChange } from "../lib/bus";
import { centuryKey, centuryLabel, domainPath, FORMAT_LABELS, FORMATS, periodText, rootDomain, TONE_COLORS } from "../lib/culture";
import { relativeDate } from "../lib/format";

type View = "galerie" | "liste" | "tableau" | "frise";
type Group = "aucun" | "domaine" | "format" | "statut";
type SortKey = "title" | "domain" | "format" | "status" | "date" | "updated";

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

export function CulturePage() {
  const [params, setParams] = useSearchParams();
  const view = (params.get("vue") as View) || "galerie";
  const group = (params.get("groupe") as Group) || "aucun";
  const [cards, setCards] = useState<CultureCard[] | null>(null);
  const { domains, statuses } = useCultureMeta();
  const [query, setQuery] = useState("");
  const [contentHits, setContentHits] = useState<Set<string> | null>(null);
  const [fDomain, setFDomain] = useState<string | null>(null);
  const [fFormat, setFFormat] = useState<CardFormat | null>(null);
  const [fStatus, setFStatus] = useState<string | null>(null);
  const [sort, setSort] = useState<{ key: SortKey; dir: 1 | -1 }>({ key: "updated", dir: -1 });
  const [modal, setModal] = useState<"new" | "random" | "import" | null>(params.get("nouvelle") ? "new" : null);
  const initialTitle = params.get("nouvelle") && params.get("nouvelle") !== "1" ? params.get("nouvelle")! : "";
  const navigate = useNavigate();

  const load = useCallback(() => { culture.cards().then(setCards).catch(() => setCards([])); }, []);
  useEffect(load, [load]);
  useOnChange(["culture", "pages"], load);

  // Recherche dans le contenu des fiches (plein texte), en plus des titres.
  useEffect(() => {
    const q = query.trim();
    if (!q) { setContentHits(null); return; }
    const t = window.setTimeout(() => api.search(q, 200).then((hits) => setContentHits(new Set(hits.filter((h) => h.space === "culture").map((h) => h.id)))).catch(() => {}), 150);
    return () => window.clearTimeout(t);
  }, [query]);

  const setParam = (k: string, v: string, def: string) => {
    const next = new URLSearchParams(params);
    if (v === def) next.delete(k); else next.set(k, v);
    setParams(next, { replace: true });
  };

  const statusOf = (id: string | null) => statuses.find((s) => s.id === id);
  const usedRoots = useMemo(() => {
    const ids = new Set((cards ?? []).map((c) => rootDomain(domains, c.domainId)?.id).filter(Boolean) as string[]);
    return domains.filter((d) => ids.has(d.id));
  }, [cards, domains]);

  const shown = useMemo(() => {
    const q = norm(query.trim());
    let list = (cards ?? []).filter((c) => {
      if (fDomain && rootDomain(domains, c.domainId)?.id !== fDomain && c.domainId !== fDomain) return false;
      if (fFormat && c.format !== fFormat) return false;
      if (fStatus && c.statusId !== fStatus) return false;
      if (q && !norm(`${c.title} ${c.excerpt}`).includes(q) && !contentHits?.has(c.pageId)) return false;
      return true;
    });
    const val = (c: CultureCard): string => {
      switch (sort.key) {
        case "title": return norm(c.title);
        case "domain": return norm(domainPath(domains, c.domainId) || "~");
        case "format": return String(FORMATS.indexOf(c.format));
        case "status": return String(statusOf(c.statusId)?.sortKey ?? 99).padStart(3, "0");
        case "date": return c.date ?? "";
        default: return c.updatedAt;
      }
    };
    list = [...list].sort((a, b) => (val(a) < val(b) ? -1 : val(a) > val(b) ? 1 : 0) * sort.dir);
    return list;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cards, query, contentHits, fDomain, fFormat, fStatus, sort, domains, statuses]);

  const groups = useMemo(() => {
    if (group === "aucun" || view === "frise") return [{ key: "all", title: "", items: shown }];
    const map = new Map<string, { title: string; order: number; items: CultureCard[] }>();
    for (const c of shown) {
      let key = "", title = "", order = 0;
      if (group === "domaine") { const r = rootDomain(domains, c.domainId); key = r?.id ?? "none"; title = r?.name ?? "Sans domaine"; order = r ? r.sortKey : 9999; }
      if (group === "format") { key = c.format; title = FORMAT_LABELS[c.format]; order = FORMATS.indexOf(c.format); }
      if (group === "statut") { const s = statusOf(c.statusId); key = s?.id ?? "none"; title = s?.name ?? "Sans statut"; order = s ? s.sortKey : 9999; }
      if (!map.has(key)) map.set(key, { title, order, items: [] });
      map.get(key)!.items.push(c);
    }
    return [...map.entries()].sort((a, b) => a[1].order - b[1].order).map(([key, g]) => ({ key, ...g }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shown, group, view, domains, statuses]);

  const sortBy = (key: SortKey) => setSort((s) => ({ key, dir: s.key === key ? (s.dir === 1 ? -1 : 1) : key === "updated" ? -1 : 1 }));
  const arrow = (key: SortKey) => (sort.key === key ? (sort.dir === 1 ? " ↑" : " ↓") : "");
  const statusDot = (id: string | null) => {
    const s = statusOf(id);
    return s ? <span className="status-dot" style={{ ["--dot" as string]: TONE_COLORS[s.tone] }}>{s.name}</span> : null;
  };

  const renderItems = (items: CultureCard[]) => {
    if (view === "galerie") return (
      <div className="gallery">
        {items.map((c) => (
          <Link key={c.pageId} to={`/page/${c.pageId}`} className="culture-card">
            <CoverArt cover={c.coverMedia} title={c.title} domainId={rootDomain(domains, c.domainId)?.id ?? c.domainId}>
              <span className="badge">{FORMAT_LABELS[c.format]}</span>
            </CoverArt>
            <div className="body">
              <span className="title">{c.title || "Sans titre"}</span>
              <span className="meta"><span>{domainPath(domains, c.domainId) || "Sans domaine"}</span>{statusDot(c.statusId)}</span>
            </div>
          </Link>
        ))}
      </div>
    );
    if (view === "liste") return (
      <div>
        {items.map((c) => (
          <Link key={c.pageId} to={`/page/${c.pageId}`} className="list-row">
            <CoverArt cover={c.coverMedia} title={c.title} domainId={rootDomain(domains, c.domainId)?.id ?? c.domainId} className="frise-thumb" />
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="list-title">{c.title || "Sans titre"}</div>
              <div className="list-excerpt">{c.excerpt || "Fiche vide"}</div>
            </div>
            <span className={`fmt ${c.format}`}>{FORMAT_LABELS[c.format]}</span>
            <span className="list-meta" style={{ width: 160, textAlign: "right" }}>{domainPath(domains, c.domainId)}</span>
            <span className="list-meta" style={{ width: 110, textAlign: "right" }}>{statusDot(c.statusId)}</span>
          </Link>
        ))}
      </div>
    );
    return (
      <table className="table">
        <thead><tr>
          <th onClick={() => sortBy("title")}>Thème{arrow("title")}</th>
          <th onClick={() => sortBy("domain")}>Domaine{arrow("domain")}</th>
          <th onClick={() => sortBy("format")}>Format{arrow("format")}</th>
          <th onClick={() => sortBy("status")}>Statut{arrow("status")}</th>
          <th onClick={() => sortBy("date")}>Date{arrow("date")}</th>
          <th onClick={() => sortBy("updated")}>Modifiée{arrow("updated")}</th>
        </tr></thead>
        <tbody>
          {items.map((c) => (
            <tr key={c.pageId} onClick={() => navigate(`/page/${c.pageId}`)}>
              <td style={{ fontWeight: 500 }}>{c.title || "Sans titre"}</td>
              <td className="muted">{domainPath(domains, c.domainId)}</td>
              <td><span className={`fmt ${c.format}`}>{FORMAT_LABELS[c.format]}</span></td>
              <td>{statusDot(c.statusId)}</td>
              <td className="muted">{c.date ? new Date(c.date).toLocaleDateString("fr-FR") : ""}</td>
              <td className="muted">{relativeDate(c.updatedAt)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    );
  };

  const renderFrise = () => {
    const dated = shown.filter((c) => c.periodStart !== null).sort((a, b) => (a.periodStart! - b.periodStart!) || (a.periodEnd ?? a.periodStart!) - (b.periodEnd ?? b.periodStart!));
    const undated = shown.length - dated.length;
    let last: number | null = null;
    return (
      <>
        {dated.length === 0 ? (
          <div className="empty"><h3>La frise est vide</h3><p>Ajoutez une période (par exemple « 1479 av. J.-C. ») dans l’en-tête d’une fiche historique : elle apparaîtra ici, à sa place dans le temps.</p></div>
        ) : (
          <div className="frise">
            {dated.map((c) => {
              const k = centuryKey(c.periodStart!);
              const era = k !== last ? <div className="frise-era">{centuryLabel(c.periodStart!)}</div> : null;
              last = k;
              return (
                <div key={c.pageId}>
                  {era}
                  <Link to={`/page/${c.pageId}`} className="frise-item">
                    <span className="frise-year">{periodText(c.periodStart, c.periodEnd, c.periodLabel)}</span>
                    <CoverArt cover={c.coverMedia} title={c.title} domainId={rootDomain(domains, c.domainId)?.id ?? c.domainId} className="frise-thumb" />
                    <span style={{ flex: 1, minWidth: 0 }}>
                      <span style={{ display: "block", fontWeight: 600 }}>{c.title}</span>
                      <span className="list-meta">{FORMAT_LABELS[c.format]}{c.domainId ? ` · ${domainPath(domains, c.domainId)}` : ""}</span>
                    </span>
                  </Link>
                </div>
              );
            })}
          </div>
        )}
        {undated > 0 && dated.length > 0 && <p className="muted small" style={{ marginTop: 18 }}>{undated} fiche{undated > 1 ? "s" : ""} sans période ne figure{undated > 1 ? "nt" : ""} pas sur la frise.</p>}
      </>
    );
  };

  const total = cards?.length ?? 0;
  return (
    <div className="page fade-in" style={{ maxWidth: 1240 }}>
      <div className="page-header">
        <div>
          <h1>Carnet de culture</h1>
          <p>{total === 0 ? "Votre encyclopédie personnelle commence ici." : `${total} fiche${total > 1 ? "s" : ""} · panoramas, dossiers et focus reliés entre eux`}</p>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn" onClick={() => setModal("random")}><Shuffle size={15} /> Sujet au hasard</button>
          <button className="btn" onClick={() => setModal("import")} title="Importer une fiche exportée de Notion"><Download size={15} /> Importer</button>
          <button className="btn btn-primary" onClick={() => setModal("new")}><Plus size={16} strokeWidth={2} /> Nouvelle fiche</button>
        </div>
      </div>

      <div className="toolbar">
        <label className="input-with-icon" style={{ width: 320 }}>
          <Search size={15} strokeWidth={1.8} />
          <span className="sr-only">Rechercher dans le carnet</span>
          <input className="input" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Titres et contenu des fiches…" />
        </label>
        <div className="toolbar-group">
          {view !== "frise" && (
            <select className="select" style={{ width: 190, height: 34 }} value={group} onChange={(e) => setParam("groupe", e.target.value, "aucun")} aria-label="Regrouper">
              <option value="aucun">Sans regroupement</option>
              <option value="domaine">Par domaine</option>
              <option value="format">Par format</option>
              <option value="statut">Par statut</option>
            </select>
          )}
          <div className="segmented" role="group" aria-label="Affichage">
            {([["galerie", LayoutGrid, "Galerie"], ["liste", List, "Liste"], ["tableau", Table2, "Tableau"], ["frise", Clock, "Frise"]] as const).map(([v, I, l]) => (
              <button key={v} type="button" aria-pressed={view === v} onClick={() => setParam("vue", v, "galerie")} style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <I size={14} /> {l}
              </button>
            ))}
          </div>
        </div>
      </div>

      {total > 0 && (
        <div className="filters">
          <button className="chip" aria-pressed={!fDomain} onClick={() => setFDomain(null)}>Tous les domaines</button>
          {usedRoots.map((d) => <button key={d.id} className="chip" aria-pressed={fDomain === d.id} onClick={() => setFDomain(fDomain === d.id ? null : d.id)}>{d.name}</button>)}
          <span className="sep" />
          {FORMATS.map((f) => <button key={f} className="chip" aria-pressed={fFormat === f} onClick={() => setFFormat(fFormat === f ? null : f)}>{FORMAT_LABELS[f]}</button>)}
          <span className="sep" />
          {statuses.map((s) => <button key={s.id} className="chip" aria-pressed={fStatus === s.id} onClick={() => setFStatus(fStatus === s.id ? null : s.id)}>{s.name}</button>)}
        </div>
      )}

      {cards && total === 0 && (
        <div className="empty">
          <h3>Aucune fiche pour l’instant</h3>
          <p>Créez votre première fiche, tirez un sujet au hasard dans votre banque de thèmes, ou importez une fiche depuis Notion.</p>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn" onClick={() => setModal("random")}><Shuffle size={15} /> Sujet au hasard</button>
            <button className="btn btn-primary" onClick={() => setModal("new")}><Plus size={16} /> Nouvelle fiche</button>
          </div>
        </div>
      )}
      {cards && total > 0 && shown.length === 0 && <p className="muted">Aucune fiche ne correspond à ces filtres.</p>}

      {view === "frise" ? renderFrise() : groups.map((g) => (
        <section key={g.key}>
          {g.title && <div className="group-title">{g.title}<span className="count">{g.items.length}</span></div>}
          {renderItems(g.items)}
        </section>
      ))}

      {modal === "new" && <NewCardModal initialTitle={initialTitle} onClose={() => { setModal(null); if (params.get("nouvelle")) setParam("nouvelle", "", ""); }} />}
      {modal === "random" && <RandomThemeModal onClose={() => setModal(null)} />}
      {modal === "import" && <NotionCardImport onClose={() => setModal(null)} />}
    </div>
  );
}
