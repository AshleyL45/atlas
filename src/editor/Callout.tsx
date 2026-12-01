// Encadré : bloc mis en valeur, avec quatre variantes.
// « À retenir » (cours), « Ma note » (réflexion perso), « Source », « Attention ».
import { mergeAttributes, Node } from "@tiptap/core";
import { NodeViewContent, NodeViewWrapper, ReactNodeViewRenderer, type NodeViewProps } from "@tiptap/react";
import { AlertTriangle, Info, PenLine, Quote } from "lucide-react";

export const CALLOUT_VARIANTS = {
  info: { label: "À retenir", icon: Info },
  note: { label: "Ma note", icon: PenLine },
  source: { label: "Source", icon: Quote },
  warning: { label: "Attention", icon: AlertTriangle },
} as const;
export type CalloutVariant = keyof typeof CALLOUT_VARIANTS;
const ORDER = Object.keys(CALLOUT_VARIANTS) as CalloutVariant[];

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    callout: { setCallout: (variant?: CalloutVariant) => ReturnType };
  }
}

function CalloutView({ node, updateAttributes, editor }: NodeViewProps) {
  const variant = (node.attrs.variant as CalloutVariant) in CALLOUT_VARIANTS ? (node.attrs.variant as CalloutVariant) : "info";
  const { icon: Icon, label } = CALLOUT_VARIANTS[variant];
  const next = () => updateAttributes({ variant: ORDER[(ORDER.indexOf(variant) + 1) % ORDER.length] });
  return (
    <NodeViewWrapper className={`callout callout-${variant}`} data-callout={variant}>
      <button
        type="button"
        className="callout-icon"
        contentEditable={false}
        onClick={next}
        disabled={!editor.isEditable}
        title={`${label} — cliquer pour changer de type`}
        aria-label={`Type d’encadré : ${label}. Cliquer pour changer.`}
      >
        <Icon size={17} strokeWidth={1.9} />
      </button>
      <NodeViewContent className="callout-body" />
    </NodeViewWrapper>
  );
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
    return ReactNodeViewRenderer(CalloutView);
  },
});
