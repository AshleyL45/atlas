// Apprentissages : matières, cours, séances, programme, flashcards, lectures.
import { invoke } from "@tauri-apps/api/core";

export interface Subject { id: string; name: string; icon: string | null; isLanguage: boolean; archivedAt: string | null }

export type CourseKind = "dossier" | "cours" | "fiche" | "vocabulaire" | "exercice";
export type CourseStatus = "a_apprendre" | "en_cours" | "a_revoir" | "acquis";
export interface Course {
  pageId: string; subjectId: string; parentId: string | null; title: string;
  kind: CourseKind; status: CourseStatus; lastReview: string | null; excerpt: string; updatedAt: string;
}

export type SessionKind = "apprentissage" | "consolidation" | "expression" | "revision" | "lecture" | "autre";
export type SessionStatus = "prevue" | "faite" | "annulee";
export const SESSION_TEXT_FIELDS = [
  "objective", "content", "notions", "exercises", "answers", "errors", "corrections", "strengths", "difficulties",
  "appreciation", "grade", "understanding", "toReview", "recommendations", "pronunciation",
] as const;
export type SessionTextField = (typeof SESSION_TEXT_FIELDS)[number];
export type Session = {
  id: string; subjectId: string; title: string; kind: SessionKind; status: SessionStatus;
  queuePos: number | null; date: string | null; durationMin: number | null;
  createdBy: string; createdAt: string; updatedAt: string; doneAt: string | null;
} & Record<SessionTextField, string | null>;
export type SessionPatch = Partial<{ title: string; kind: SessionKind; status: SessionStatus; date: string | null; durationMin: number | null }>
  & Partial<Record<SessionTextField, string | null>>;

export type ProposalStatus = "en_attente" | "prevue" | "integree" | "ecartee";
export interface Proposal { id: string; text: string; status: ProposalStatus; response: string | null; sessionId: string | null; createdAt: string }
export interface ErrorEntry { id: string; notion: string; wrong: string; correct: string; explanation: string | null; count: number; lastSeen: string; resolvedAt: string | null }
export interface NoteItem { id: string; kind: string | null; text: string; doneAt: string | null; createdAt: string }
export interface ReviewNotion { id: string; notion: string; createdAt: string }
export interface Assessment { id: string; skill: string; level: string; justification: string; assessedBy: string; date: string; sessionId: string | null }
export interface LearningContext {
  subject: Subject; today: string; charter: string; rhythmPerWeek: number;
  notepad: NoteItem[]; proposals: Proposal[]; nextSessions: Session[]; recentSessions: Session[];
  errors: ErrorEntry[]; reviewNotions: ReviewNotion[]; levels: Assessment[]; untestedSkills: string[];
  courses: Course[]; currentReading: string | null;
}

export interface Deck { id: string; subjectId: string | null; name: string; sourcePageId: string | null; total: number; due: number; learned: number }
export interface Card { id: string; deckId: string; front: string; back: string; example: string | null; origin: string; reps: number; interval: number; due: string | null; lastReview: string | null }
export interface SyncReport { deckId: string; added: number; updated: number; removed: number; total: number }

export interface Book {
  id: string; subjectId: string | null; title: string; author: string | null; level: string | null; genre: string | null;
  coverMedia: string | null; status: "a_lire" | "en_cours" | "termine"; chaptersTotal: number | null;
  objective: string | null; appreciation: string | null; chaptersDone: number; chaptersCount: number;
}
export type BookInput = Partial<Omit<Book, "id" | "subjectId" | "chaptersDone" | "chaptersCount">>;
export interface Chapter { pageId: string; bookId: string; number: number; title: string; status: "a_lire" | "en_cours" | "termine"; finishedAt: string | null }

