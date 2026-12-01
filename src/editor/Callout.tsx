// Encadré : bloc mis en valeur, avec quatre variantes.
// « À retenir » (cours), « Ma note » (réflexion perso), « Source », « Attention ».
import { mergeAttributes, Node } from "@tiptap/core";

// Icônes (tracés Lucide) dessinées sans React : l'encadré est un affichage
// ProseMirror natif, plus robuste lors des changements de page.
const svg = (paths: string) =>
  `<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths}</svg>`;

export const CALLOUT_VARIANTS = {
  info: { label: "À retenir", icon: svg('<circle cx="12" cy="12" r="10"/><path d="M12 16v-4M12 8h.01"/>') },
  note: { label: "Ma note", icon: svg('<path d="M12 20h9"/><path d="M16.4 3.6a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>') },
  source: { label: "Source", icon: svg('<path d="M16 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z"/><path d="M5 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z"/>') },
  warning: { label: "Attention", icon: svg('<path d="m21.7 18-8-14a2 2 0 0 0-3.5 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.7-3"/><path d="M12 9v4M12 17h.01"/>') },
} as const;
export type CalloutVariant = keyof typeof CALLOUT_VARIANTS;
const ORDER = Object.keys(CALLOUT_VARIANTS) as CalloutVariant[];

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    callout: { setCallout: (variant?: CalloutVariant) => ReturnType };
  }
}

export const Callout = Node.create({
  name: "callout",
  group: "block",
  content: "block+",
  defining: true,

  addAttributes() {
    return {
      variant: {
        default: "info",
        parseHTML: (el) => el.getAttribute("data-callout") || "info",
        renderHTML: (attrs) => ({ "data-callout": attrs.variant }),
      },
    };
  },

  parseHTML() {
    return [{ tag: "div[data-callout]" }, { tag: "aside" }];
  },

  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { class: `callout callout-${HTMLAttributes["data-callout"]}` }), 0];
  },

  addCommands() {
    return {
      setCallout:
        (variant = "info") =>
        ({ commands }) =>
          commands.wrapIn(this.name, { variant }),
    };
  },

  addNodeView() {
    return ({ node, editor, getPos }) => {
      let current = node;
      const dom = document.createElement("div");
      const button = document.createElement("button");
      button.type = "button";
      button.className = "callout-icon";
      button.contentEditable = "false";
      const content = document.createElement("div");
      content.className = "callout-body";
      dom.append(button, content);

      const paint = () => {
        const v = (current.attrs.variant as CalloutVariant) in CALLOUT_VARIANTS ? (current.attrs.variant as CalloutVariant) : "info";
        dom.className = `callout callout-${v}`;
        dom.dataset.callout = v;
        button.innerHTML = CALLOUT_VARIANTS[v].icon;
        button.title = `${CALLOUT_VARIANTS[v].label} — cliquer pour changer de type`;
        button.setAttribute("aria-label", `Type d’encadré : ${CALLOUT_VARIANTS[v].label}. Cliquer pour changer.`);
        button.disabled = !editor.isEditable;
      };
      button.addEventListener("mousedown", (e) => e.preventDefault());
      button.addEventListener("click", () => {
        const pos = typeof getPos === "function" ? getPos() : undefined;
        if (pos === undefined) return;
        const v = current.attrs.variant as CalloutVariant;
        const next = ORDER[(ORDER.indexOf(v) + 1) % ORDER.length];
        editor.view.dispatch(editor.view.state.tr.setNodeMarkup(pos, undefined, { ...current.attrs, variant: next }));
      });
      paint();
      return {
        dom,
        contentDOM: content,
        update: (updated) => {
          if (updated.type !== current.type) return false;
          current = updated;
          paint();
          return true;
        },
        ignoreMutation: (m) => m.target === button || button.contains(m.target as globalThis.Node),
      };
    };
  },
});
