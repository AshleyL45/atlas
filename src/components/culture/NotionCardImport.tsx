// Importer une fiche du carnet de culture exportée de Notion (Markdown + images).
import { generateJSON } from "@tiptap/html";
import { FileUp } from "lucide-react";
import { marked } from "marked";
import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { api, culture, errorText, type CardFormat, type JSONContent } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { contentExtensions } from "../../editor/extensions";
import { MEDIA_PREFIX } from "../../lib/media";
import { useToast } from "../Toast";
import { DomainSelect, FormatPicker, Modal, useCultureMeta } from "./shared";

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase().trim();
const base = (p: string) => decodeURIComponent(p.split(/[\\/]/).pop() ?? p).toLowerCase();

interface Parsed {
  title: string;
  props: Record<string, string>;
  body: string;
  images: string[];
}

function parseNotion(md: string): Parsed {
  const lines = md.replace(/\r\n/g, "\n").split("\n");
  let i = 0;
  while (i < lines.length && !lines[i].trim()) i++;
  const title = lines[i]?.startsWith("# ") ? lines[i++].slice(2).trim() : "";
  while (i < lines.length && !lines[i].trim()) i++;
  const props: Record<string, string> = {};
  while (i < lines.length && /^[A-ZÀ-Ýa-zà-ÿ][\wÀ-ÿ /’'-]{0,30}: /.test(lines[i])) {
    const [k, ...v] = lines[i].split(": ");
    props[norm(k)] = v.join(": ").trim();
    i++;
  }
  const body = lines.slice(i).join("\n");
  const images = [...body.matchAll(/!\[[^\]]*\]\(([^)]+)\)/g)].map((m) => m[1]);
  if (props.image) images.push(props.image);
  return { title, props, body, images };
}

function toDoc(markdown: string, mediaMap: Map<string, string>): { doc: JSONContent; text: string } {
  // Liens Notion vers d'autres pages exportées → texte simple.
  const cleaned = markdown.replace(/(?<!!)\[([^\]]+)\]\(([^)]+\.md)\)/g, "$1");
  const html = marked.parse(cleaned, { async: false, gfm: true }) as string;
  const dom = new DOMParser().parseFromString(`<div>${html}</div>`, "text/html");
  dom.querySelectorAll("img").forEach((img) => {
    const src = img.getAttribute("src") ?? "";
    const local = mediaMap.get(base(src));
    if (local) img.setAttribute("src", MEDIA_PREFIX + local);
    else if (!/^https?:/i.test(src)) img.remove();
  });
  // Encadrés Notion : retirer la ligne d'emoji décorative en tête.
  dom.querySelectorAll("aside").forEach((a) => {
    const first = a.firstChild;
    if (first && first.nodeType === Node.TEXT_NODE && first.textContent && !/[\p{L}\p{N}]/u.test(first.textContent)) first.remove();
  });
  const doc = generateJSON(dom.body.firstElementChild!.innerHTML, contentExtensions()) as JSONContent;
  return { doc, text: dom.body.textContent ?? "" };
}

