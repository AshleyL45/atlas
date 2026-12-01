// Les types de blocs que comprend l'éditeur. Partagé entre l'éditeur et la
// conversion de contenus importés (Markdown/HTML de Notion → document Atlas).
import CodeBlockLowlight from "@tiptap/extension-code-block-lowlight";
import Highlight from "@tiptap/extension-highlight";
import Link from "@tiptap/extension-link";
import Table from "@tiptap/extension-table";
import TableCell from "@tiptap/extension-table-cell";
import TableHeader from "@tiptap/extension-table-header";
import TableRow from "@tiptap/extension-table-row";
import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import Underline from "@tiptap/extension-underline";
import StarterKit from "@tiptap/starter-kit";
import type { AnyExtension } from "@tiptap/core";
import { common, createLowlight } from "lowlight";
import { Callout } from "./Callout";
import { FileAttachment } from "./FileAttachment";
import { MediaImage } from "./MediaImage";
import { PageLinkNode } from "./PageLink";

const lowlight = createLowlight(common);

export function contentExtensions(opts: { pageLink?: AnyExtension } = {}): AnyExtension[] {
  return [
    StarterKit.configure({ codeBlock: false, heading: { levels: [1, 2, 3] }, dropcursor: { color: "var(--accent)", width: 2 } }),
    Underline,
    Highlight.configure({ multicolor: false }),
    Link.configure({ openOnClick: false, autolink: true, HTMLAttributes: { rel: "noopener noreferrer", target: "_blank" } }),
    TaskList,
    TaskItem.configure({ nested: true }),
    Table.configure({ resizable: true, lastColumnResizable: false }),
    TableRow,
    TableHeader,
    TableCell,
    CodeBlockLowlight.configure({ lowlight, defaultLanguage: null }),
    MediaImage,
    FileAttachment,
    Callout,
    opts.pageLink ?? PageLinkNode,
  ];
}
