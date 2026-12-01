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
};

/** Le message d'erreur lisible renvoyé par Rust. */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : "Une erreur est survenue.";
}
