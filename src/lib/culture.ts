// Petits outils partagés par le carnet de culture et la banque de thèmes.
import type { CardFormat, Domain, JSONContent, StatusTone } from "./api";

export const FORMAT_LABELS: Record<CardFormat, string> = { panorama: "Panorama", dossier: "Dossier", focus: "Focus" };
export const FORMAT_HINTS: Record<CardFormat, string> = {
  panorama: "Comprendre un vaste sujet et ses grands repères",
  dossier: "Approfondir une question, une période, un courant",
  focus: "Zoomer sur une personne, une œuvre, un mythe, un concept",
};
export const FORMATS: CardFormat[] = ["panorama", "dossier", "focus"];

export const TONE_COLORS: Record<StatusTone, string> = {
  neutral: "var(--faint)",
  accent: "var(--accent)",
  good: "var(--good)",
  warm: "#c98a2e",
};

/** Teinte douce et stable par domaine (pour les couvertures sans image). */
const TINTS = 6;
export function domainTint(domainId: string | null | undefined): number {
  if (!domainId) return 0;
  let h = 0;
  for (const c of domainId) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return (h % TINTS) + 1;
}

/** « Histoire › Égypte ancienne » */
export function domainPath(domains: Domain[], id: string | null | undefined): string {
  if (!id) return "";
  const d = domains.find((x) => x.id === id);
  if (!d) return "";
  const parent = d.parentId ? domains.find((x) => x.id === d.parentId) : null;
  return parent ? `${parent.name} › ${d.name}` : d.name;
}

/** Domaine racine (pour les filtres et regroupements). */
export function rootDomain(domains: Domain[], id: string | null | undefined): Domain | null {
  const d = domains.find((x) => x.id === id);
  if (!d) return null;
  return d.parentId ? domains.find((x) => x.id === d.parentId) ?? d : d;
}

/** Domaines triés : chaque domaine suivi de ses sous-domaines. */
export function domainTree(domains: Domain[]): { domain: Domain; depth: number }[] {
  const roots = domains.filter((d) => !d.parentId);
  return roots.flatMap((r) => [{ domain: r, depth: 0 }, ...domains.filter((d) => d.parentId === r.id).map((d) => ({ domain: d, depth: 1 }))]);
}

/** « 1479 av. J.-C. – 1458 av. J.-C. » */
export function periodText(start: number | null, end: number | null, label?: string | null): string {
  if (label) return label;
  const y = (n: number) => (n < 0 ? `${-n} av. J.-C.` : `${n}`);
  if (start === null) return "";
  if (end === null || end === start) return y(start);
  return `${y(start)} – ${y(end)}`;
}

/** Siècle d'une année, pour les repères de la frise. */
export function centuryLabel(year: number): string {
  const roman = (n: number) => {
    const map: [number, string][] = [[1000, "M"], [900, "CM"], [500, "D"], [400, "CD"], [100, "C"], [90, "XC"], [50, "L"], [40, "XL"], [10, "X"], [9, "IX"], [5, "V"], [4, "IV"], [1, "I"]];
    let out = "";
    for (const [v, s] of map) while (n >= v) { out += s; n -= v; }
    return out;
  };
  if (year < 0) {
    const c = Math.ceil(-year / 100);
    return c > 30 ? `${Math.ceil(-year / 1000)}e millénaire av. J.-C.` : `${roman(c)}e siècle av. J.-C.`;
  }
  const c = Math.floor((year - 1) / 100) + 1;
  return `${roman(Math.max(1, c))}e siècle`;
}

export function centuryKey(year: number): number {
  if (year < 0 && Math.ceil(-year / 100) > 30) return -Math.ceil(-year / 1000) * 1000;
  return year < 0 ? -Math.ceil(-year / 100) * 100 : Math.floor((year - 1) / 100) * 100;
}

// ---------------------------------------------------------------- Modèles de fiche

const h2 = (text: string): JSONContent => ({ type: "heading", attrs: { level: 2 }, content: [{ type: "text", text }] });
const p = (): JSONContent => ({ type: "paragraph" });
const bullets = (): JSONContent => ({ type: "bulletList", content: [{ type: "listItem", content: [p()] }] });
const tasks = (): JSONContent => ({ type: "taskList", content: [{ type: "taskItem", attrs: { checked: false }, content: [p()] }] });
const callout = (variant: string, text: string): JSONContent => ({
  type: "callout", attrs: { variant },
  content: [{ type: "paragraph", content: [{ type: "text", marks: [{ type: "bold" }], text }] }, p()],
});

const SECTIONS: Record<CardFormat, JSONContent[]> = {
  panorama: [
    h2("Introduction"), p(),
    h2("Contexte"), p(),
    h2("Repères essentiels"), bullets(),
    h2("Grandes périodes ou grands courants"), p(),
    h2("Personnages ou événements importants"), bullets(),
    h2("Débats et interprétations"), p(),
  ],
  dossier: [
    h2("Introduction"), p(),
    h2("Contexte"), p(),
    h2("Développement"), p(),
    h2("Concepts importants"), bullets(),
    h2("Débats et différentes interprétations"), p(),
  ],
  focus: [
    h2("En bref"), p(),
    h2("Contexte"), p(),
    h2("L’essentiel"), p(),
    h2("Œuvres, sources, représentations"), bullets(),
    h2("Interprétations"), p(),
  ],
};

/** Modèle facultatif : des sections à remplir ou supprimer librement. */
export function cardTemplate(format: CardFormat): JSONContent {
  return {
    type: "doc",
    content: [
      ...SECTIONS[format],
      callout("source", "Sources et ressources"),
      callout("info", "Ce que je retiens"),
      callout("note", "Mes réflexions personnelles"),
      h2("Questions à approfondir"), tasks(),
      h2("Sujets associés"), { type: "paragraph", content: [{ type: "text", text: "Tapez « [[ » pour lier une autre fiche." }] },
    ],
  };
}

export function templateText(format: CardFormat): string {
  const out: string[] = [];
  const walk = (n: JSONContent) => { if (typeof n.text === "string") out.push(n.text as string); n.content?.forEach(walk); };
  walk(cardTemplate(format));
  return out.join("\n");
}

/** Typographie française : espace insécable avant ? ! : ; » et après «. */
export function frTypo(s: string): string {
  return s.replace(/ ([?!:;»])/g, "\u00a0$1").replace(/« /g, "«\u00a0");
}
