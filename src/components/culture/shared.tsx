import { FileText, Search, X } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { culture, errorText, type CardFormat, type Domain, type PageSummary, type Status } from "../../lib/api";
import { notifyChange, useOnChange } from "../../lib/bus";
import { cardTemplate, domainTint, domainTree, FORMAT_HINTS, FORMAT_LABELS, FORMATS, templateText } from "../../lib/culture";
import { mediaUrl } from "../../lib/media";
import { spaceLabel } from "../../lib/spaces";
import { useToast } from "../Toast";

export function useCultureMeta() {
  const [domains, setDomains] = useState<Domain[]>([]);
  const [statuses, setStatuses] = useState<Status[]>([]);
  const load = useCallback(() => {
    culture.domains().then(setDomains).catch(() => {});
    culture.statuses().then(setStatuses).catch(() => {});
  }, []);
  useEffect(load, [load]);
  useOnChange(["culture"], load);
  return { domains, statuses, reload: load };
}

export function Modal({ title, onClose, children, footer, width }: { title: string; onClose: () => void; children: ReactNode; footer?: ReactNode; width?: number }) {
  return (
    <div className="overlay" onMouseDown={onClose} onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="modal" role="dialog" aria-label={title} onMouseDown={(e) => e.stopPropagation()} style={{ width: width ? `min(${width}px, calc(100vw - 48px))` : undefined, maxHeight: "86vh" }}>
        <header><h2>{title}</h2><button className="icon-btn" onClick={onClose} aria-label="Fermer"><X size={16} /></button></header>
        <div className="body" style={{ paddingTop: 16 }}>{children}</div>
        {footer && <footer>{footer}</footer>}
      </div>
    </div>
  );
}

/** Petite fenêtre « nom ? » (remplace window.prompt). */
export function PromptModal({ title, label, initial = "", confirm = "Valider", onSubmit, onClose }: {
  title: string; label: string; initial?: string; confirm?: string; onSubmit: (v: string) => void | Promise<void>; onClose: () => void;
}) {
  const [v, setV] = useState(initial);
  const ok = async () => { if (v.trim()) { await onSubmit(v.trim()); onClose(); } };
  return (
    <Modal title={title} onClose={onClose} width={440}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={ok}>{confirm}</button></div></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void ok(); }}>
        <label className="field"><span>{label}</span><input className="input" autoFocus value={v} onChange={(e) => setV(e.target.value)} /></label>
      </form>
    </Modal>
  );
}

/** Liste déroulante des domaines (avec sous-domaines) et création à la volée. */
export function DomainSelect({ domains, value, onChange, className = "select", allowNone = true }: {
  domains: Domain[]; value: string | null; onChange: (id: string | null) => void; className?: string; allowNone?: boolean;
}) {
  const [creating, setCreating] = useState<null | { parent: string | null }>(null);
  const toast = useToast();
  return (
    <>
      <select className={className} value={value ?? ""} aria-label="Domaine"
        onChange={(e) => {
          const v = e.target.value;
          if (v === "__new") setCreating({ parent: null });
          else if (v.startsWith("__sub:")) setCreating({ parent: v.slice(6) });
          else onChange(v || null);
        }}>
        {allowNone && <option value="">Aucun domaine</option>}
        {domainTree(domains).map(({ domain, depth }) => (
          <option key={domain.id} value={domain.id}>{depth ? `   ↳ ${domain.name}` : domain.name}</option>
        ))}
        <option disabled>──────────</option>
        <option value="__new">+ Nouveau domaine…</option>
        {value && !domains.find((d) => d.id === value)?.parentId && <option value={`__sub:${value}`}>+ Sous-domaine de « {domains.find((d) => d.id === value)?.name} »…</option>}
      </select>
      {creating && (
        <PromptModal title={creating.parent ? "Nouveau sous-domaine" : "Nouveau domaine"} label="Nom" confirm="Créer" onClose={() => setCreating(null)}
          onSubmit={async (name) => {
            try { const d = await culture.createDomain(name, creating.parent); notifyChange("culture"); onChange(d.id); } catch (e) { toast(errorText(e)); }
          }} />
      )}
    </>
  );
}

export function CoverArt({ cover, title, domainId, className = "cover", children }: {
  cover: string | null; title: string; domainId: string | null; className?: string; children?: ReactNode;
}) {
  const t = domainTint(domainId);
  return (
    <div className={className} style={cover ? undefined : { background: `var(--tint-${t}-bg)`, color: `var(--tint-${t}-ink)` }}>
      {cover ? <img src={mediaUrl(cover.replace(/^atlas-media:/, ""))} alt="" loading="lazy" /> : <span className="cover-initial" aria-hidden="true">{(title.trim()[0] ?? "·").toUpperCase()}</span>}
      {children}
    </div>
  );
}

