// Accès aux données : chaque fonction appelle une commande Rust (atlas-core).
import { invoke } from "@tauri-apps/api/core";

export type JSONContent = { type?: string; content?: JSONContent[]; [k: string]: unknown };

export interface Page {
  id: string;
  space: string;
  parentId: string | null;
  title: string;
  icon: string | null;
  coverMedia: string | null;
  content: JSONContent;
  createdAt: string;
  updatedAt: string;
  deletedAt: string | null;
}

export interface PageSummary {
  id: string;
  space: string;
  title: string;
  icon: string | null;
  coverMedia: string | null;
  excerpt: string;
  updatedAt: string;
}

export interface SearchHit {
  id: string;
  space: string;
  title: string;
  snippet: string;
  updatedAt: string;
}

export interface PageVersion {
  id: string;
  title: string;
  actor: string;
  createdAt: string;
}

export interface Media {
  id: string;
  fileName: string;
  originalName: string | null;
  mime: string;
  size: number;
}

export interface BackupInfo {
  fileName: string;
  path: string;
  size: number;
  automatic: boolean;
}

export interface ExportInfo { path: string; fileName: string; pages: number; medias: number; size: number }

export interface AppInfo {
  version: string;
  dataDir: string;
}

export interface PagePatch {
  title?: string;
  icon?: string | null;
  coverMedia?: string | null;
  content?: JSONContent;
  contentText?: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  openDataDir: () => invoke<void>("open_data_dir"),

  settings: () => invoke<Record<string, unknown>>("settings_get"),
  setSetting: (key: string, value: unknown) => invoke<void>("settings_set", { key, value }),

  listPages: (space: string, includeDeleted = false) => invoke<PageSummary[]>("pages_list", { space, includeDeleted }),
  recentPages: (limit = 8) => invoke<PageSummary[]>("pages_recent", { limit }),
  getPage: (id: string) => invoke<Page>("page_get", { id }),
  createPage: (page: { space: string; title?: string; parentId?: string; content?: JSONContent; contentText?: string }) =>
    invoke<Page>("page_create", { page }),
  updatePage: (id: string, patch: PagePatch) => invoke<Page>("page_update", { id, patch }),
  trashPage: (id: string) => invoke<void>("page_trash", { id }),
  restorePage: (id: string) => invoke<void>("page_restore", { id }),
  deletePageForever: (id: string) => invoke<void>("page_delete_forever", { id }),
  search: (query: string, limit = 20) => invoke<SearchHit[]>("pages_search", { query, limit }),
  versions: (id: string) => invoke<PageVersion[]>("page_versions", { id }),
  restoreVersion: (versionId: string) => invoke<Page>("page_restore_version", { versionId }),

  saveMedia: async (file: File): Promise<Media> => {
    const bytes = new Uint8Array(await file.arrayBuffer());
    return invoke<Media>("media_save", bytes, { headers: { "x-file-name": encodeURIComponent(file.name || "image.png") } });
  },

  backupNow: () => invoke<BackupInfo>("backup_now"),
  backups: () => invoke<BackupInfo[]>("backups_list"),
  restoreBackup: (fileName: string) => invoke<BackupInfo>("backup_restore", { fileName }),
  exportAll: () => invoke<ExportInfo>("export_all"),
  exportPage: (id: string) => invoke<ExportInfo>("export_page", { id }),
  reveal: (path: string) => invoke<void>("reveal_path", { path }),
  openMedia: (fileName: string) => invoke<void>("media_open", { fileName }),
};

/** Le message d'erreur lisible renvoyé par Rust. */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : "Une erreur est survenue.";
}

// ---------------------------------------------------------------- Quotidien

export type Schedule =
  | { type: "daily" }
  | { type: "weekdays"; days: number[] }
  | { type: "once"; date: string };

export interface Habit {
  id: string;
  name: string;
  icon: string | null;
  schedule: Schedule;
  sortKey: number;
  archivedAt: string | null;
}

export interface DayNote {
  date: string;
  text: string;
  mood: string | null;
  pageId: string | null;
}