export const learning = {
  subjects: (includeArchived = false) => invoke<Subject[]>("subjects_list", { includeArchived }),
  english: () => invoke<Subject>("subject_english"),
  createSubject: (name: string, icon: string | null = null) => invoke<Subject>("subject_create", { name, icon }),
  updateSubject: (id: string, name?: string, archived?: boolean) => invoke<void>("subject_update", { id, name, archived }),

  courses: (subjectId: string) => invoke<Course[]>("courses_list", { subjectId }),
  course: (pageId: string) => invoke<Course>("course_get", { pageId }),
  createCourse: (course: { subjectId: string; title: string; kind?: CourseKind; parentId?: string | null }) => invoke<Course>("course_create", { course }),
  updateCourse: (pageId: string, patch: { kind?: CourseKind; status?: CourseStatus; lastReview?: string | null; subjectId?: string }) =>
    invoke<Course>("course_update", { pageId, patch }),

  sessions: (subjectId: string, status?: SessionStatus) => invoke<Session[]>("sessions_list", { subjectId, status }),
  session: (id: string) => invoke<Session>("session_get", { id }),
  createSession: (subjectId: string, patch: SessionPatch) => invoke<Session>("session_create", { subjectId, patch }),
  updateSession: (id: string, patch: SessionPatch) => invoke<Session>("session_update", { id, patch }),
  deleteSession: (id: string) => invoke<void>("session_delete", { id }),
  reorder: (ids: string[]) => invoke<void>("sessions_reorder", { ids }),
  sessionCourses: (id: string) => invoke<Course[]>("session_courses", { id }),
  linkCourse: (id: string, pageId: string) => invoke<void>("session_link_course", { id, pageId }),

  proposals: (subjectId: string) => invoke<Proposal[]>("proposals_list", { subjectId }),
  addProposal: (subjectId: string, text: string) => invoke<Proposal>("proposal_add", { subjectId, text }),
  setProposal: (id: string, status: ProposalStatus) => invoke<void>("proposal_update", { id, status }),
  deleteProposal: (id: string) => invoke<void>("proposal_delete", { id }),

  errors: (subjectId: string, includeResolved = false) => invoke<ErrorEntry[]>("errors_list", { subjectId, includeResolved }),
  addError: (subjectId: string, notion: string, wrong: string, correct: string, explanation: string | null) =>
    invoke<ErrorEntry>("error_add", { subjectId, notion, wrong, correct, explanation }),
  resolveError: (id: string, resolved: boolean) => invoke<void>("error_resolve", { id, resolved }),

  notepad: (subjectId: string, includeDone = false) => invoke<NoteItem[]>("notepad_list", { subjectId, includeDone }),
  addNote: (subjectId: string, text: string, kind: string | null = null) => invoke<NoteItem>("notepad_add", { subjectId, text, kind }),
  updateNote: (id: string, patch: { text?: string; done?: boolean }) => invoke<void>("notepad_update", { id, ...patch }),
  deleteNote: (id: string) => invoke<void>("notepad_delete", { id }),

  reviewNotions: (subjectId: string) => invoke<ReviewNotion[]>("review_notions", { subjectId }),
  addReviewNotion: (subjectId: string, notion: string) => invoke<void>("review_notion_add", { subjectId, notion }),
  reviewNotionDone: (id: string) => invoke<void>("review_notion_done", { id }),

  assessments: (subjectId: string) => invoke<Assessment[]>("assessments_list", { subjectId }),
  addAssessment: (subjectId: string, skill: string, level: string, justification: string, date: string | null) =>
    invoke<Assessment>("assessment_add", { subjectId, skill, level, justification, date }),

  context: (subjectId: string) => invoke<LearningContext>("learning_context", { subjectId }),
  charter: () => invoke<string>("charter_get"),

  decks: (subjectId?: string) => invoke<Deck[]>("decks_list", { subjectId }),
  createDeck: (name: string, subjectId?: string) => invoke<Deck>("deck_create", { name, subjectId }),
  renameDeck: (id: string, name: string) => invoke<void>("deck_rename", { id, name }),
  deleteDeck: (id: string) => invoke<void>("deck_delete", { id }),
  deckForPage: (pageId: string) => invoke<Deck | null>("deck_for_page", { pageId }),
  syncDeck: (pageId: string, subjectId?: string) => invoke<SyncReport>("deck_sync", { pageId, subjectId }),
  cards: (deckId: string) => invoke<Card[]>("cards_of_deck", { deckId }),
  addCard: (deckId: string, front: string, back: string, example: string | null) => invoke<Card>("card_add", { deckId, front, back, example }),
  editCard: (id: string, front: string, back: string, example: string | null) => invoke<void>("card_edit", { id, front, back, example }),
  deleteCard: (id: string) => invoke<void>("card_delete", { id }),
  dueCards: (deckId?: string, limit = 50) => invoke<Card[]>("cards_due", { deckId, limit }),
  dueCount: () => invoke<number>("cards_due_count"),
  review: (id: string, knew: boolean) => invoke<Card>("card_review", { id, knew }),

  books: () => invoke<Book[]>("books_list"),
  book: (id: string) => invoke<Book>("book_get", { id }),
  createBook: (subjectId: string | null, input: BookInput) => invoke<Book>("book_create", { subjectId, input }),
  updateBook: (id: string, input: BookInput) => invoke<Book>("book_update", { id, input }),
  deleteBook: (id: string) => invoke<void>("book_delete", { id }),
  chapters: (bookId: string) => invoke<Chapter[]>("chapters_list", { bookId }),
  createChapter: (bookId: string, title: string) => invoke<Chapter>("chapter_create", { bookId, title }),
  chapterForPage: (pageId: string) => invoke<Chapter | null>("chapter_for_page", { pageId }),
  setChapterStatus: (pageId: string, status: Chapter["status"]) => invoke<void>("chapter_status", { pageId, status }),
};

