// Fenêtres de la banque de thèmes : hasard, explorer, modifier, importer.
import { FileUp, Shuffle } from "lucide-react";
import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { errorText, themes, type CardFormat, type Domain, type ImportReport, type Theme, type ThemeCategory } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { FORMAT_LABELS, FORMATS, frTypo } from "../../lib/culture";
import { useToast } from "../Toast";
import { DomainSelect, FormatPicker, Modal, useCultureMeta } from "./shared";

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

// Catégorie de la banque → domaine du carnet le plus probable.
const HINTS: [string[], string][] = [
  [["mytholog"], "mythologie"],
  [["egypte", "histoire", "conflit", "archeolog", "quotidien", "objet"], "histoire"],
  [["philosoph"], "philosophie"],
  [["psycholog"], "psychologie"],
  [["religion", "theolog"], "religion"],
  [["faune", "flore", "animal", "plante"], "faune"],
  [["langue", "linguist", "etymolog"], "langues"],
  [["politique", "institution", "geopolit"], "politique"],
  [["art", "peinture", "cinema", "photo", "musique", "architecture", "design", "mode", "vetement"], "arts"],
  [["litterature", "ecriture", "livre"], "litterature"],
  [["science", "medecine", "sante", "technique", "invention", "numerique", "internet", "technolog"], "sciences"],
  [["feminis", "genre", "societe", "economie", "travail", "anthropolog", "culture", "alimentation"], "societe"],
];

export function guessDomain(categoryName: string | undefined, domains: Domain[]): string | null {
  if (!categoryName) return null;
  const c = norm(categoryName);
  const exact = domains.find((d) => norm(d.name) === c);
  if (exact) return exact.id;
  for (const [keys, target] of HINTS) {
    if (keys.some((k) => c.includes(k))) {
      const d = domains.find((x) => !x.parentId && norm(x.name).startsWith(target));
      if (d) return d.id;
    }
  }
  return null;
}

export function ExploreModal({ theme, category, onClose }: { theme: Theme; category?: ThemeCategory; onClose: () => void }) {
  const { domains } = useCultureMeta();
  const [domainId, setDomainId] = useState<string | null>(null);
  const [format, setFormat] = useState<CardFormat>(theme.format ?? "focus");
  const [template, setTemplate] = useState(true);
  const [busy, setBusy] = useState(false);
  const navigate = useNavigate();
  const toast = useToast();
  useEffect(() => { if (domains.length && domainId === null) setDomainId(guessDomain(category?.name, domains)); }, [domains, category, domainId]);

  const go = async () => {
    setBusy(true);
    try {
      const pageId = await themes.explore(theme.id, { domainId, format, template });
      notifyChange("themes");
      notifyChange("culture");
      onClose();
      navigate(`/page/${pageId}`);
    } catch (e) { toast(errorText(e)); setBusy(false); }
  };

  return (
    <Modal title="Explorer ce sujet" onClose={onClose} width={620}
      footer={<><span className="muted small">La fiche reprend le titre et les notes de l’idée.</span><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={go} disabled={busy}>Créer la fiche</button></div></>}>
      <div className="form">
        <div style={{ fontSize: 17, fontWeight: 600, letterSpacing: "-0.01em", lineHeight: 1.35 }}>{frTypo(theme.title)}</div>
        <div className="field"><span>Format</span><FormatPicker value={format} onChange={setFormat} /></div>
        <label className="field"><span>Domaine du carnet</span><DomainSelect domains={domains} value={domainId} onChange={setDomainId} /></label>
        <label className="check-line">
          <button type="button" role="switch" aria-checked={template} className="toggle" onClick={() => setTemplate(!template)} aria-label="Partir d’un modèle" />
          Partir du squelette de fiche
        </label>
      </div>
    </Modal>
  );
}