export interface DayView {
  date: string;
  habits: { habit: Habit; done: boolean }[];
  note: DayNote;
}

export interface DoneEntry {
  date: string;
  habitId: string;
  name: string;
  icon: string | null;
}

export interface Stats {
  from: string;
  to: string;
  weeks: string[];
  activeDays: number;
  habits: { habitId: string; name: string; icon: string | null; doneDays: number; weekly: number[] }[];
}

export type InboxKind = "achat" | "video" | "idee" | "question" | "tache" | "sujet" | "info";

export interface InboxItem {
  id: string;
  text: string;
  kind: InboxKind | null;
  doneAt: string | null;
  movedTo: string | null;
  createdAt: string;
}

export type EventKind = "rdv" | "seance" | "autre";
export type Recurrence = "weekly" | "monthly" | "yearly";

export interface CalEvent {
  id: string;
  title: string;
  start: string;
  end: string | null;
  allDay: boolean;
  kind: EventKind;
  location: string | null;
  notes: string | null;
  reminderMinutes: number | null;
  recurrence: Recurrence | null;
}

export interface Occurrence {
  event: CalEvent;
  start: string;
  end: string | null;
}

export type EventInput = Omit<CalEvent, "id">;

export const daily = {
  habits: (includeArchived = false) => invoke<Habit[]>("habits_list", { includeArchived }),
  createHabit: (name: string, icon: string | null, schedule: Schedule) => invoke<Habit>("habit_create", { name, icon, schedule }),
  updateHabit: (
    id: string,
    patch: { name?: string; icon?: string | null; schedule?: Schedule; sortKey?: number; archived?: boolean },
  ) => invoke<Habit>("habit_update", { id, patch }),
  day: (date: string) => invoke<DayView>("day_view", { date }),
  setDone: (habitId: string, date: string, done: boolean) => invoke<void>("habit_set_done", { habitId, date, done }),
  doneEntries: (from: string, to: string) => invoke<DoneEntry[]>("done_entries", { from, to }),
  setNote: (date: string, text: string, mood: string | null = null) => invoke<DayNote>("day_note_set", { date, text, mood }),
  notePage: (date: string) => invoke<string>("day_note_page", { date }),
  stats: (from: string, to: string) => invoke<Stats>("stats", { from, to }),
};

export const inbox = {
  list: (includeDone = false) => invoke<InboxItem[]>("inbox_list", { includeDone }),
  add: (text: string, kind: InboxKind | null = null) => invoke<InboxItem>("inbox_add", { text, kind }),
  update: (id: string, patch: { text?: string; kind?: InboxKind | null; done?: boolean }) => invoke<InboxItem>("inbox_update", { id, patch }),
  remove: (id: string) => invoke<void>("inbox_delete", { id }),
  move: (id: string, space: string) => invoke<string>("inbox_move", { id, space }),
};

export const agenda = {
  between: (from: string, to: string) => invoke<Occurrence[]>("events_between", { from, to }),
  upcoming: (limit = 5) => invoke<Occurrence[]>("events_upcoming", { limit }),
  create: (input: EventInput) => invoke<CalEvent>("event_create", { input }),
  update: (id: string, input: EventInput) => invoke<CalEvent>("event_update", { id, input }),
  remove: (id: string) => invoke<void>("event_delete", { id }),
};

// ---------------------------------------------------------------- Carnet de culture

export type CardFormat = "panorama" | "dossier" | "focus";

export interface Domain {
  id: string;
  name: string;
  parentId: string | null;
  sortKey: number;
}

export type StatusTone = "neutral" | "accent" | "good" | "warm";

export interface Status {
  id: string;
  name: string;
  tone: StatusTone;
  done: boolean;
  sortKey: number;
}

