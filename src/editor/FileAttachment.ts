// Fichier joint (PDF, document…) : une carte dans la page, qui s'ouvre avec
// l'application habituelle de Windows. Affichage natif ProseMirror (sans React).
import { Node, mergeAttributes } from "@tiptap/core";
import { api } from "../lib/api";
import { MEDIA_PREFIX } from "../lib/media";

const ICON = `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 13h4M10 17h4"/></svg>`;

export function sizeLabel(n: number | null | undefined): string {
  if (!n) return "";
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} Ko`;
  return `${(n / 1024 / 1024).toFixed(1).replace(".", ",")} Mo`;
}

export const FileAttachment = Node.create({
  name: "fileAttachment",
  group: "block",
  atom: true,
  draggable: true,
  addAttributes() {
    return {
      src: { default: null },
      name: { default: "Fichier" },
      size: { default: null },
    };
  },
  parseHTML() {
    return [{
      tag: "div[data-file-attachment]",
      getAttrs: (el) => {
        const e = el as HTMLElement;
        return { src: e.getAttribute("data-src"), name: e.getAttribute("data-name") || "Fichier", size: Number(e.getAttribute("data-size")) || null };
      },
    }];
  },
  renderHTML({ node, HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-file-attachment": "", "data-src": node.attrs.src, "data-name": node.attrs.name, "data-size": node.attrs.size ?? "" }), node.attrs.name];
  },
  renderText({ node }) { return node.attrs.name; },
  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement("div");
      dom.className = "file-card";
      dom.contentEditable = "false";
      dom.setAttribute("data-file-attachment", "");
      const icon = document.createElement("span");
      icon.className = "file-icon";
      icon.innerHTML = ICON;
      const text = document.createElement("span");
      text.className = "file-text";
      const name = document.createElement("span");
      name.className = "file-name";
      name.textContent = node.attrs.name;
      const meta = document.createElement("span");
      meta.className = "file-meta";
      const ext = String(node.attrs.name).split(".").pop()?.toUpperCase() ?? "";
      meta.textContent = [ext, sizeLabel(node.attrs.size)].filter(Boolean).join(" · ") + " · cliquer pour ouvrir";
      text.append(name, meta);
      dom.append(icon, text);
      dom.addEventListener("click", () => {
        const src = String(node.attrs.src ?? "");
        if (src.startsWith(MEDIA_PREFIX)) void api.openMedia(src.slice(MEDIA_PREFIX.length)).catch(() => {});
      });
      return { dom };
    };
  },
});
