// Mises à jour automatiques : Atlas vérifie sur GitHub s'il existe une version plus récente.
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";

export type { Update };

export async function findUpdate(): Promise<Update | null> {
  try {
    return await check();
  } catch {
    return null; // hors ligne, ou pas encore de version publiée : on réessaiera plus tard
  }
}

export async function installUpdate(update: Update, onProgress?: (pct: number | null) => void) {
  let total = 0;
  let got = 0;
  await update.downloadAndInstall((e) => {
    if (e.event === "Started") { total = e.data.contentLength ?? 0; onProgress?.(total ? 0 : null); }
    if (e.event === "Progress") { got += e.data.chunkLength; onProgress?.(total ? Math.round((got / total) * 100) : null); }
  });
  await relaunch();
}
