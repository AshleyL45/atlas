// En-tête d'une fiche du carnet : couverture, format, domaine, statut, date,
// période (pour la frise) et fiches reliées.
import { ImagePlus, Link2, Plus, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { api, culture, errorText, type CardFormat, type CultureCard, type PageSummary } from "../../lib/api";
import { notifyChange, useOnChange } from "../../lib/bus";
import { FORMAT_LABELS, FORMATS, periodText } from "../../lib/culture";
import { mediaUrl } from "../../lib/media";
import { useToast } from "../Toast";
import { DomainSelect, PagePicker, useCultureMeta } from "./shared";

function YearInput({ value, onChange, label }: { value: number | null; onChange: (v: number | null) => void; label: string }) {
  const [year, setYear] = useState(value === null ? "" : String(Math.abs(value)));
  const [bc, setBc] = useState(value !== null && value < 0);
  useEffect(() => { setYear(value === null ? "" : String(Math.abs(value))); setBc(value !== null && value < 0); }, [value]);
  const commit = (y: string, b: boolean) => {
    const n = parseInt(y, 10);
    onChange(Number.isFinite(n) && n > 0 ? (b ? -n : n) : null);
  };
  return (
    <span style={{ display: "inline-flex", alignItems: "center", gap: 2 }}>
      <input type="number" min={1} inputMode="numeric" aria-label={label} placeholder="année" style={{ width: 84 }} value={year}
        onChange={(e) => setYear(e.target.value)} onBlur={() => commit(year, bc)} onKeyDown={(e) => e.key === "Enter" && commit(year, bc)} />
      <select aria-label={`${label} : ère`} value={bc ? "bc" : "ad"} onChange={(e) => { setBc(e.target.value === "bc"); commit(year, e.target.value === "bc"); }}>
        <option value="ad">ap. J.-C.</option>
        <option value="bc">av. J.-C.</option>
      </select>
    </span>
  );
}

/** Image de couverture d'une page (au-dessus du titre). */
export function CardCover({ pageId, cover, onCoverChange }: { pageId: string; cover: string | null; onCoverChange: (c: string | null) => void }) {
  const fileRef = useRef<HTMLInputElement>(null);
  const toast = useToast();
  const setCover = async (file: File | undefined) => {
    if (!file) return;
    try {
      const m = await api.saveMedia(file);
      await api.updatePage(pageId, { coverMedia: m.fileName });
      onCoverChange(m.fileName);
      notifyChange("culture");
    } catch (e) { toast(errorText(e)); }
  };
  const removeCover = async () => { await api.updatePage(pageId, { coverMedia: null }); onCoverChange(null); notifyChange("culture"); };
  return (
    <>
      <input ref={fileRef} type="file" accept="image/*" hidden onChange={(e) => { void setCover(e.target.files?.[0]); e.target.value = ""; }} />
      {cover ? (
        <div className="doc-cover">
          <img src={mediaUrl(cover)} alt="" />
          <div className="cover-actions">
            <button className="btn btn-sm" onClick={() => fileRef.current?.click()}><ImagePlus size={14} /> Changer</button>
            <button className="btn btn-sm" onClick={removeCover} aria-label="Retirer la couverture"><Trash2 size={14} /></button>
          </div>
        </div>
      ) : (
        <button className="btn btn-ghost btn-sm" style={{ marginBottom: 10, marginLeft: -10 }} onClick={() => fileRef.current?.click()}>
          <ImagePlus size={14} /> Ajouter une image de couverture
        </button>
      )}
    </>
  );
}

export function CardHeader({ pageId }: { pageId: string }) {
  const { domains, statuses } = useCultureMeta();
  const [card, setCard] = useState<CultureCard | null>(null);
  const [related, setRelated] = useState<PageSummary[]>([]);
  const [picking, setPicking] = useState(false);
  const toast = useToast();

  const load = useCallback(() => {
    culture.card(pageId).then(setCard).catch(() => setCard(null));
    culture.related(pageId).then(setRelated).catch(() => {});
  }, [pageId]);
  useEffect(load, [load]);
  useOnChange(["culture"], load);

  const patch = async (p: Parameters<typeof culture.updateCard>[1]) => {
    try { setCard(await culture.updateCard(pageId, p)); notifyChange("culture"); } catch (e) { toast(errorText(e)); }
  };
  if (!card) return null;
  return (
    <>
      <PropsGrid card={card} domains={domains} statuses={statuses} patch={patch} />
      <div className="props" style={{ marginTop: -8 }}>
        <span className="k">Fiches reliées</span>
        <span className="v">
          {related.map((r) => (
            <span key={r.id} className="rel-chip">
              <Link to={`/page/${r.id}`} style={{ color: "inherit", textDecoration: "none" }}>{r.title || "Sans titre"}</Link>
              <button className="x" aria-label={`Délier ${r.title}`} onClick={async () => { await culture.unrelate(pageId, r.id); notifyChange("culture"); }}><X size={12} /></button>
            </span>
          ))}
          <button className="btn btn-ghost btn-sm" onClick={() => setPicking(true)}><Link2 size={13} /> Relier</button>
        </span>
      </div>
      {picking && (
        <PagePicker excludeIds={[pageId, ...related.map((r) => r.id)]} onClose={() => setPicking(false)}
          onPick={async (p) => { setPicking(false); try { await culture.relate(pageId, p.id); notifyChange("culture"); } catch (e) { toast(errorText(e)); } }} />
      )}
    </>
  );
}

function PropsGrid({ card, domains, statuses, patch }: {
  card: CultureCard;
  domains: ReturnType<typeof useCultureMeta>["domains"];
  statuses: ReturnType<typeof useCultureMeta>["statuses"];
  patch: (p: Parameters<typeof culture.updateCard>[1]) => Promise<void>;
}) {
  const [showPeriod, setShowPeriod] = useState(card.periodStart !== null);
  return (
    <div className="props">
      <span className="k">Format</span>
      <span className="v">
        <div className="segmented" role="group" aria-label="Format">
          {FORMATS.map((f) => <button key={f} type="button" aria-pressed={card.format === f} onClick={() => patch({ format: f as CardFormat })}>{FORMAT_LABELS[f]}</button>)}
        </div>
      </span>
      <span className="k">Domaine</span>
      <span className="v"><DomainSelect domains={domains} value={card.domainId} onChange={(id) => patch({ domainId: id })} className="" /></span>
      <span className="k">Statut</span>
      <span className="v">
        <select value={card.statusId ?? ""} onChange={(e) => patch({ statusId: e.target.value || null })} aria-label="Statut">
          <option value="">Sans statut</option>
          {statuses.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
        </select>
      </span>
      <span className="k">Date</span>
      <span className="v"><input type="date" value={card.date ?? ""} onChange={(e) => patch({ date: e.target.value || null })} aria-label="Date de la fiche" /></span>
      <span className="k">Période</span>
      <span className="v">
        {showPeriod ? (
          <>
            <YearInput label="Début de la période" value={card.periodStart} onChange={(v) => patch({ periodStart: v })} />
            <span className="muted">→</span>
            <YearInput label="Fin de la période" value={card.periodEnd} onChange={(v) => patch({ periodEnd: v })} />
            {card.periodStart !== null && <span className="muted small" style={{ marginLeft: 6 }}>{periodText(card.periodStart, card.periodEnd)} · visible sur la frise</span>}
          </>
        ) : (
          <button className="btn btn-ghost btn-sm" onClick={() => setShowPeriod(true)} style={{ marginLeft: -6 }}><Plus size={13} /> Ajouter une période (pour la frise)</button>
        )}
      </span>
    </div>
  );
}

/** Liens retour et fiches reliées, en bas de chaque page. */
export function LinksPanel({ pageId }: { pageId: string }) {
  const [back, setBack] = useState<PageSummary[]>([]);
  const load = useCallback(() => { culture.backlinks(pageId).then(setBack).catch(() => {}); }, [pageId]);
  useEffect(load, [load]);
  useOnChange(["pages", "culture"], load);
  if (back.length === 0) return null;
  return (
    <div className="links-panel">
      <h3>Mentionnée dans {back.length} page{back.length > 1 ? "s" : ""}</h3>
      <div className="grid-2" style={{ gap: 10 }}>
        {back.map((p) => (
          <Link key={p.id} to={`/page/${p.id}`} className="link-card">
            <span style={{ fontWeight: 500 }}>{p.title || "Sans titre"}</span>
            <span className="sub">{p.excerpt}</span>
          </Link>
        ))}
      </div>
    </div>
  );
}
