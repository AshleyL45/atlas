import GlobalDragHandle from "tiptap-extension-global-drag-handle";
// Éditeur de pages, façon Notion : « / » pour insérer un bloc, sélection pour
// mettre en forme, images par glisser-déposer ou copier-coller.
import { type Editor as TEditor } from "@tiptap/core";
import Placeholder from "@tiptap/extension-placeholder";
import { EditorContent, useEditor } from "@tiptap/react";
import { useEffect, useMemo, useRef } from "react";
import { api, errorText, type JSONContent } from "../lib/api";
import { MEDIA_PREFIX } from "../lib/media";
import { BubbleToolbar } from "./BubbleToolbar";
import { contentExtensions } from "./extensions";
import { PageLink } from "./PageLink";
import { createSlashCommand } from "./SlashCommand";

interface Props {
  initialContent: JSONContent;
  onChange: (json: JSONContent, text: string) => void;
  onError?: (message: string) => void;
  onReady?: (editor: TEditor) => void;
  autofocus?: boolean;
  /** Page en cours (exclue des suggestions de liens). */
  pageId?: string;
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
const ATTACHABLE = /\.(pdf|docx|xlsx|pptx|odt|txt|epub|mp3|m4a)$/i;
const otherFiles = (list: FileList | null | undefined) => Array.from(list ?? []).filter((f) => !f.type.startsWith("image/") && ATTACHABLE.test(f.name));

async function insertFiles(editor: TEditor, files: File[], pos: number | undefined, onError?: (m: string) => void) {
  for (const file of files) {
    try {
      const media = await api.saveMedia(file);
      const node = { type: "fileAttachment", attrs: { src: MEDIA_PREFIX + media.fileName, name: file.name, size: file.size } };
      if (pos === undefined) editor.chain().focus().insertContent(node).run();
      else editor.chain().focus().insertContentAt(pos, node).run();
    } catch (e) {
      onError?.(errorText(e));
    }
  }
}

export function Editor({ initialContent, onChange, onError, onReady, autofocus, pageId }: Props) {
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
    const pickFile = (editor: TEditor) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = ".pdf,.docx,.xlsx,.pptx,.odt,.txt,.epub,.mp3,.m4a";
      input.multiple = true;
      input.onchange = () => insertFiles(editor, otherFiles(input.files), undefined, cb.current.onError);
      input.click();
    };
    return [
      ...contentExtensions({ pageLink: PageLink.configure({ excludeId: pageId ?? null }) }),
      GlobalDragHandle.configure({ dragHandleWidth: 22, scrollTreshold: 80 }),
      Placeholder.configure({
        includeChildren: false,
        placeholder: ({ node }) =>
          node.type.name === "heading" ? "Titre" : "Écrivez, tapez « / » pour un bloc ou « [[ » pour lier une page…",
      }),
      createSlashCommand(pickImage, pickFile),
    ];
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const editor = useEditor({
    extensions,
    content: initialContent && Object.keys(initialContent).length ? initialContent : undefined,
    autofocus: autofocus ? "end" : false,
    editorProps: {
      attributes: { class: "prose", spellcheck: "true", lang: "fr" },
      handlePaste: (view, event) => {
        const files = imageFiles(event.clipboardData?.files);
        const others = otherFiles(event.clipboardData?.files);
        if (!files.length && !others.length) return false;
        const ed = (view.dom as unknown as { editor?: TEditor }).editor;
        if (ed) { void insertImages(ed, files, undefined, cb.current.onError); void insertFiles(ed, others, undefined, cb.current.onError); }
        return !!ed;
      },
      handleDrop: (view, event, _slice, moved) => {
        const files = imageFiles(event.dataTransfer?.files);
        const others = otherFiles(event.dataTransfer?.files);
        if (moved || (!files.length && !others.length)) return false;
        const ed = (view.dom as unknown as { editor?: TEditor }).editor;
        const pos = view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
        if (ed) { void insertImages(ed, files, pos, cb.current.onError); void insertFiles(ed, others, pos, cb.current.onError); }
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
