// Dates locales au format « AAAA-MM-JJ » (jamais en UTC, pour éviter les
// décalages de fuseau autour de minuit).

const pad = (n: number) => String(n).padStart(2, "0");

export function isoDate(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function today(): string {
  return isoDate(new Date());
}

export function parseDate(s: string): Date {
  const [y, m, d] = s.slice(0, 10).split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function addDays(s: string, n: number): string {
  const d = parseDate(s);
  d.setDate(d.getDate() + n);
  return isoDate(d);
}

export function addMonths(s: string, n: number): string {
  const d = parseDate(s);
  return isoDate(new Date(d.getFullYear(), d.getMonth() + n, 1));
}

/** Lundi de la semaine. */
export function startOfWeek(s: string): string {
  const d = parseDate(s);
  const shift = (d.getDay() + 6) % 7;
  d.setDate(d.getDate() - shift);
  return isoDate(d);
}

export function startOfMonth(s: string): string {
  const d = parseDate(s);
  return isoDate(new Date(d.getFullYear(), d.getMonth(), 1));
}

/** Les jours affichés dans une grille de mois (semaines complètes, lundi d'abord). */
export function monthGrid(s: string): string[] {
  const first = startOfMonth(s);
  const start = startOfWeek(first);
  const d = parseDate(first);
  const last = isoDate(new Date(d.getFullYear(), d.getMonth() + 1, 0));
  const end = addDays(startOfWeek(last), 6);
  const out: string[] = [];
  for (let x = start; x <= end; x = addDays(x, 1)) out.push(x);
  return out;
}

export function sameMonth(a: string, b: string): boolean {
  return a.slice(0, 7) === b.slice(0, 7);
}

/** Heure « 14:30 » d'une date-heure locale, ou "" pour une journée entière. */
export function timeOf(s: string): string {
  return s.length > 10 ? s.slice(11, 16) : "";
}

const fmt = {
  weekdayLong: new Intl.DateTimeFormat("fr-FR", { weekday: "long" }),
  weekdayShort: new Intl.DateTimeFormat("fr-FR", { weekday: "short" }),
  dayMonth: new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long" }),
  dayMonthShort: new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short" }),
  monthYear: new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" }),
  full: new Intl.DateTimeFormat("fr-FR", { weekday: "long", day: "numeric", month: "long", year: "numeric" }),
};

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const firstDay = (s: string, d: Date) => (d.getDate() === 1 ? s.replace(/(^|\s)1(\s)/, "$11er$2") : s);

export const fr = {
  weekday: (s: string) => cap(fmt.weekdayLong.format(parseDate(s))),
  weekdayShort: (s: string) => cap(fmt.weekdayShort.format(parseDate(s)).replace(".", "")),
  dayMonth: (s: string) => firstDay(fmt.dayMonth.format(parseDate(s)), parseDate(s)),
  dayMonthShort: (s: string) => fmt.dayMonthShort.format(parseDate(s)),
  monthYear: (s: string) => cap(fmt.monthYear.format(parseDate(s))),
  full: (s: string) => cap(firstDay(fmt.full.format(parseDate(s)), parseDate(s))),
  /** « Aujourd'hui », « Demain » ou « Jeu 3 déc. » (format court). */
  shortDay: (s: string) => {
    const t = today();
    if (s === t) return "Aujourd’hui";
    if (s === addDays(t, 1)) return "Demain";
    return `${cap(fmt.weekdayShort.format(parseDate(s)).replace(".", ""))} ${fmt.dayMonthShort.format(parseDate(s))}`;
  },
  /** « Aujourd'hui », « Hier », « Demain » ou « Mardi 3 décembre ». */
  relativeDay: (s: string) => {
    const t = today();
    if (s === t) return "Aujourd’hui";
    if (s === addDays(t, -1)) return "Hier";
    if (s === addDays(t, 1)) return "Demain";
    return `${cap(fmt.weekdayLong.format(parseDate(s)))} ${firstDay(fmt.dayMonth.format(parseDate(s)), parseDate(s))}`;
  },
};