export interface CultureCard {
  pageId: string;
  title: string;
  coverMedia: string | null;
  excerpt: string;
  domainId: string | null;
  format: CardFormat;
  statusId: string | null;
  date: string | null;
  periodStart: number | null;
  periodEnd: number | null;
  periodLabel: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface CardPatch {
  domainId?: string | null;
  format?: CardFormat;
  statusId?: string | null;
  date?: string | null;
  periodStart?: number | null;
  periodEnd?: number | null;
  periodLabel?: string | null;
}

export const culture = {
  domains: () => invoke<Domain[]>("domains_list"),
  createDomain: (name: string, parentId: string | null = null) => invoke<Domain>("domain_create", { name, parentId }),
  renameDomain: (id: string, name: string) => invoke<void>("domain_rename", { id, name }),
  deleteDomain: (id: string) => invoke<void>("domain_delete", { id }),
  statuses: () => invoke<Status[]>("statuses_list"),
  createStatus: (name: string, tone: StatusTone) => invoke<Status>("status_create", { name, tone }),
  updateStatus: (id: string, name: string, tone: StatusTone) => invoke<void>("status_update", { id, name, tone }),
  deleteStatus: (id: string) => invoke<void>("status_delete", { id }),
  cards: () => invoke<CultureCard[]>("cards_list"),
  card: (pageId: string) => invoke<CultureCard>("card_get", { pageId }),
  createCard: (card: { title: string; domainId?: string | null; format?: CardFormat; statusId?: string | null; date?: string | null; content?: JSONContent; contentText?: string; template?: boolean }) =>
    invoke<CultureCard>("card_create", { card }),
  updateCard: (pageId: string, patch: CardPatch) => invoke<CultureCard>("card_update", { pageId, patch }),
  relate: (a: string, b: string) => invoke<void>("pages_relate", { a, b }),
  unrelate: (a: string, b: string) => invoke<void>("pages_unrelate", { a, b }),
  related: (id: string) => invoke<PageSummary[]>("pages_related", { id }),
  backlinks: (id: string) => invoke<PageSummary[]>("pages_backlinks", { id }),
  findPages: (query: string, limit = 8) => invoke<PageSummary[]>("pages_find", { query, limit }),
  duplicate: (id: string) => invoke<string>("page_duplicate", { id }),
};

// ---------------------------------------------------------------- Banque de thèmes

export interface ThemeCategory {
  id: string;
  name: string;
  emoji: string | null;
  sortKey: number;
  count: number;
}

export interface Theme {
  id: string;
  title: string;
  categoryId: string | null;
  format: CardFormat | null;
  description: string | null;
  notes: string | null;
  pageId: string | null;
  exploredAt: string | null;
  createdAt: string;
}

export interface ImportReport {
  categoriesFound: number;
  categoriesCreated: number;
  themesFound: number;
  themesCreated: number;
  duplicates: number;
  skipped: string[];
  looksLikeBank: boolean;
}

export const themes = {
  categories: () => invoke<ThemeCategory[]>("theme_categories"),
  createCategory: (name: string, emoji: string | null = null) => invoke<ThemeCategory>("theme_category_create", { name, emoji }),
  updateCategory: (id: string, name: string, emoji: string | null) => invoke<void>("theme_category_update", { id, name, emoji }),
  deleteCategory: (id: string) => invoke<void>("theme_category_delete", { id }),
  deleteCategoryWithThemes: (id: string) => invoke<number>("theme_category_delete_all", { id }),
  list: () => invoke<Theme[]>("themes_list"),
  add: (title: string, categoryId: string | null, format: CardFormat | null) => invoke<Theme>("theme_add", { title, categoryId, format }),
  update: (id: string, patch: { title?: string; categoryId?: string | null; format?: CardFormat | null; description?: string | null; notes?: string | null }) =>
    invoke<Theme>("theme_update", { id, patch }),
  remove: (id: string) => invoke<void>("theme_delete", { id }),
  random: (categoryId: string | null) => invoke<Theme | null>("theme_random", { categoryId, seed: Math.floor(Math.random() * 2 ** 52) }),
  explore: (id: string, options: { domainId: string | null; format: CardFormat | null; template: boolean }) =>
    invoke<string>("theme_explore", { id, options }),
  importBank: (markdown: string, dryRun: boolean) => invoke<ImportReport>("themes_import", { markdown, dryRun }),
  search: (query: string, limit = 8) => invoke<Theme[]>("themes_search", { query, limit }),
};
