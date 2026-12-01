// Les pages stockent les images sous la forme « atlas-media:<fichier> ».
// À l'affichage, on les convertit en adresse servie par Atlas.

export const MEDIA_PREFIX = "atlas-media:";

const isWindows = navigator.userAgent.includes("Windows");

export function mediaUrl(fileName: string): string {
  const safe = encodeURIComponent(fileName);
  return isWindows ? `http://atlas.localhost/media/${safe}` : `atlas://localhost/media/${safe}`;
}

/** Valeur stockée → adresse affichable. */
export function resolveSrc(src: string | null | undefined): string | null {
  if (!src) return null;
  return src.startsWith(MEDIA_PREFIX) ? mediaUrl(src.slice(MEDIA_PREFIX.length)) : src;
}

/** Adresse affichée → valeur stockée (copier-coller interne). */
export function storeSrc(src: string | null | undefined): string | null {
  if (!src) return null;
  const m = src.match(/^(?:http:\/\/atlas\.localhost|atlas:\/\/localhost)\/media\/(.+)$/);
  return m ? MEDIA_PREFIX + decodeURIComponent(m[1]) : src;
}
