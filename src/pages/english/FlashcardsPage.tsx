// Flashcards : paquets, révision espacée, gestion des cartes et quiz.
import { ArrowLeftRight, ChevronLeft, FileText, Layers, ListChecks, Pencil, Plus, RefreshCw, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { Modal, PromptModal } from "../../components/culture/shared";
import { RemoveBtn, shortDate, useEnglish, useLoad } from "../../components/learning/common";
import { useToast } from "../../components/Toast";
import { api, errorText } from "../../lib/api";
import { notifyChange } from "../../lib/bus";
import { learning, type Card, type Deck } from "../../lib/learning";

type Direction = "en-fr" | "fr-en" | "mixte";
const DIR_LABELS: Record<Direction, string> = { "en-fr": "Anglais → français", "fr-en": "Français → anglais", mixte: "Mélangé" };

function useDirection(): [Direction, (d: Direction) => void] {
  const [d, setD] = useState<Direction>("en-fr");
  useEffect(() => { api.settings().then((s) => { const v = s.flashcardDirection; if (v === "fr-en" || v === "mixte" || v === "en-fr") setD(v); }).catch(() => {}); }, []);
  return [d, (v) => { setD(v); void api.setSetting("flashcardDirection", v); }];
}

export function FlashcardsPage() {
  const en = useEnglish();
  const [decks] = useLoad<Deck[]>(() => learning.decks(), ["cards", "pages"]);
  const [creating, setCreating] = useState(false);
  const [dir, setDir] = useDirection();
  const navigate = useNavigate();
  const toast = useToast();
  if (!decks) return null;
  const totalDue = decks.reduce((n, d) => n + d.due, 0);

  return (
    <div>
      <section className="card card-soft review-banner">
        <div style={{ flex: 1 }}>
          <div style={{ fontSize: 17, fontWeight: 600 }}>{totalDue ? `${totalDue} carte${totalDue > 1 ? "s" : ""} à revoir aujourd’hui` : "Rien à revoir aujourd’hui"}</div>
          <div className="muted small" style={{ marginTop: 4 }}>Révision espacée : une carte bien connue revient de plus en plus tard. Pas de retard qui s’accumule, revenez quand vous voulez.</div>
        </div>
        <div className="segmented" aria-label="Sens des cartes">
          {(Object.keys(DIR_LABELS) as Direction[]).map((k) => <button key={k} type="button" aria-pressed={dir === k} onClick={() => setDir(k)}>{k === "mixte" ? "Mélangé" : k === "en-fr" ? "EN → FR" : "FR → EN"}</button>)}
        </div>
        <Link className="btn btn-primary" to="/anglais/flashcards/revision" aria-disabled={!totalDue} style={!totalDue ? { pointerEvents: "none", opacity: 0.5 } : undefined}><Layers size={15} /> Réviser</Link>
      </section>

      <div className="toolbar" style={{ margin: "22px 0 12px" }}>
        <h2 style={{ margin: 0, fontSize: 15 }}>Paquets</h2>
        <button className="btn btn-sm" onClick={() => setCreating(true)}><Plus size={15} /> Nouveau paquet</button>
      </div>
      {decks.length === 0 && <div className="empty"><h3>Aucun paquet</h3><p>Les paquets se créent tout seuls à partir des tableaux de vocabulaire de vos cours et chapitres. Vous pouvez aussi créer les vôtres.</p></div>}
      <div className="deck-grid">
        {decks.map((d) => (
          <div key={d.id} className="deck-card">
            <Link to={`/anglais/flashcards/${d.id}`} className="deck-name">{d.name}</Link>
            <div className="muted small">{d.total} carte{d.total > 1 ? "s" : ""} · {d.learned} apprise{d.learned > 1 ? "s" : ""}</div>
            <div className="progress"><span style={{ width: `${d.total ? Math.round((d.learned / d.total) * 100) : 0}%` }} /></div>
            <div style={{ display: "flex", gap: 6, marginTop: 4 }}>
              <button className="btn btn-sm" disabled={!d.due} onClick={() => navigate(`/anglais/flashcards/${d.id}/revision`)}><Layers size={14} /> {d.due ? `${d.due} à revoir` : "À jour"}</button>
              <button className="btn btn-sm btn-ghost" disabled={d.total < 4} title={d.total < 4 ? "Il faut au moins 4 cartes" : "Quiz à choix multiples"} onClick={() => navigate(`/anglais/flashcards/${d.id}/quiz`)}><ListChecks size={14} /> Quiz</button>
            </div>
          </div>
        ))}
      </div>
      {creating && (
        <PromptModal title="Nouveau paquet" label="Nom" confirm="Créer" onClose={() => setCreating(false)}
          onSubmit={async (name) => { try { const d = await learning.createDeck(name, en?.id); notifyChange("cards"); navigate(`/anglais/flashcards/${d.id}`); } catch (e) { toast(errorText(e)); } }} />
      )}
    </div>
  );
}

// ---------------------------------------------------------------- Un paquet

export function DeckPage() {
  const { deckId = "" } = useParams();
  const [decks] = useLoad<Deck[]>(() => learning.decks(), ["cards"]);
  const [cards, reload] = useLoad<Card[]>(() => learning.cards(deckId), ["cards"], [deckId]);
  const [editing, setEditing] = useState<Card | "new" | null>(null);
  const [renaming, setRenaming] = useState(false);
  const navigate = useNavigate();
  const toast = useToast();
  const deck = decks?.find((d) => d.id === deckId);
  if (!deck || !cards) return null;

  const sync = async () => {
    if (!deck.sourcePageId) return;
    try { const r = await learning.syncDeck(deck.sourcePageId); notifyChange("cards"); toast(`Paquet à jour : ${r.added} ajoutée${r.added > 1 ? "s" : ""}, ${r.updated} modifiée${r.updated > 1 ? "s" : ""}, ${r.removed} retirée${r.removed > 1 ? "s" : ""}.`); reload(); } catch (e) { toast(errorText(e)); }
  };

  return (
    <div>
      <Link to="/anglais/flashcards" className="card-link back-link"><ChevronLeft size={14} /> Flashcards</Link>
      <div className="toolbar" style={{ margin: "6px 0 14px" }}>
        <div>
          <h2 style={{ margin: 0, fontSize: 20, letterSpacing: "-0.01em" }}>{deck.name}</h2>
          <div className="muted small" style={{ marginTop: 4 }}>{deck.total} cartes · {deck.learned} apprises · {deck.due} à revoir</div>
        </div>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          {deck.sourcePageId && <Link className="btn btn-sm btn-ghost" to={`/page/${deck.sourcePageId}`}><FileText size={14} /> Page source</Link>}
          {deck.sourcePageId && <button className="btn btn-sm" onClick={sync}><RefreshCw size={14} /> Mettre à jour depuis la page</button>}
          <button className="btn btn-sm" onClick={() => setRenaming(true)}><Pencil size={14} /> Renommer</button>
          <button className="btn btn-sm" disabled={!deck.due} onClick={() => navigate(`/anglais/flashcards/${deck.id}/revision`)}><Layers size={14} /> Réviser</button>
          <button className="btn btn-sm" disabled={deck.total < 4} onClick={() => navigate(`/anglais/flashcards/${deck.id}/quiz`)}><ListChecks size={14} /> Quiz</button>
          <button className="btn btn-primary btn-sm" onClick={() => setEditing("new")}><Plus size={15} /> Ajouter une carte</button>
        </div>
      </div>
      {cards.length === 0 && <div className="empty"><h3>Paquet vide</h3><p>Ajoutez vos propres cartes : un mot ou une expression, sa traduction, et si vous voulez un exemple.</p></div>}
      {cards.length > 0 && (
        <table className="table cards-table">
          <thead><tr><th>Anglais</th><th>Français</th>{cards.some((c) => c.example) && <th>Exemple</th>}<th>Prochaine révision</th><th /></tr></thead>
          <tbody>
            {cards.map((c) => (
              <tr key={c.id} onDoubleClick={() => setEditing(c)}>
                <td><b>{c.front}</b>{c.origin === "manual" && <span className="pill" style={{ marginLeft: 6 }}>ajoutée</span>}</td>
                <td>{c.back}</td>
                {cards.some((x) => x.example) && <td className="muted">{c.example}</td>}
                <td className="muted small">{c.reps === 0 ? "Nouvelle" : shortDate(c.due)}</td>
                <td style={{ whiteSpace: "nowrap", textAlign: "right" }}>
                  <button className="icon-btn" aria-label="Modifier" title="Modifier" onClick={() => setEditing(c)}><Pencil size={14} /></button>
                  <RemoveBtn onClick={async () => { await learning.deleteCard(c.id); notifyChange("cards"); }} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {deck.sourcePageId && <p className="muted small" style={{ marginTop: 14 }}>Les cartes issues de la page suivent ses tableaux de vocabulaire. Vos cartes ajoutées à la main et votre progression sont conservées.</p>}
      <div style={{ marginTop: 26 }}>
        <button className="btn btn-sm btn-ghost" onClick={async () => {
          if (!window.confirm("Supprimer ce paquet et ses cartes ?")) return;
          try { await learning.deleteDeck(deck.id); notifyChange("cards"); navigate("/anglais/flashcards"); } catch (e) { toast(errorText(e)); }
        }}><Trash2 size={14} /> Supprimer le paquet</button>
      </div>
      {editing && <CardModal deckId={deck.id} card={editing === "new" ? null : editing} onClose={() => setEditing(null)} />}
      {renaming && <PromptModal title="Renommer le paquet" label="Nom" initial={deck.name} onClose={() => setRenaming(false)} onSubmit={async (n) => { await learning.renameDeck(deck.id, n); notifyChange("cards"); }} />}
    </div>
  );
}

function CardModal({ deckId, card, onClose }: { deckId: string; card: Card | null; onClose: () => void }) {
  const [f, setF] = useState({ front: card?.front ?? "", back: card?.back ?? "", example: card?.example ?? "" });
  const toast = useToast();
  const ok = async (again = false) => {
    if (!f.front.trim() || !f.back.trim()) return;
    try {
      if (card) await learning.editCard(card.id, f.front, f.back, f.example || null);
      else await learning.addCard(deckId, f.front, f.back, f.example || null);
      notifyChange("cards");
      if (again) setF({ front: "", back: "", example: "" }); else onClose();
    } catch (e) { toast(errorText(e)); }
  };
  return (
    <Modal title={card ? "Modifier la carte" : "Nouvelle carte"} onClose={onClose} width={480}
      footer={<><span /><div style={{ display: "flex", gap: 8 }}>
        {!card && <button className="btn" onClick={() => ok(true)}>Ajouter et continuer</button>}
        <button className="btn btn-primary" onClick={() => ok()}>{card ? "Enregistrer" : "Ajouter"}</button>
      </div></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void ok(!card); }}>
        <label className="field"><span>Anglais</span><input className="input" autoFocus value={f.front} onChange={(e) => setF({ ...f, front: e.target.value })} placeholder="to stumble upon" /></label>
        <label className="field"><span>Français</span><input className="input" value={f.back} onChange={(e) => setF({ ...f, back: e.target.value })} placeholder="tomber par hasard sur" /></label>
        <label className="field"><span>Exemple (facultatif)</span><input className="input" value={f.example} onChange={(e) => setF({ ...f, example: e.target.value })} placeholder="I stumbled upon an old letter." /></label>
        <button type="submit" hidden />
      </form>
    </Modal>
  );
}

// ---------------------------------------------------------------- Révision

function shuffle<T>(a: T[]): T[] {
  const x = [...a];
  for (let i = x.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [x[i], x[j]] = [x[j], x[i]]; }
  return x;
}

export function ReviewPage() {
  const { deckId } = useParams();
  const [dir, setDir] = useDirection();
  const [queue, setQueue] = useState<Card[] | null>(null);
  const [index, setIndex] = useState(0);
  const [flipped, setFlipped] = useState(false);
  const [stats, setStats] = useState({ knew: 0, again: 0 });
  const toast = useToast();

  useEffect(() => { learning.dueCards(deckId, 60).then((c) => setQueue(shuffle(c))).catch((e) => toast(errorText(e))); }, [deckId, toast]);
  const card = queue?.[index];
  const reverse = useMemo(() => {
    if (!card) return false;
    if (dir === "fr-en") return true;
    if (dir === "mixte") return (card.id.charCodeAt(0) + index) % 2 === 1;
    return false;
  }, [card, dir, index]);

  const answer = useCallback(async (knew: boolean) => {
    if (!card || !queue) return;
    try {
      await learning.review(card.id, knew);
      setStats((s) => ({ knew: s.knew + (knew ? 1 : 0), again: s.again + (knew ? 0 : 1) }));
      // Une carte ratée revient une fois en fin de séance.
      if (!knew && !queue.slice(index + 1).some((c) => c.id === card.id)) setQueue([...queue, card]);
      setIndex((i) => i + 1);
      setFlipped(false);
      notifyChange("cards");
    } catch (e) { toast(errorText(e)); }
  }, [card, queue, index, toast]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === "INPUT") return;
      if (e.key === " " || e.key === "Enter") { e.preventDefault(); setFlipped((f) => !f); }
      else if (flipped && (e.key === "1" || e.key === "ArrowLeft")) void answer(false);
      else if (flipped && (e.key === "2" || e.key === "ArrowRight")) void answer(true);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [flipped, answer]);

  if (!queue) return null;
  const back = deckId ? `/anglais/flashcards/${deckId}` : "/anglais/flashcards";

  if (!card) {
    return (
      <div className="review-wrap">
        <div className="empty" style={{ maxWidth: 520, margin: "20px auto" }}>
          <h3>{queue.length ? "Révision terminée" : "Rien à revoir"}</h3>
          <p>{queue.length ? `${stats.knew} réponse${stats.knew > 1 ? "s" : ""} sue${stats.knew > 1 ? "s" : ""}, ${stats.again} à retravailler. Chaque passage compte, à bientôt.` : "Toutes les cartes sont à jour. Revenez demain, ou ajoutez de nouveaux mots."}</p>
          <Link className="btn" to={back}>Retour</Link>
        </div>
      </div>
    );
  }

  const front = reverse ? card.back : card.front;
  const backText = reverse ? card.front : card.back;
  return (
    <div className="review-wrap">
      <div className="toolbar" style={{ marginBottom: 14 }}>
        <Link to={back} className="card-link back-link" style={{ margin: 0 }}><ChevronLeft size={14} /> Terminer</Link>
        <span className="muted small">{index + 1} / {queue.length}</span>
        <button className="btn btn-sm btn-ghost" onClick={() => setDir(dir === "en-fr" ? "fr-en" : dir === "fr-en" ? "mixte" : "en-fr")} title="Changer le sens"><ArrowLeftRight size={14} /> {DIR_LABELS[dir]}</button>
      </div>
      <button type="button" className={`flashcard${flipped ? " flipped" : ""}`} onClick={() => setFlipped(!flipped)} aria-label="Retourner la carte">
        <div className="fc-lang">{reverse ? "Français" : "Anglais"}</div>
        <div className="fc-front">{front}</div>
        {flipped && (
          <>
            <div className="fc-sep" />
            <div className="fc-back">{backText}</div>
            {card.example && <div className="fc-example">{card.example}</div>}
          </>
        )}
        {!flipped && <div className="muted small fc-hint">Cliquez ou appuyez sur Espace pour voir la réponse</div>}
      </button>
      {flipped && (
        <div className="review-actions">
          <button className="btn btn-lg" onClick={() => answer(false)}>Pas encore <span className="kbd">1</span></button>
          <button className="btn btn-primary btn-lg" onClick={() => answer(true)}>Je savais <span className="kbd">2</span></button>
        </div>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- Quiz

interface Question { card: Card; options: string[]; answer: string; reverse: boolean }

export function QuizPage() {
  const { deckId = "" } = useParams();
  const [dir] = useDirection();
  const [qs, setQs] = useState<Question[] | null>(null);
  const [i, setI] = useState(0);
  const [picked, setPicked] = useState<string | null>(null);
  const [score, setScore] = useState(0);
  const toast = useToast();

  const build = useCallback(() => {
    learning.cards(deckId).then((cards) => {
      const pool = shuffle(cards).slice(0, 10);
      setQs(pool.map((card, n) => {
        const reverse = dir === "fr-en" || (dir === "mixte" && n % 2 === 1);
        const answer = reverse ? card.front : card.back;
        const others = shuffle(cards.filter((c) => c.id !== card.id).map((c) => (reverse ? c.front : c.back)).filter((t) => t !== answer));
        return { card, reverse, answer, options: shuffle([answer, ...Array.from(new Set(others)).slice(0, 3)]) };
      }));
      setI(0); setPicked(null); setScore(0);
    }).catch((e) => toast(errorText(e)));
  }, [deckId, dir, toast]);
  useEffect(build, [build]);

  if (!qs) return null;
  const q = qs[i];
  const back = `/anglais/flashcards/${deckId}`;
  if (!q) {
    return (
      <div className="review-wrap">
        <div className="empty" style={{ maxWidth: 520, margin: "20px auto" }}>
          <h3>{score} / {qs.length}</h3>
          <p>{score === qs.length ? "Sans faute, bravo." : score >= qs.length / 2 ? "Beau travail. Les mots manqués reviendront naturellement en révision." : "C’est en se trompant qu’on retient : ces mots reviendront en révision."}</p>
          <div style={{ display: "flex", gap: 8 }}><button className="btn" onClick={build}>Recommencer</button><Link className="btn btn-primary" to={back}>Retour au paquet</Link></div>
        </div>
      </div>
    );
  }
  return (
    <div className="review-wrap">
      <div className="toolbar" style={{ marginBottom: 14 }}>
        <Link to={back} className="card-link back-link" style={{ margin: 0 }}><ChevronLeft size={14} /> Quitter</Link>
        <span className="muted small">Question {i + 1} / {qs.length} · {score} bonne{score > 1 ? "s" : ""} réponse{score > 1 ? "s" : ""}</span>
        <span />
      </div>
      <div className="flashcard" style={{ cursor: "default", minHeight: 150 }}>
        <div className="fc-lang">{q.reverse ? "Comment dit-on en anglais ?" : "Que signifie ?"}</div>
        <div className="fc-front">{q.reverse ? q.card.back : q.card.front}</div>
      </div>
      <div className="quiz-options">
        {q.options.map((o) => {
          const state = picked === null ? "" : o === q.answer ? " correct" : o === picked ? " wrong" : " dim";
          return (
            <button key={o} className={`quiz-option${state}`} disabled={picked !== null}
              onClick={() => { setPicked(o); if (o === q.answer) setScore((s) => s + 1); }}>{o}</button>
          );
        })}
      </div>
      {picked !== null && (
        <div style={{ textAlign: "center", marginTop: 16 }}>
          {q.card.example && <p className="muted" style={{ fontStyle: "italic" }}>{q.card.example}</p>}
          <button className="btn btn-primary" autoFocus onClick={() => { setI(i + 1); setPicked(null); }}>{i + 1 < qs.length ? "Question suivante" : "Voir le résultat"}</button>
        </div>
      )}
    </div>
  );
}
