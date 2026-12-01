// Barre de mise en forme qui apparaît au-dessus du texte sélectionné.
import { BubbleMenu, type Editor } from "@tiptap/react";
import { Bold, Code, Highlighter, Italic, Link2, Strikethrough, Underline, Unlink } from "lucide-react";
import { useState } from "react";

export function BubbleToolbar({ editor }: { editor: Editor }) {
  const [linking, setLinking] = useState(false);
  const [url, setUrl] = useState("");

  const startLink = () => {
    setUrl((editor.getAttributes("link").href as string) ?? "");
    setLinking(true);
  };
  const applyLink = () => {
    const href = url.trim();
    if (!href) editor.chain().focus().extendMarkRange("link").unsetLink().run();
    else {
      const full = /^(https?:|mailto:)/i.test(href) ? href : `https://${href}`;
      editor.chain().focus().extendMarkRange("link").setLink({ href: full }).run();
    }
    setLinking(false);
  };

  const btn = (label: string, active: boolean, onClick: () => void, Icon: typeof Bold) => (
    <button type="button" className="bubble-btn" aria-label={label} title={label} aria-pressed={active} onMouseDown={(e) => e.preventDefault()} onClick={onClick}>
      <Icon size={15} strokeWidth={2} />
    </button>
  );

  return (
    <BubbleMenu
      editor={editor}
      tippyOptions={{ duration: 120, placement: "top", onHidden: () => setLinking(false) }}
      shouldShow={({ editor: e, state }) => {
        const { empty } = state.selection;
        return !empty && e.isEditable && !e.isActive("image") && !e.isActive("codeBlock");
      }}
    >
      <div className="bubble">
        {linking ? (
          <form className="bubble-link" onSubmit={(e) => { e.preventDefault(); applyLink(); }}>
            <input autoFocus value={url} onChange={(e) => setUrl(e.target.value)} placeholder="Coller un lien…" aria-label="Adresse du lien"
              onKeyDown={(e) => { if (e.key === "Escape") { setLinking(false); editor.commands.focus(); } }} />
            <button type="submit" className="bubble-btn bubble-ok">OK</button>
          </form>
        ) : (
          <>
            {btn("Gras (Ctrl+B)", editor.isActive("bold"), () => editor.chain().focus().toggleBold().run(), Bold)}
            {btn("Italique (Ctrl+I)", editor.isActive("italic"), () => editor.chain().focus().toggleItalic().run(), Italic)}
            {btn("Souligné (Ctrl+U)", editor.isActive("underline"), () => editor.chain().focus().toggleUnderline().run(), Underline)}
            {btn("Barré", editor.isActive("strike"), () => editor.chain().focus().toggleStrike().run(), Strikethrough)}
            {btn("Surligner", editor.isActive("highlight"), () => editor.chain().focus().toggleHighlight().run(), Highlighter)}
            {btn("Code", editor.isActive("code"), () => editor.chain().focus().toggleCode().run(), Code)}
            <span className="bubble-sep" />
            {editor.isActive("link")
              ? btn("Retirer le lien", true, () => editor.chain().focus().extendMarkRange("link").unsetLink().run(), Unlink)
              : btn("Ajouter un lien", false, startLink, Link2)}
          </>
        )}
      </div>
    </BubbleMenu>
  );
}
