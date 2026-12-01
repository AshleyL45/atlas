// Éditeur de pages, façon Notion : « / » pour insérer un bloc, sélection pour
// mettre en forme, images par glisser-déposer ou copier-coller.
import { type Editor as TEditor } from "@tiptap/core";
import CodeBlockLowlight from "@tiptap/extension-code-block-lowlight";
import Highlight from "@tiptap/extension-highlight";
import Link from "@tiptap/extension-link";
import Placeholder from "@tiptap/extension-placeholder";
import Table from "@tiptap/extension-table";
import TableCell from "@tiptap/extension-table-cell";
import TableHeader from "@tiptap/extension-table-header";
import TableRow from "@tiptap/extension-table-row";
import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import Underline from "@tiptap/extension-underline";
import { EditorContent, useEditor } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { common, createLowlight } from "lowlight";
import { useEffect, useMemo, useRef } from "react";
import { api, errorText, type JSONContent } from "../lib/api";
import { MEDIA_PREFIX } from "../lib/media";
import { BubbleToolbar } from "./BubbleToolbar";
import { Callout } from "./Callout";
import { MediaImage } from "./MediaImage";
import { createSlashCommand } from "./SlashCommand";

const lowlight = createLowlight(common);

interface Props {
  initialContent: JSONContent;
  onChange: (json: JSONContent, text: string) => void;
  onError?: (message: string) => void;
  onReady?: (editor: TEditor) => void;
  autofocus?: boolean;
}

async function insertImages(editor: TEditor, files: File[], pos: number | undefined, onError?: (m: string) => void) {
  for (const file of files) {
    try {
      const media = await api.saveMedia(file);
      const node = { type: "image", attrs: { src: MEDIA_PREFIX + media.fileName, alt: file.name.replace(/\.[^.]+$/, "") } };
      if (pos === undefined) editor.chain().focus().insertContent(node).run();
      else editor.chain().focus().insertContentAt(pos, node).run();
    } catch (e) {
      onError?.(errorText(e));
    }
  }
}

const imageFiles = (list: FileList | null | undefined) => Array.from(list ?? []).filter((f) => f.type.startsWith("image/"));

export function Editor({ initialContent, onChange, onError, onReady, autofocus }: Props) {
  // Garder les rappels à jour sans recréer l'éditeur.
  const cb = useRef({ onChange, onError });
  cb.current = { onChange, onError };

  const extensions = useMemo(() => {
    const pickImage = (editor: TEditor) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = "image/*";
      input.multiple = true;
      input.onchange = () => insertImages(editor, imageFiles(input.files), undefined, cb.current.onError);
      input.click();
    };
    return [
      StarterKit.configure({ codeBlock: false, heading: { levels: [1, 2, 3] }, dropcursor: { color: "var(--accent)", width: 2 } }),
      Placeholder.configure({
        includeChildren: false,
        placeholder: ({ node }) =>
          node.type.name === "heading" ? "Titre" : "Écrivez, ou tapez « / » pour insérer un bloc…",
      }),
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
      Callout,
      createSlashCommand(pickImage),
    ];
  }, []);

  const editor = useEditor({
    extensions,
    content: initialContent && Object.keys(initialContent).length ? initialContent : undefined,
    autofocus: autofocus ? "end" : false,
    editorProps: {
      attributes: { class: "prose", spellcheck: "true", lang: "fr" },
      handlePaste: (view, event) => {
        const files = imageFiles(event.clipboardData?.files);
        if (!files.length) return false;
        const ed = (view.dom as unknown as { editor?: TEditor }).editor;
        if (ed) insertImages(ed, files, undefined, cb.current.onError);
        return !!ed;
      },
      handleDrop: (view, event, _slice, moved) => {
        const files = imageFiles(event.dataTransfer?.files);
        if (moved || !files.length) return false;
        const ed = (view.dom as unknown as { editor?: TEditor }).editor;
        const pos = view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
        if (ed) insertImages(ed, files, pos, cb.current.onError);
        event.preventDefault();
        return !!ed;
      },
    },
    onUpdate: ({ editor: e }) => cb.current.onChange(e.getJSON() as JSONContent, e.getText({ blockSeparator: "\n" })),
  });

  useEffect(() => {
    if (editor) onReady?.(editor);
  }, [editor, onReady]);

  if (!editor) return null;
  return (
    <>
      <BubbleToolbar editor={editor} />
      <EditorContent editor={editor} />
    </>
  );
}
