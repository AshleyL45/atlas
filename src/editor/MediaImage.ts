// Image dont la source est un fichier du dossier « medias » d'Atlas.
// Le document stocke « atlas-media:<fichier> » (portable d'un PC à l'autre),
// l'affichage le convertit en adresse servie par l'application.
import Image from "@tiptap/extension-image";
import { resolveSrc, storeSrc } from "../lib/media";

export const MediaImage = Image.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      src: {
        default: null,
        parseHTML: (el: HTMLElement) => storeSrc(el.getAttribute("src")),
        renderHTML: (attrs: Record<string, unknown>) => ({ src: resolveSrc(attrs.src as string | null) }),
      },
    };
  },
}).configure({ inline: false, allowBase64: true, HTMLAttributes: { loading: "lazy", draggable: "true" } });
