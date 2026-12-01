const rtf = new Intl.RelativeTimeFormat("fr", { numeric: "auto" });
const dayFmt = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short" });
const fullFmt = new Intl.DateTimeFormat("fr-FR", { weekday: "long", day: "numeric", month: "long" });
const dateTimeFmt = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });

/** « il y a 3 minutes », « hier », « 12 nov. » */
export function relativeDate(iso: string): string {
  const d = new Date(iso);
  const diff = (d.getTime() - Date.now()) / 1000;
  const abs = Math.abs(diff);
  if (abs < 45) return "à l’instant";
  if (abs < 3600) return rtf.format(Math.round(diff / 60), "minute");
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), "hour");
  if (abs < 86400 * 6) return rtf.format(Math.round(diff / 86400), "day");
  return dayFmt.format(d);
}

export function todayLabel(): string {
  const d = new Date();
  let s = fullFmt.format(d);
  if (d.getDate() === 1) s = s.replace(/ 1 /, " 1er ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Nom de sauvegarde « atlas_auto_2026-12-01_06-49-12.db » → « 1 déc. à 06:49 ». */
export function backupLabel(fileName: string): string {
  const m = fileName.match(/(\d{4})-(\d{2})-(\d{2})_(\d{2})-(\d{2})/);
  if (!m) return fileName;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return `${dayFmt.format(d)} à ${m[4]}:${m[5]}`;
}

export function dateTime(iso: string): string {
  return dateTimeFmt.format(new Date(iso));
}

export function bytes(n: number): string {
  if (n < 1024) return `${n} o`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} Ko`;
  return `${(n / 1024 / 1024).toFixed(1)} Mo`;
}

export function greeting(): string {
  const h = new Date().getHours();
  if (h < 5) return "Bonne nuit";
  if (h < 18) return "Bonjour";
  return "Bonsoir";
}
