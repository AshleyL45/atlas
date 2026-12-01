// Espace Anglais : en-tête commun et navigation entre les sous-pages.
import { Copy, FileInput } from "lucide-react";
import { useState } from "react";
import { ImportReportModal } from "../../components/learning/ImportReport";
import { ai } from "../../lib/ai";
import { NavLink, Outlet } from "react-router-dom";
import { useToast } from "../../components/Toast";
import { useEnglish } from "../../components/learning/common";
import { errorText } from "../../lib/api";
import { contextAsText, learning } from "../../lib/learning";

const TABS: [string, string][] = [
  ["/anglais", "Vue d’ensemble"],
  ["/anglais/seances", "Séances"],
  ["/anglais/programme", "Programme"],
  ["/anglais/cours", "Cours et fiches"],
  ["/anglais/flashcards", "Flashcards"],
  ["/anglais/lectures", "Lectures"],
  ["/anglais/niveau", "Niveau"],
];

export function usePrepareSession() {
  const toast = useToast();
  const en = useEnglish();
  return async () => {
    if (!en) return;
    try {
      const [ctx, help] = await Promise.all([learning.context(en.id), ai.reportHelp()]);
      await navigator.clipboard.writeText(`${contextAsText(ctx)}\n\n## Compte rendu\n${help}`);
      toast("Contexte copié. Collez-le dans une conversation avec une IA ; à la fin, elle vous donnera un compte rendu à importer.");
    } catch (e) {
      toast(errorText(e));
    }
  };
}

export function EnglishLayout() {
  const prepare = usePrepareSession();
  const [importing, setImporting] = useState(false);
  return (
    <div className="page fade-in">
      <div className="page-header" style={{ marginBottom: 18 }}>
        <div>
          <h1>Anglais</h1>
          <p>À votre rythme, sans rattrapage : on reprend toujours là où vous en étiez.</p>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
        <button className="btn" onClick={() => setImporting(true)} title="Coller le compte rendu donné par une IA">
          <FileInput size={15} strokeWidth={1.9} /> Importer un compte rendu
        </button>
        <button className="btn" onClick={prepare} title="Copie votre contexte (programme, erreurs, niveau, charte) pour une conversation avec Claude">
          <Copy size={15} strokeWidth={1.9} /> Préparer ma séance
        </button>
        </div>
      </div>
      <nav className="subnav" aria-label="Sections de l’anglais">
        {TABS.map(([to, label]) => (
          <NavLink key={to} to={to} end={to === "/anglais"} className={({ isActive }) => (isActive ? "active" : "")}>{label}</NavLink>
        ))}
      </nav>
      <Outlet />
      {importing && <ImportReportModal onClose={() => setImporting(false)} />}
    </div>
  );
}
