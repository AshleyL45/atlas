// Importer un compte rendu collé depuis une conversation avec une IA.
import { ClipboardPaste } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { ai } from "../../lib/ai";
import { errorText } from "../../lib/api";
import { notifyExternalChange } from "../../lib/bus";
import { Modal } from "../culture/shared";
import { useToast } from "../Toast";

export function ImportReportModal({ onClose }: { onClose: () => void }) {
  const [text, setText] = useState("");
  const [preview, setPreview] = useState<string[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const toast = useToast();
  const navigate = useNavigate();

  const check = async (t = text) => {
    setError(null);
    setPreview(null);
    if (!t.trim()) return;
    try { setPreview(await ai.previewReport(t)); } catch (e) { setError(errorText(e)); }
  };
  const doImport = async () => {
    try {
      await ai.importReport(text);
      notifyExternalChange();
      toast("Compte rendu enregistré. Vous pouvez l’annuler depuis le journal de l’IA.");
      onClose();
      navigate("/anglais/seances");
    } catch (e) { setError(errorText(e)); }
  };

  return (
    <Modal title="Importer un compte rendu" onClose={onClose} width={620}
      footer={<><span className="muted small">Visible et annulable dans le journal de l’IA.</span>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn" onClick={onClose}>Annuler</button>
          {preview ? <button className="btn btn-primary" onClick={doImport}>Importer</button>
            : <button className="btn btn-primary" onClick={() => check()} disabled={!text.trim()}>Vérifier</button>}
        </div></>}>
      <p className="muted small" style={{ marginTop: 0 }}>Collez la réponse de l’IA, ou seulement le bloc qui commence par <code>```atlas</code>. « Préparer ma séance » demande déjà ce format à l’IA.</p>
      <textarea className="input import-area" autoFocus value={text} placeholder="```atlas&#10;{ … }&#10;```"
        onChange={(e) => { setText(e.target.value); setPreview(null); setError(null); }}
        onPaste={(e) => { const t = e.clipboardData.getData("text"); window.setTimeout(() => check(t), 0); }} />
      <button className="btn btn-sm btn-ghost" style={{ marginTop: 6 }} onClick={async () => {
        try { const t = await navigator.clipboard.readText(); setText(t); void check(t); } catch { toast("Collez avec Ctrl+V dans la zone."); }
      }}><ClipboardPaste size={14} /> Coller le presse-papiers</button>
      {error && <div className="import-error">{error}</div>}
      {preview && (
        <div className="import-preview">
          <div className="label" style={{ marginBottom: 6 }}>Ce qui sera enregistré</div>
          <ul>{preview.map((p, i) => <li key={i}>{p}</li>)}</ul>
        </div>
      )}
    </Modal>
  );
}