export function NotionCardImport({ onClose }: { onClose: () => void }) {
  const { domains, statuses } = useCultureMeta();
  const [files, setFiles] = useState<File[]>([]);
  const [parsed, setParsed] = useState<Parsed | null>(null);
  const [title, setTitle] = useState("");
  const [format, setFormat] = useState<CardFormat>("focus");
  const [domainId, setDomainId] = useState<string | null>(null);
  const [statusId, setStatusId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const navigate = useNavigate();
  const toast = useToast();

  const pick = async (list: FileList | null) => {
    const all = Array.from(list ?? []);
    const md = all.find((f) => /\.(md|markdown)$/i.test(f.name));
    if (!md) { toast("Choisissez le fichier .md de la fiche (et ses images si vous voulez)."); return; }
    const p = parseNotion(await md.text());
    setFiles(all);
    setParsed(p);
    setTitle(p.title);
    const f = norm(p.props.format ?? "");
    setFormat((["panorama", "dossier", "focus"].includes(f) ? f : "focus") as CardFormat);
    let d = domains.find((x) => norm(x.name) === norm(p.props.domaine ?? ""))?.id ?? null;
    if (!d && p.props.domaine) { try { d = (await culture.createDomain(p.props.domaine)).id; notifyChange("culture"); } catch { /* ignoré */ } }
    setDomainId(d);
    setStatusId(statuses.find((s) => norm(s.name) === norm(p.props.statut ?? ""))?.id ?? statuses[0]?.id ?? null);
  };

  const imagesFound = parsed ? parsed.images.filter((src) => files.some((f) => f.name.toLowerCase() === base(src))).length : 0;

  const run = async () => {
    if (!parsed) return;
    setBusy(true);
    try {
      const mediaMap = new Map<string, string>();
      for (const src of parsed.images) {
        const file = files.find((f) => f.name.toLowerCase() === base(src));
        if (file && !mediaMap.has(base(src))) mediaMap.set(base(src), (await api.saveMedia(file)).fileName);
      }
      const { doc, text } = toDoc(parsed.body, mediaMap);
      const date = parsed.props.date && !Number.isNaN(Date.parse(parsed.props.date)) ? (() => { const d = new Date(Date.parse(parsed.props.date)); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; })() : null;
      const card = await culture.createCard({ title: title.trim() || "Sans titre", format, domainId, statusId, date, content: doc, contentText: text });
      const cover = parsed.props.image ? mediaMap.get(base(parsed.props.image)) : undefined;
      if (cover) await api.updatePage(card.pageId, { coverMedia: cover });
      notifyChange("culture");
      onClose();
      navigate(`/page/${card.pageId}`);
    } catch (e) { toast(errorText(e)); setBusy(false); }
  };

  return (
    <Modal title="Importer une fiche depuis Notion" onClose={onClose} width={620}
      footer={<><span className="muted small">Rien n’est modifié dans Notion.</span><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" disabled={!parsed || busy} onClick={run}>Importer la fiche</button></div></>}>
      <div className="form">
        <p className="muted" style={{ margin: 0 }}>Sélectionnez le fichier <strong>.md</strong> de la fiche et, si vous le souhaitez, ses images (dossier « attachments » de l’export). Vous pourrez tout vérifier avant l’import.</p>
        <label className="btn" style={{ alignSelf: "flex-start", cursor: "pointer" }}>
          <FileUp size={15} /> {files.length ? `${files.length} fichier${files.length > 1 ? "s" : ""} choisi${files.length > 1 ? "s" : ""}` : "Choisir les fichiers"}
          <input type="file" multiple accept=".md,.markdown,image/*" hidden onChange={(e) => pick(e.target.files)} />
        </label>
        {parsed && (
          <>
            <label className="field"><span>Titre</span><input className="input" value={title} onChange={(e) => setTitle(e.target.value)} /></label>
            <div className="field"><span>Format</span><FormatPicker value={format} onChange={setFormat} /></div>
            <div className="field-row">
              <label className="field"><span>Domaine</span><DomainSelect domains={domains} value={domainId} onChange={setDomainId} /></label>
              <label className="field"><span>Statut</span>
                <select className="select" value={statusId ?? ""} onChange={(e) => setStatusId(e.target.value || null)}>
                  {statuses.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
                </select>
              </label>
            </div>
            <p className="muted small" style={{ margin: 0 }}>
              {parsed.images.length === 0 ? "Aucune image dans cette fiche." : `${imagesFound} image${imagesFound > 1 ? "s" : ""} sur ${parsed.images.length} retrouvée${imagesFound > 1 ? "s" : ""} parmi les fichiers choisis${imagesFound < parsed.images.length ? " (les autres seront ignorées)" : ""}.`}
            </p>
          </>
        )}
      </div>
    </Modal>
  );
}
