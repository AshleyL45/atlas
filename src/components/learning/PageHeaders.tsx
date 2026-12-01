// En-têtes des pages de cours et de chapitres : propriétés et flashcards.
import { Check, Layers, ListChecks, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { errorText } from "../../lib/api";
import { notifyChange, useOnChange } from "../../lib/bus";
import { today } from "../../lib/dates";
import {
  BOOK_STATUS_LABELS, COURSE_KIND_LABELS, COURSE_STATUS_LABELS, learning,
  type Book, type Chapter, type Course, type CourseKind, type CourseStatus, type Deck, type Subject,
} from "../../lib/learning";
import { useToast } from "../Toast";
import { shortDate } from "./common";

/** Flashcards tirées des tableaux de vocabulaire de la page. */
function DeckControls({ pageId, subjectId, flush, label }: { pageId: string; subjectId?: string | null; flush: () => Promise<void>; label: string }) {
  const [deck, setDeck] = useState<Deck | null | undefined>(undefined);
  const toast = useToast();
  const navigate = useNavigate();
  const load = useCallback(() => { learning.deckForPage(pageId).then(setDeck).catch(() => setDeck(null)); }, [pageId]);
  useEffect(load, [load]);
  useOnChange(["cards"], load);

  const sync = async (then?: "revision" | "quiz") => {
    try {
      await flush();
      const r = await learning.syncDeck(pageId, subjectId ?? undefined);
      notifyChange("cards");
      if (r.total === 0) { toast("Aucun mot trouvé. Remplissez un tableau sous un titre « Vocabulaire » ou « Expressions » (mot, traduction, exemple)."); return; }
      if (!then) toast(`${r.total} carte${r.total > 1 ? "s" : ""} : ${r.added} nouvelle${r.added > 1 ? "s" : ""}, ${r.updated} modifiée${r.updated > 1 ? "s" : ""}.`);
      if (then === "revision") navigate(`/anglais/flashcards/${r.deckId}/revision`);
      if (then === "quiz") {
        if (r.total < 4) { toast("Il faut au moins 4 mots pour un quiz."); return; }
        navigate(`/anglais/flashcards/${r.deckId}/quiz`);
      }
    } catch (e) { toast(errorText(e)); }
  };

  return (
    <div className="v">
      {deck ? <Link to={`/anglais/flashcards/${deck.id}`} className="rel-chip" style={{ paddingRight: 10 }}><Layers size={13} /> {deck.total} carte{deck.total > 1 ? "s" : ""}{deck.due ? ` · ${deck.due} à revoir` : ""}</Link>
        : deck === null ? <span className="muted small">Pas encore de flashcards</span> : null}
      <button className="btn btn-sm" onClick={() => sync("revision")} title="Met à jour les cartes depuis les tableaux, puis lance la révision"><Layers size={14} /> {label}</button>
      <button className="btn btn-sm btn-ghost" onClick={() => sync("quiz")}><ListChecks size={14} /> Quiz</button>
      <button className="icon-btn" title="Mettre à jour les cartes depuis la page" aria-label="Mettre à jour les cartes" onClick={() => sync()}><RefreshCw size={14} /></button>
    </div>
  );
}

export function CourseHeader({ pageId, flush }: { pageId: string; flush: () => Promise<void> }) {
  const [c, setC] = useState<Course | null>(null);
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const toast = useToast();
  useEffect(() => {
    learning.course(pageId).then(setC).catch(() => {});
    learning.subjects().then(setSubjects).catch(() => {});
  }, [pageId]);
  if (!c) return null;
  const save = async (patch: Parameters<typeof learning.updateCourse>[1]) => {
    try { setC(await learning.updateCourse(pageId, patch)); notifyChange("learning"); } catch (e) { toast(errorText(e)); }
  };
  const subject = subjects.find((s) => s.id === c.subjectId);
  return (
    <div className="props">
      <span className="k">Matière</span>
      <div className="v">
        <select value={c.subjectId} onChange={(e) => save({ subjectId: e.target.value })}>
          {subjects.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
        </select>
      </div>
      <span className="k">Type</span>
      <div className="v"><select value={c.kind} onChange={(e) => save({ kind: e.target.value as CourseKind })}>
        {Object.entries(COURSE_KIND_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
      </select></div>
      <span className="k">Statut</span>
      <div className="v"><select value={c.status} onChange={(e) => save({ status: e.target.value as CourseStatus })}>
        {Object.entries(COURSE_STATUS_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
      </select></div>
      <span className="k">Dernière révision</span>
      <div className="v">
        <span className="small">{c.lastReview ? shortDate(c.lastReview) : <span className="muted">Jamais</span>}</span>
        {c.lastReview !== today() && <button className="btn btn-sm btn-ghost" onClick={() => save({ lastReview: today() })}><Check size={14} /> Revu aujourd’hui</button>}
      </div>
      {c.kind !== "dossier" && (
        <>
          <span className="k">Flashcards</span>
          <DeckControls pageId={pageId} subjectId={subject?.id} flush={flush} label="Réviser ce cours" />
        </>
      )}
    </div>
  );
}

export function ChapterHeader({ pageId, flush }: { pageId: string; flush: () => Promise<void> }) {
  const [ch, setCh] = useState<Chapter | null>(null);
  const [book, setBook] = useState<Book | null>(null);
  const toast = useToast();
  useEffect(() => {
    learning.chapterForPage(pageId).then((x) => {
      setCh(x);
      if (x) learning.book(x.bookId).then(setBook).catch(() => {});
    }).catch(() => {});
  }, [pageId]);
  if (!ch) return null;
  return (
    <div className="props">
      <span className="k">Livre</span>
      <div className="v">{book && <Link to={`/anglais/lectures/${book.id}`} className="rel-chip" style={{ paddingRight: 10 }}>{book.title}</Link>}<span className="muted small">chapitre {ch.number}</span></div>
      <span className="k">Statut</span>
      <div className="v">
        <select value={ch.status} onChange={async (e) => {
          const status = e.target.value as Chapter["status"];
          try { await learning.setChapterStatus(pageId, status); setCh({ ...ch, status, finishedAt: status === "termine" ? today() : null }); notifyChange("reading"); } catch (err) { toast(errorText(err)); }
        }}>
          {Object.entries(BOOK_STATUS_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
        </select>
        {ch.finishedAt && <span className="muted small">terminé le {shortDate(ch.finishedAt)}</span>}
      </div>
      <span className="k">Flashcards</span>
      <DeckControls pageId={pageId} subjectId={book?.subjectId} flush={flush} label="Réviser ce chapitre" />
    </div>
  );
}
