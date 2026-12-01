// Liens internes entre pages : taper « [[ » puis le début d'un titre.
// Le lien affiche toujours le titre actuel de la page, et alimente les liens retour.
import { mergeAttributes, Node, type Editor, type Range } from "@tiptap/core";
import { ReactRenderer } from "@tiptap/react";
import { PluginKey } from "@tiptap/pm/state";
import Suggestion, { type SuggestionKeyDownProps, type SuggestionProps } from "@tiptap/suggestion";
import { FilePlus2, FileText } from "lucide-react";
import { forwardRef, useEffect, useImperativeHandle, useState } from "react";
import { api, culture, type PageSummary } from "../lib/api";
import { spaceLabel } from "../lib/spaces";
import { placePopup } from "./SlashCommand";

export function navigateTo(path: string) {
  window.dispatchEvent(new CustomEvent("atlas:navigate", { detail: path }));
}

// Titres actuels, partagés entre tous les liens affichés.
const titles = new Map<string, Promise<string | null>>();
export function forgetTitle(id: string) { titles.delete(id); }
function liveTitle(id: string): Promise<string | null> {
  if (!titles.has(id)) {
    titles.set(id, api.getPage(id).then((p) => (p.deletedAt ? null : p.title || "Sans titre")).catch(() => null));
  }
  return titles.get(id)!;
}

const FILE_ICON = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4M10 9H8M16 13H8M16 17H8"/></svg>`;

type Item = { kind: "page"; page: PageSummary } | { kind: "create"; title: string };

interface MenuRef { onKeyDown: (p: SuggestionKeyDownProps) => boolean }

const LinkMenu = forwardRef<MenuRef, SuggestionProps<Item>>(function LinkMenu({ items, command }, ref) {
  const [index, setIndex] = useState(0);
  useEffect(() => setIndex(0), [items]);
  useImperativeHandle(ref, () => ({
    onKeyDown: ({ event }) => {
      if (!items.length) return false;
      if (event.key === "ArrowDown") { setIndex((i) => (i + 1) % items.length); return true; }
      if (event.key === "ArrowUp") { setIndex((i) => (i + items.length - 1) % items.length); return true; }
      if (event.key === "Enter" || event.key === "Tab") { command(items[index]); return true; }
      return false;
    },
  }));
  return (
    <div className="slash-menu" role="listbox" aria-label="Lier une page">
      <div className="slash-empty" style={{ padding: "6px 8px 4px", fontSize: 11, fontWeight: 600, textTransform: "uppercase", letterSpacing: ".05em" }}>Lier une page</div>
      {items.length === 0 && <div className="slash-empty">Tapez le début d’un titre…</div>}
      {items.map((it, i) => (
        <button key={it.kind === "page" ? it.page.id : "create"} type="button" role="option" aria-selected={i === index} className="slash-item"
          onMouseEnter={() => setIndex(i)} onMouseDown={(e) => { e.preventDefault(); command(it); }}>
          <span className="slash-icon">{it.kind === "page" ? <FileText size={15} /> : <FilePlus2 size={15} />}</span>
          <span className="slash-text">
            <span>{it.kind === "page" ? it.page.title || "Sans titre" : `Créer la note « ${it.title} »`}</span>
            <span className="slash-hint">{it.kind === "page" ? spaceLabel(it.page.space) : "Dans les notes personnelles"}</span>
          </span>
        </button>
      ))}
    </div>
  );
});

function insertLink(editor: Editor, range: Range, id: string, label: string) {
  editor.chain().focus().deleteRange(range).insertContent([{ type: "pageLink", attrs: { id, label } }, { type: "text", text: " " }]).run();
}

/** Le nœud seul (utilisé aussi pour convertir du HTML importé). */
export const PageLinkNode = Node.create({
  name: "pageLink",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return {
      id: { default: null, parseHTML: (el) => el.getAttribute("data-page-link") },
      label: { default: "", parseHTML: (el) => el.textContent ?? "" },
    };
  },
  parseHTML() { return [{ tag: "span[data-page-link]" }]; },
  renderHTML({ HTMLAttributes, node }) {
    return ["span", mergeAttributes({ "data-page-link": node.attrs.id, class: "page-link" }, HTMLAttributes), node.attrs.label || "Page"];
  },
  renderText({ node }) { return node.attrs.label || ""; },
});

/** Le nœud avec son affichage et la saisie « [[ ». */
export const PageLink = PageLinkNode.extend({
  addOptions() { return { excludeId: null as string | null }; },
  addNodeView() {
    return ({ node }) => {
      const id = node.attrs.id as string;
      const dom = document.createElement("span");
      dom.className = "page-link";
      dom.dataset.pageLink = id;
      dom.contentEditable = "false";
      const label = document.createElement("span");
      label.textContent = (node.attrs.label as string) || "Page";
      dom.innerHTML = FILE_ICON;
      dom.append(label);
      let missing = false;
      liveTitle(id).then((t) => {
        if (t === null) { missing = true; dom.classList.add("missing"); label.textContent = `${node.attrs.label || "Page"} (supprimée)`; dom.title = "Page supprimée"; }
        else { label.textContent = t; dom.title = `Ouvrir « ${t} »`; }
      });
      dom.addEventListener("click", () => { if (!missing) navigateTo(`/page/${id}`); });
      return { dom };
    };
  },
  addProseMirrorPlugins() {
    return [
      Suggestion<Item>({
        editor: this.editor,
        pluginKey: new PluginKey("pageLinkSuggestion"),
        char: "[[",
        allowSpaces: true,
        allow: ({ state }) => !state.selection.$from.parent.type.spec.code,
        items: async ({ query }) => {
          const q = query.replace(/\]+$/, "").trim();
          const exclude = this.options.excludeId;
          const pages = (await culture.findPages(q, 8).catch(() => [] as PageSummary[])).filter((p) => p.id !== exclude).slice(0, 7);
          const out: Item[] = pages.map((page) => ({ kind: "page", page }));
          if (q && !pages.some((p) => p.title.toLowerCase() === q.toLowerCase())) out.push({ kind: "create", title: q });
          return out;
        },
        command: async ({ editor, range, props }) => {
          if (props.kind === "page") insertLink(editor, range, props.page.id, props.page.title || "Sans titre");
          else {
            const p = await api.createPage({ space: "notes", title: props.title });
            insertLink(editor, range, p.id, p.title);
          }
        },
        render: () => {
          let renderer: ReactRenderer<MenuRef, SuggestionProps<Item>> | null = null;
          let popup: HTMLDivElement | null = null;
          const close = () => { popup?.remove(); renderer?.destroy(); popup = null; renderer = null; };
          return {
            onStart: (props) => {
              renderer = new ReactRenderer(LinkMenu, { props, editor: props.editor });
              popup = document.createElement("div");
              popup.className = "slash-popup";
              popup.appendChild(renderer.element);
              document.body.appendChild(popup);
              requestAnimationFrame(() => popup && placePopup(popup, props.clientRect?.()));
            },
            onUpdate: (props) => { renderer?.updateProps(props); if (popup) placePopup(popup, props.clientRect?.()); },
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