// ---------------------------------------------------------------- Libellés

export const COURSE_KIND_LABELS: Record<CourseKind, string> = { dossier: "Dossier", cours: "Cours", fiche: "Fiche", vocabulaire: "Vocabulaire", exercice: "Exercice" };
export const COURSE_STATUS_LABELS: Record<CourseStatus, string> = { a_apprendre: "À apprendre", en_cours: "En cours", a_revoir: "À revoir", acquis: "Acquis" };
export const SESSION_KIND_LABELS: Record<SessionKind, string> = {
  apprentissage: "Apprentissage", consolidation: "Consolidation", expression: "Expression", revision: "Révision", lecture: "Lecture", autre: "Autre",
};
export const SESSION_STATUS_LABELS: Record<SessionStatus, string> = { prevue: "Prévue", faite: "Faite", annulee: "Annulée" };
export const PROPOSAL_STATUS_LABELS: Record<ProposalStatus, string> = { en_attente: "En attente", prevue: "Prévue", integree: "Intégrée", ecartee: "Mise de côté" };
export const BOOK_STATUS_LABELS: Record<Book["status"], string> = { a_lire: "À lire", en_cours: "En cours", termine: "Terminé" };
export const LEVELS = ["A1", "A2", "B1", "B2", "C1", "C2"] as const;
export const SKILLS: [string, string][] = [
  ["comprehension_ecrite", "Compréhension écrite"],
  ["comprehension_orale", "Compréhension orale"],
  ["expression_ecrite", "Expression écrite"],
  ["expression_orale", "Expression orale"],
  ["grammaire", "Grammaire"],
  ["vocabulaire", "Vocabulaire"],
  ["fluidite", "Fluidité"],
  ["construction", "Construction des phrases"],
];
export const skillLabel = (k: string) => SKILLS.find(([s]) => s === k)?.[1] ?? k;