export function RandomThemeModal({ onClose }: { onClose: () => void }) {
  const [cats, setCats] = useState<ThemeCategory[]>([]);
  const [cat, setCat] = useState<string | null>(null);
  const [theme, setTheme] = useState<Theme | null | undefined>(undefined);
  const [exploring, setExploring] = useState(false);
  const draw = (c: string | null) => themes.random(c).then(setTheme).catch(() => setTheme(null));
  useEffect(() => { themes.categories().then(setCats).catch(() => {}); void draw(null); }, []);
  const category = cats.find((c) => c.id === theme?.categoryId);

  if (exploring && theme) return <ExploreModal key={theme.id} theme={theme} category={category} onClose={onClose} />;
  return (
    <Modal title="Un sujet au hasard" onClose={onClose} width={560}
      footer={<>
        <select className="select" style={{ width: 230 }} value={cat ?? ""} onChange={(e) => { const v = e.target.value || null; setCat(v); void draw(v); }} aria-label="Catégorie">
          <option value="">Toutes les catégories</option>
          {cats.map((c) => <option key={c.id} value={c.id}>{c.emoji ? `${c.emoji} ` : ""}{c.name}</option>)}
        </select>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn" onClick={() => draw(cat)}><Shuffle size={15} /> Un autre</button>
          <button className="btn btn-primary" disabled={!theme} onClick={() => setExploring(true)}>Explorer ce sujet</button>
        </div>
      </>}>
      {theme === undefined ? null : theme === null ? (
        <p className="muted" style={{ textAlign: "center", padding: "24px 0" }}>Aucune idée à explorer {cat ? "dans cette catégorie" : "pour l’instant"}. Ajoutez-en dans la banque de thèmes, ou importez celle de Notion.</p>
      ) : (
        <div className="random-card fade-in" key={theme.id}>
          {category && <span className="pill">{category.emoji} {category.name}</span>}
          <div className="ttl">{frTypo(theme.title)}</div>
          {theme.format && <span className={`fmt ${theme.format}`}>{FORMAT_LABELS[theme.format]}</span>}
          {theme.description && <p className="muted" style={{ marginTop: 14 }}>{theme.description}</p>}
        </div>
      )}
    </Modal>
  );
}

export function ThemeEditModal({ theme, cats, onClose }: { theme: Theme; cats: ThemeCategory[]; onClose: () => void }) {
  const [title, setTitle] = useState(theme.title);
  const [categoryId, setCategoryId] = useState(theme.categoryId);
  const [format, setFormat] = useState<CardFormat | null>(theme.format);
  const [description, setDescription] = useState(theme.description ?? "");
  const [notes, setNotes] = useState(theme.notes ?? "");
  const toast = useToast();
  const save = async () => {
    try {
      await themes.update(theme.id, { title, categoryId, format, description: description.trim() || null, notes: notes.trim() || null });
      notifyChange("themes");
      onClose();
    } catch (e) { toast(errorText(e)); }
  };
  return (
    <Modal title="Modifier l’idée" onClose={onClose} width={580}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={save}>Enregistrer</button></div></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <label className="field"><span>Sujet</span><input className="input" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} /></label>
        <div className="field-row">
          <label className="field"><span>Catégorie</span>
            <select className="select" value={categoryId ?? ""} onChange={(e) => setCategoryId(e.target.value || null)}>
              <option value="">Sans catégorie</option>
              {cats.map((c) => <option key={c.id} value={c.id}>{c.emoji ? `${c.emoji} ` : ""}{c.name}</option>)}
            </select>
          </label>
          <label className="field"><span>Format</span>
            <select className="select" value={format ?? ""} onChange={(e) => setFormat((e.target.value || null) as CardFormat | null)}>
              <option value="">À décider</option>
              {FORMATS.map((f) => <option key={f} value={f}>{FORMAT_LABELS[f]}</option>)}
            </select>
          </label>
        </div>
        <label className="field"><span>Description (facultatif)</span><textarea className="input" value={description} onChange={(e) => setDescription(e.target.value)} /></label>
        <label className="field"><span>Notes, pistes, sujets associés (facultatif)</span><textarea className="input" value={notes} onChange={(e) => setNotes(e.target.value)} /></label>
        <button type="submit" hidden />
      </form>
    </Modal>
  );
}