export function FormatPicker({ value, onChange }: { value: CardFormat; onChange: (f: CardFormat) => void }) {
  return (
    <div className="format-pick" role="group" aria-label="Format">
      {FORMATS.map((f) => (
        <button key={f} type="button" aria-pressed={value === f} onClick={() => onChange(f)}>
          <strong style={{ fontWeight: 600 }}>{FORMAT_LABELS[f]}</strong>
          <span className="h">{FORMAT_HINTS[f]}</span>
        </button>
      ))}
    </div>
  );
}

export function NewCardModal({ onClose, initialTitle = "" }: { onClose: () => void; initialTitle?: string }) {
  const { domains } = useCultureMeta();
  const [title, setTitle] = useState(initialTitle);
  const [format, setFormat] = useState<CardFormat>("focus");
  const [domainId, setDomainId] = useState<string | null>(null);
  const [template, setTemplate] = useState(true);
  const navigate = useNavigate();
  const toast = useToast();
  const create = async () => {
    if (!title.trim()) { toast("Donnez un titre à la fiche."); return; }
    try {
      const c = await culture.createCard({
        title: title.trim(), format, domainId,
        ...(template ? { content: cardTemplate(format), contentText: templateText(format) } : {}),
      });
      notifyChange("culture");
      onClose();
      navigate(`/page/${c.pageId}`);
    } catch (e) { toast(errorText(e)); }
  };
  return (
    <Modal title="Nouvelle fiche" onClose={onClose} width={620}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={create}>Créer la fiche</button></div></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void create(); }}>
        <label className="field"><span>Sujet</span><input className="input" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Ex. Hatchepsout, Comprendre l’Égypte ancienne…" /></label>
        <div className="field"><span>Format</span><FormatPicker value={format} onChange={setFormat} /></div>
        <label className="field"><span>Domaine</span><DomainSelect domains={domains} value={domainId} onChange={setDomainId} /></label>
        <label className="check-line">
          <button type="button" role="switch" aria-checked={template} className="toggle" onClick={() => setTemplate(!template)} aria-label="Partir d’un modèle" />
          Partir d’un modèle (sections à remplir ou supprimer librement)
        </label>
        <button type="submit" hidden />
      </form>
    </Modal>
  );
}

/** Choisir une page à relier. */
export function PagePicker({ excludeIds, onPick, onClose, title = "Relier une fiche" }: {
  excludeIds: string[]; onPick: (p: PageSummary) => void; onClose: () => void; title?: string;
}) {
  const [q, setQ] = useState("");
  const [results, setResults] = useState<PageSummary[]>([]);
  const [index, setIndex] = useState(0);
  useEffect(() => {
    const t = window.setTimeout(() => culture.findPages(q, 12).then((r) => setResults(r.filter((p) => !excludeIds.includes(p.id)))).catch(() => {}), 100);
    return () => window.clearTimeout(t);
  }, [q, excludeIds]);
  useEffect(() => setIndex(0), [results]);
  return (
    <div className="overlay" onMouseDown={onClose}>
      <div className="palette" role="dialog" aria-label={title} onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
          else if (e.key === "ArrowDown") { e.preventDefault(); setIndex((i) => Math.min(i + 1, results.length - 1)); }
          else if (e.key === "ArrowUp") { e.preventDefault(); setIndex((i) => Math.max(i - 1, 0)); }
          else if (e.key === "Enter" && results[index]) { e.preventDefault(); onPick(results[index]); }
        }}>
        <div className="palette-input">
          <Search size={17} strokeWidth={1.8} color="var(--muted)" />
          <input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder={`${title}…`} aria-label={title} />
        </div>
        <div className="palette-list">
          {results.length === 0 && <div className="palette-empty">Aucune page trouvée.</div>}
          {results.map((p, i) => (
            <button key={p.id} type="button" className="palette-item" aria-selected={i === index} onMouseEnter={() => setIndex(i)} onClick={() => onPick(p)}>
              <FileText size={16} strokeWidth={1.8} />
              <span style={{ display: "flex", flexDirection: "column", minWidth: 0 }}><span>{p.title || "Sans titre"}</span><span className="sub">{spaceLabel(p.space)}</span></span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