export const SESSION_FIELD_LABELS: Record<SessionTextField, string> = {
  objective: "Objectif",
  content: "Déroulé",
  notions: "Notions abordées",
  exercises: "Exercices",
  answers: "Mes réponses",
  errors: "Erreurs",
  corrections: "Corrections",
  strengths: "Points forts",
  difficulties: "Difficultés",
  appreciation: "Appréciation",
  grade: "Note indicative",
  understanding: "Compréhension",
  toReview: "À revoir",
  recommendations: "Recommandations",
  pronunciation: "Prononciation",
};

export function actorLabel(a: string) {
  return a === "user" ? "vous" : a.startsWith("ai:") ? a.slice(3).replace(/^./, (c) => c.toUpperCase()) : "Atlas";
}

/** Dates indicatives : les séances prévues réparties selon le rythme, à partir d'aujourd'hui. */
export function indicativeDates(count: number, perWeek: number, from = new Date()): Date[] {
  const gap = Math.max(1, Math.round(7 / Math.max(1, perWeek)));
  const out: Date[] = [];
  const d = new Date(from.getFullYear(), from.getMonth(), from.getDate());
  for (let i = 0; i < count; i++) {
    out.push(new Date(d));
    d.setDate(d.getDate() + gap);
  }
  return out;
}

/** Texte à coller dans une conversation avec une IA pour préparer la séance. */
export function contextAsText(c: LearningContext): string {
  const lines: string[] = [];
  const s = (t: string | null | undefined) => (t ?? "").trim();
  lines.push(`# Préparer ma séance de ${c.subject.name.toLowerCase()} (${c.today})`);
  lines.push("", "## Charte pédagogique", c.charter);
  lines.push("", `Rythme souhaité : ${c.rhythmPerWeek} séance${c.rhythmPerWeek > 1 ? "s" : ""} par semaine.`);
  if (c.notepad.length) { lines.push("", "## Mon bloc-notes"); c.notepad.forEach((n) => lines.push(`- ${n.text}`)); }
  const pend = c.proposals.filter((p) => p.status === "en_attente" || p.status === "prevue");
  if (pend.length) { lines.push("", "## Mes propositions"); pend.forEach((p) => lines.push(`- ${p.text}`)); }
  if (c.nextSessions.length) {
    lines.push("", "## Programme (dans l'ordre)");
    c.nextSessions.forEach((x, i) => lines.push(`${i + 1}. ${x.title} (${SESSION_KIND_LABELS[x.kind]})${s(x.objective) ? ` : ${s(x.objective)}` : ""}`));
  }
  if (c.recentSessions.length) {
    lines.push("", "## Dernières séances");
    c.recentSessions.forEach((x) => {
      lines.push(`### ${x.date ?? ""} ${x.title}`);
      (["appreciation", "strengths", "difficulties", "toReview", "recommendations"] as const).forEach((k) => {
        if (s(x[k])) lines.push(`${SESSION_FIELD_LABELS[k]} : ${s(x[k])}`);
      });
    });
  }
  if (c.errors.length) {
    lines.push("", "## Journal d'erreurs");
    c.errors.forEach((e) => lines.push(`- ${e.notion} : « ${e.wrong} » → « ${e.correct} »${e.count > 1 ? ` (${e.count} fois)` : ""}`));
  }
  if (c.reviewNotions.length) { lines.push("", "## Notions à revoir"); c.reviewNotions.forEach((n) => lines.push(`- ${n.notion}`)); }
  if (c.levels.length) {
    lines.push("", "## Niveau actuel (CECRL)");
    c.levels.forEach((l) => lines.push(`- ${skillLabel(l.skill)} : ${l.level} (${l.date}) ${l.justification}`));
  }
  if (c.untestedSkills.length) lines.push("", `Compétences pas encore évaluées : ${c.untestedSkills.map(skillLabel).join(", ")}.`);
  if (c.currentReading) lines.push("", `Lecture en cours : ${c.currentReading}.`);
  lines.push("", "Merci de proposer l'objectif de la séance en tenant compte de tout cela, puis de commencer.");
  return lines.join("\n");
}