export function ImportBankModal({ onClose }: { onClose: () => void }) {
  const [md, setMd] = useState<string | null>(null);
  const [fileName, setFileName] = useState("");
  const [preview, setPreview] = useState<ImportReport | null>(null);
  const [done, setDone] = useState<ImportReport | null>(null);
  const toast = useToast();

  const pick = async (f: File | undefined) => {
    if (!f) return;
    const text = await f.text();
    setFileName(f.name);
    setMd(text);
    try { setPreview(await themes.importBank(text, true)); } catch (e) { toast(errorText(e)); }
  };
  const run = async () => {
    if (!md) return;
    try { setDone(await themes.importBank(md, false)); notifyChange("themes"); } catch (e) { toast(errorText(e)); }
  };

  return (
    <Modal title="Importer la banque de thèmes de Notion" onClose={onClose} width={560}
      footer={done ? <><span /><button className="btn btn-primary" onClick={onClose}>Terminer</button></> : <><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button>
        <button className="btn btn-primary" disabled={!preview || !preview.looksLikeBank || preview.themesCreated === 0} onClick={run}>{preview ? `Importer ${preview.themesCreated} sujet${preview.themesCreated > 1 ? "s" : ""}` : "Importer"}</button></div></>}>
      {done ? (
        <div className="form">
          <p style={{ margin: 0, fontSize: 15 }}><strong>{done.themesCreated}</strong> sujets importés dans <strong>{done.categoriesCreated}</strong> nouvelles catégories.</p>
          {done.duplicates > 0 && <p className="muted" style={{ margin: 0 }}>{done.duplicates} sujet{done.duplicates > 1 ? "s" : ""} déjà présent{done.duplicates > 1 ? "s" : ""}, ignoré{done.duplicates > 1 ? "s" : ""}.</p>}
          <p className="muted small" style={{ margin: 0 }}>Rien n’a été modifié dans Notion.</p>
        </div>
      ) : (
        <div className="form">
          <p className="muted" style={{ margin: 0 }}>Choisissez le fichier « Banque de thèmes… .md » de votre export Notion (format Markdown &amp; CSV). Atlas affiche d’abord ce qu’il va importer ; les sujets déjà présents ne sont pas dupliqués.</p>
          <label className="btn" style={{ alignSelf: "flex-start", cursor: "pointer" }}>
            <FileUp size={15} /> {fileName || "Choisir le fichier .md"}
            <input type="file" accept=".md,.markdown,text/markdown" hidden onChange={(e) => pick(e.target.files?.[0])} />
          </label>
          {preview && !preview.looksLikeBank && (
            <div className="card" style={{ padding: 16, background: "var(--warn-bg)", borderColor: "transparent", color: "var(--warn-ink)" }}>
              Ce fichier ne ressemble pas à une banque de thèmes : c’est sans doute une fiche du carnet. Pour importer une fiche, utilisez « Importer » dans le Carnet de culture.
            </div>
          )}
          {preview && preview.looksLikeBank && (
            <div className="card" style={{ padding: 16 }}>
              <div><strong>{preview.themesFound}</strong> sujets trouvés dans <strong>{preview.categoriesFound}</strong> catégories.</div>
              <div className="muted small" style={{ marginTop: 6 }}>
                {preview.themesCreated} à importer · {preview.duplicates} déjà présent{preview.duplicates > 1 ? "s" : ""} · {preview.categoriesCreated} nouvelle{preview.categoriesCreated > 1 ? "s" : ""} catégorie{preview.categoriesCreated > 1 ? "s" : ""}
                {preview.skipped.length > 0 && ` · ${preview.skipped.length} ligne${preview.skipped.length > 1 ? "s" : ""} non reconnue${preview.skipped.length > 1 ? "s" : ""}`}
              </div>
            </div>
          )}
        </div>
      )}
    </Modal>
  );
}
