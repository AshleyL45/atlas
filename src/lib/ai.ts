// IA : autorisations, journal des actions, compte rendu collé, connexion à Claude.
import { invoke } from "@tauri-apps/api/core";

export type Access = "aucun" | "lecture" | "ecriture";
export interface AiPermission { space: string; label: string; access: Access }
export interface AiAction {
  id: string; at: string; actor: string; tool: string; summary: string; details: string[]; undoable: boolean; undoneAt: string | null;
}
export interface ClaudeStatus { installed: boolean; connected: boolean; configPaths: string[]; manualConfig: string }

export const ai = {
  permissions: () => invoke<AiPermission[]>("ai_permissions"),
  setPermission: (space: string, access: Access) => invoke<void>("ai_set_permission", { space, access }),
  actions: (limit = 200) => invoke<AiAction[]>("ai_actions", { limit }),
  undo: (id: string) => invoke<AiAction>("ai_undo", { id }),
  previewReport: (text: string) => invoke<string[]>("ai_report_preview", { text }),
  importReport: (text: string) => invoke<AiAction>("ai_report_import", { text }),
  reportHelp: () => invoke<string>("ai_report_help"),
  claudeStatus: () => invoke<ClaudeStatus>("claude_status"),
  connectClaude: () => invoke<ClaudeStatus>("claude_connect"),
  disconnectClaude: () => invoke<ClaudeStatus>("claude_disconnect"),
};

export const ACCESS_LABELS: Record<Access, string> = { aucun: "Aucun accès", lecture: "Lecture", ecriture: "Lecture et écriture" };
