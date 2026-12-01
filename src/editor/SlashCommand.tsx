// Menu « / » : taper une barre oblique pour insérer un bloc.
import { Extension, type Editor, type Range } from "@tiptap/core";
import { ReactRenderer } from "@tiptap/react";
import { PluginKey } from "@tiptap/pm/state";
import Suggestion, { type SuggestionKeyDownProps, type SuggestionProps } from "@tiptap/suggestion";
import {
  AlertTriangle, Code2, Paperclip, Heading1, Heading2, Heading3, ImageIcon, Info, List, ListChecks, ListOrdered, Minus, PenLine,
  Quote, Table, Text, TextQuote, type LucideIcon,
} from "lucide-react";
import { forwardRef, useEffect, useImperativeHandle, useRef, useState } from "react";

export interface SlashItem {
  title: string;
  hint: string;
  icon: LucideIcon;
  keywords: string;
  run: (editor: Editor, range: Range) => void;
}

/** Ouvre le sélecteur de fichiers ; défini par l'éditeur (envoi des images). */
export type PickImage = (editor: Editor) => void;

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

export function slashItems(pickImage: PickImage, pickFile?: PickImage): SlashItem[] {
  return [
    { title: "Texte", hint: "Paragraphe simple", icon: Text, keywords: "paragraphe texte p",
      run: (e, r) => e.chain().focus().deleteRange(r).setParagraph().run() },
    { title: "Titre 1", hint: "Grand titre de section", icon: Heading1, keywords: "titre h1 heading",
      run: (e, r) => e.chain().focus().deleteRange(r).setNode("heading", { level: 1 }).run() },
    { title: "Titre 2", hint: "Titre moyen", icon: Heading2, keywords: "titre h2 sous-titre",
      run: (e, r) => e.chain().focus().deleteRange(r).setNode("heading", { level: 2 }).run() },
    { title: "Titre 3", hint: "Petit titre", icon: Heading3, keywords: "titre h3",
      run: (e, r) => e.chain().focus().deleteRange(r).setNode("heading", { level: 3 }).run() },
    { title: "Liste à puces", hint: "Liste simple", icon: List, keywords: "liste puces ul bullet",
      run: (e, r) => e.chain().focus().deleteRange(r).toggleBulletList().run() },
    { title: "Liste numérotée", hint: "1, 2, 3…", icon: ListOrdered, keywords: "liste numerotee ol ordonnee",
      run: (e, r) => e.chain().focus().deleteRange(r).toggleOrderedList().run() },
    { title: "Cases à cocher", hint: "Liste de tâches", icon: ListChecks, keywords: "cases cocher taches todo",
      run: (e, r) => e.chain().focus().deleteRange(r).toggleTaskList().run() },
    { title: "Encadré « À retenir »", hint: "Mettre une information en valeur", icon: Info, keywords: "encadre callout retenir important info",
      run: (e, r) => e.chain().focus().deleteRange(r).setCallout("info").run() },
    { title: "Encadré « Ma note »", hint: "Réflexion personnelle", icon: PenLine, keywords: "encadre note perso reflexion",
      run: (e, r) => e.chain().focus().deleteRange(r).setCallout("note").run() },
    { title: "Encadré « Source »", hint: "Citation ou référence", icon: TextQuote, keywords: "encadre source reference",
      run: (e, r) => e.chain().focus().deleteRange(r).setCallout("source").run() },
    { title: "Encadré « Attention »", hint: "Point de vigilance", icon: AlertTriangle, keywords: "encadre attention avertissement",
      run: (e, r) => e.chain().focus().deleteRange(r).setCallout("warning").run() },
    { title: "Citation", hint: "Passage cité", icon: Quote, keywords: "citation quote blockquote",
      run: (e, r) => e.chain().focus().deleteRange(r).toggleBlockquote().run() },
    { title: "Tableau", hint: "3 × 3 avec en-tête", icon: Table, keywords: "tableau table grille",
      run: (e, r) => e.chain().focus().deleteRange(r).insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run() },
    { title: "Image", hint: "Depuis un fichier", icon: ImageIcon, keywords: "image photo illustration",
      run: (e, r) => { e.chain().focus().deleteRange(r).run(); pickImage(e); } },
    ...(pickFile ? [{ title: "Fichier", hint: "PDF, Word, Excel…", icon: Paperclip, keywords: "fichier pdf document piece jointe word excel",
      run: (e: Editor, r: Range) => { e.chain().focus().deleteRange(r).run(); pickFile(e); } }] : []),
    { title: "Bloc de code", hint: "Avec coloration", icon: Code2, keywords: "code programme",
      run: (e, r) => e.chain().focus().deleteRange(r).toggleCodeBlock().run() },
    { title: "Séparateur", hint: "Ligne horizontale", icon: Minus, keywords: "separateur ligne hr",
      run: (e, r) => e.chain().focus().deleteRange(r).setHorizontalRule().run() },
  ];
}

