// Lectures : galerie de livres, page d'un livre et sommaire des chapitres.
import { ChevronLeft, ImagePlus, Plus, Trash2 } from "lucide-react";
import { useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { CoverArt, Modal, PromptModal } from "../../components/culture/shared";
import { AutoText, shortDate, useEnglish, useLoad } from "../../components/learning/common";
import { useToast } from "../../components/Toast";
import { api, errorText } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { BOOK_STATUS_LABELS, LEVELS, learning, type Book, type BookInput, type Chapter } from "../../lib/learning";
import { progress } from "./EnglishHome";

const STATUS_DOT: Record<Book["status"], string> = { a_lire: "var(--faint)", en_cours: "var(--accent)", termine: "#4f9d7a" };

export function ReadingsPage() {
  const en = useEnglish();
  const [books] = useLoad<Book[]>(() => learning.books(), ["reading", "pages"]);
  const [creating, setCreating] = useState(false);
  if (!books) return null;
  return (
    <div>
      <div className="toolbar" style={{ marginBottom: 16 }}>
        <span className="muted small">Lire en anglais, chapitre par chapitre : vocabulaire, expressions, résumé oral et corrections.</span>
        <button className="btn btn-primary btn-sm" onClick={() => setCreating(true)}><Plus size={15} /> Nouveau livre</button>
      </div>
      {books.length === 0 && <div className="empty"><h3>Aucune lecture</h3><p>Ajoutez un livre pour suivre votre lecture chapitre par chapitre.</p></div>}
      <div className="gallery">
        {books.map((b) => (
          <Link key={b.id} to={`/anglais/lectures/${b.id}`} className="culture-card">
            <CoverArt cover={b.coverMedia} title={b.title} domainId={null} className="cover book-cover">
              {b.level && <span className="badge">{b.level}</span>}
            </CoverArt>
            <div className="body">
              <div className="title">{b.title}</div>
              {b.author && <div className="muted small">{b.author}</div>}
              <div className="progress"><span style={{ width: `${progress(b.chaptersDone, b.chaptersTotal ?? b.chaptersCount)}%` }} /></div>
              <div className="meta">
                <span className="status-dot" style={{ ["--dot" as string]: STATUS_DOT[b.status] }}>{BOOK_STATUS_LABELS[b.status]}</span>
                <span>{b.chaptersDone}{b.chaptersTotal ? ` / ${b.chaptersTotal}` : ""} chap.</span>
              </div>
            </div>
          </Link>
        ))}
      </div>
      {creating && <BookModal subjectId={en?.id ?? null} onClose={() => setCreating(false)} />}
    </div>
  );
}

function BookModal({ subjectId, book, onClose }: { subjectId: string | null; book?: Book; onClose: () => void }) {
  const [f, setF] = useState({
    title: book?.title ?? "", author: book?.author ?? "", level: book?.level ?? "", genre: book?.genre ?? "",
    chaptersTotal: book?.chaptersTotal ? String(book.chaptersTotal) : "",
  });
  const toast = useToast();
  const navigate = useNavigate();
  const ok = async () => {
    if (!f.title.trim()) return;
    const input: BookInput = {
      title: f.title.trim(), author: f.author.trim() || null, level: f.level || null, genre: f.genre.trim() || null,
      chaptersTotal: f.chaptersTotal ? Number(f.chaptersTotal) : null,
    };
    try {
      if (book) await learning.updateBook(book.id, input);
      else { const b = await learning.createBook(subjectId, { ...input, status: "en_cours" }); navigate(`/anglais/lectures/${b.id}`); }
      notifyChange("reading");
      onClose();
    } catch (e) { toast(errorText(e)); }
  };
  return (
    <Modal title={book ? "Modifier le livre" : "Nouveau livre"} onClose={onClose} width={480}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={onClose}>Annuler</button><button className="btn btn-primary" onClick={ok}>{book ? "Enregistrer" : "Créer"}</button></div></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void ok(); }}>
        <label className="field"><span>Titre</span><input className="input" autoFocus value={f.title} onChange={(e) => setF({ ...f, title: e.target.value })} /></label>
        <label className="field"><span>Auteur</span><input className="input" value={f.author} onChange={(e) => setF({ ...f, author: e.target.value })} /></label>
        <div className="field-row">
          <label className="field"><span>Niveau</span>
            <select className="select" value={f.level} onChange={(e) => setF({ ...f, level: e.target.value })}>
              <option value="">Non précisé</option>{LEVELS.map((l) => <option key={l} value={l}>{l}</option>)}
            </select>
          </label>
          <label className="field"><span>Nombre de chapitres</span><input className="input" type="number" min={1} value={f.chaptersTotal} onChange={(e) => setF({ ...f, chaptersTotal: e.target.value })} /></label>
        </div>
        <label className="field"><span>Genre</span><input className="input" value={f.genre} onChange={(e) => setF({ ...f, genre: e.target.value })} placeholder="Roman policier" /></label>
        <button type="submit" hidden />
      </form>
    </Modal>
  );
}