interface MenuRef {
  onKeyDown: (p: SuggestionKeyDownProps) => boolean;
}

const SlashMenu = forwardRef<MenuRef, SuggestionProps<SlashItem>>(function SlashMenu({ items, command }, ref) {
  const [index, setIndex] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => setIndex(0), [items]);
  useEffect(() => {
    listRef.current?.querySelector<HTMLElement>(`[data-i="${index}"]`)?.scrollIntoView({ block: "nearest" });
  }, [index]);

  useImperativeHandle(ref, () => ({
    onKeyDown: ({ event }) => {
      if (!items.length) return false;
      if (event.key === "ArrowDown") { setIndex((i) => (i + 1) % items.length); return true; }
      if (event.key === "ArrowUp") { setIndex((i) => (i + items.length - 1) % items.length); return true; }
      if (event.key === "Enter" || event.key === "Tab") { command(items[index]); return true; }
      return false;
    },
  }));

  if (!items.length) return <div className="slash-menu"><div className="slash-empty">Aucun bloc ne correspond</div></div>;
  return (
    <div className="slash-menu" ref={listRef} role="listbox" aria-label="Insérer un bloc">
      {items.map((item, i) => {
        const Icon = item.icon;
        return (
          <button
            key={item.title}
            type="button"
            data-i={i}
            role="option"
            aria-selected={i === index}
            className="slash-item"
            onMouseEnter={() => setIndex(i)}
            onMouseDown={(e) => { e.preventDefault(); command(item); }}
          >
            <span className="slash-icon"><Icon size={15} strokeWidth={1.8} /></span>
            <span className="slash-text"><span>{item.title}</span><span className="slash-hint">{item.hint}</span></span>
          </button>
        );
      })}
    </div>
  );
});

export function placePopup(el: HTMLElement, rect: DOMRect | null | undefined) {
  if (!rect) return;
  const h = el.offsetHeight || 320;
  const below = rect.bottom + 6;
  const top = below + h > window.innerHeight - 12 ? Math.max(12, rect.top - h - 6) : below;
  const left = Math.min(rect.left, window.innerWidth - el.offsetWidth - 12);
  el.style.top = `${top}px`;
  el.style.left = `${Math.max(12, left)}px`;
}

export function createSlashCommand(pickImage: PickImage, pickFile?: PickImage) {
  const all = slashItems(pickImage, pickFile);
  return Extension.create({
    name: "slashCommand",
    addProseMirrorPlugins() {
      return [
        Suggestion<SlashItem>({
          editor: this.editor,
          pluginKey: new PluginKey("slashCommand"),
          char: "/",
          allow: ({ state }) => !state.selection.$from.parent.type.spec.code,
          items: ({ query }) => {
            const q = norm(query);
            return all.filter((it) => norm(it.title).includes(q) || norm(it.keywords).includes(q)).slice(0, 16);
          },
          command: ({ editor, range, props }) => props.run(editor, range),
          render: () => {
            let renderer: ReactRenderer<MenuRef, SuggestionProps<SlashItem>> | null = null;
            let popup: HTMLDivElement | null = null;
            const close = () => { popup?.remove(); renderer?.destroy(); popup = null; renderer = null; };
            return {
              onStart: (props) => {
                renderer = new ReactRenderer(SlashMenu, { props, editor: props.editor });
                popup = document.createElement("div");
                popup.className = "slash-popup";
                popup.appendChild(renderer.element);
                document.body.appendChild(popup);
                requestAnimationFrame(() => popup && placePopup(popup, props.clientRect?.()));
              },
              onUpdate: (props) => {
                renderer?.updateProps(props);
                if (popup) placePopup(popup, props.clientRect?.());
              },
              onKeyDown: (props) => {
                if (props.event.key === "Escape") { close(); return true; }
                return renderer?.ref?.onKeyDown(props) ?? false;
              },
              onExit: close,
            };
          },
        }),
      ];
    },
  });
}