export function BookPage() {
  const { bookId = "" } = useParams();
  const [book, reloadBook] = useLoad<Book>(() => learning.book(bookId), ["reading"], [bookId]);
  const [chapters] = useLoad<Chapter[]>(() => learning.chapters(bookId), ["reading", "pages"], [bookId]);
  const [editing, setEditing] = useState(false);
  const [adding, setAdding] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);
  const toast = useToast();
  const navigate = useNavigate();
  if (!book || !chapters) return null;

  const update = async (input: BookInput) => {
    try { await learning.updateBook(book.id, input); notifyChange("reading"); reloadBook(); } catch (e) { toast(errorText(e)); }
  };

  return (
    <div>
      <Link to="/anglais/lectures" className="card-link back-link"><ChevronLeft size={14} /> Lectures</Link>
      <div className="book-head">
        <div className="book-cover-big" onClick={() => fileRef.current?.click()} title="Changer la couverture">
          <CoverArt cover={book.coverMedia} title={book.title} domainId={null} className="cover book-cover" />
          <span className="cover-edit"><ImagePlus size={14} /></span>
        </div>
        <input ref={fileRef} type="file" accept="image/*" hidden onChange={async (e) => {
          const file = e.target.files?.[0]; e.target.value = "";
          if (!file) return;
          try { const m = await api.saveMedia(file); await update({ coverMedia: m.fileName }); } catch (err) { toast(errorText(err)); }
        }} />
        <div style={{ flex: 1, minWidth: 0 }}>
          <h2 className="book-title">{book.title}</h2>
          <div className="muted">{[book.author, book.genre, book.level].filter(Boolean).join(" · ")}</div>
          <div className="props" style={{ marginTop: 12 }}>
            <span className="k">Statut</span>
            <div className="v"><select value={book.status} onChange={(e) => update({ status: e.target.value as Book["status"] })}>
              {Object.entries(BOOK_STATUS_LABELS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
            </select></div>
            <span className="k">Avancement</span>
            <div className="v" style={{ gap: 10 }}>
              <div className="progress" style={{ width: 180 }}><span style={{ width: `${progress(book.chaptersDone, book.chaptersTotal ?? book.chaptersCount)}%` }} /></div>
              <span className="muted small">{book.chaptersDone} chapitre{book.chaptersDone > 1 ? "s" : ""} terminé{book.chaptersDone > 1 ? "s" : ""}{book.chaptersTotal ? ` sur ${book.chaptersTotal}` : ""}</span>
            </div>
          </div>
          <button className="btn btn-sm" onClick={() => setEditing(true)}>Modifier les informations</button>
        </div>
      </div>

      <div className="grid-3" style={{ marginTop: 24, alignItems: "start" }}>
        <section className="card span-2">
          <div className="card-head"><h2>Sommaire</h2><button className="btn btn-primary btn-sm" onClick={() => setAdding(true)}><Plus size={15} /> Nouveau chapitre</button></div>
          {chapters.length === 0 && <p className="muted small" style={{ margin: 0 }}>Ajoutez le premier chapitre. Sa page contiendra des tableaux de vocabulaire, d’expressions et de constructions, votre résumé oral et ses corrections.</p>}
          {chapters.map((c) => (
            <Link key={c.pageId} to={`/page/${c.pageId}`} className="list-row">
              <span className="queue-num">{c.number}</span>
              <div style={{ flex: 1, minWidth: 0 }}><div className="list-title">{c.title}</div></div>
              {c.finishedAt && <span className="muted small">lu le {shortDate(c.finishedAt)}</span>}
              <span className="status-dot small" style={{ ["--dot" as string]: STATUS_DOT[c.status] }}>{BOOK_STATUS_LABELS[c.status]}</span>
            </Link>
          ))}
        </section>
        <div style={{ display: "flex", flexDirection: "column", gap: 20 }}>
          <section className="card"><div className="card-head"><h2>Objectif</h2></div>
            <AutoText value={book.objective} placeholder="Pourquoi ce livre, ce que vous voulez en retirer…" onSave={(v) => update({ objective: v || null })} />
          </section>
          <section className="card"><div className="card-head"><h2>Appréciation</h2></div>
            <AutoText value={book.appreciation} placeholder="Votre avis, au fil de la lecture…" onSave={(v) => update({ appreciation: v || null })} />
          </section>
          <button className="btn btn-sm btn-ghost" style={{ alignSelf: "flex-start" }} onClick={async () => {
            if (!window.confirm("Supprimer ce livre ? Les pages des chapitres iront à la corbeille.")) return;
            try { await learning.deleteBook(book.id); notifyChange("reading"); navigate("/anglais/lectures"); } catch (e) { toast(errorText(e)); }
          }}><Trash2 size={14} /> Supprimer le livre</button>
        </div>
      </div>
      {editing && <BookModal subjectId={book.subjectId} book={book} onClose={() => { setEditing(false); reloadBook(); }} />}
      {adding && (
        <PromptModal title="Nouveau chapitre" label="Titre du chapitre" initial={`Chapter ${chapters.length + 1}`} confirm="Créer" onClose={() => setAdding(false)}
          onSubmit={async (t) => { try { const c = await learning.createChapter(book.id, t); notifyChange("reading"); navigate(`/page/${c.pageId}`); } catch (e) { toast(errorText(e)); } }} />
      )}
    </div>
  );
}
