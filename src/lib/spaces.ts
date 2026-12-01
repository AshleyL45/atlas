import {
  Bot, BookOpen, CalendarDays, GraduationCap, House, Languages, Lightbulb, NotebookPen, Settings, StickyNote, Sun,
  type LucideIcon,
} from "lucide-react";

export interface SpaceDef {
  path: string;
  label: string;
  icon: LucideIcon;
  group: "vie" | "connaissances" | "apprentissage";
  /** Phase de développement où l'espace devient complet. */
  phase: number;
  description: string;
  upcoming?: string[];
}

export const SPACES: SpaceDef[] = [
  { path: "/", label: "Accueil", icon: House, group: "vie", phase: 2, description: "Votre tableau de bord." },
  {
    path: "/quotidien", label: "Mon quotidien", icon: Sun, group: "vie", phase: 2,
    description: "Vos actions du jour, votre petit mot et l’historique de vos journées.",
    upcoming: ["Actions du jour personnalisables et récurrentes", "Petit mot personnel, privé", "Statistiques douces et facultatives"],
  },
  {
    path: "/calendrier", label: "Calendrier", icon: CalendarDays, group: "vie", phase: 2,
    description: "Vos rendez-vous, séances prévues et activités réalisées.",
    upcoming: ["Vues jour, semaine et mois", "Rendez-vous avec rappels Windows", "Activités cochées affichées automatiquement"],
  },
  {
    path: "/pense-bete", label: "Pense-bête", icon: StickyNote, group: "vie", phase: 2,
    description: "Tout ce qui vous passe par la tête, noté en une seconde.",
    upcoming: ["Capture instantanée, sans formulaire", "Déplacement vers un autre espace", "Raccourci clavier global"],
  },
  {
    path: "/culture", label: "Carnet de culture", icon: BookOpen, group: "connaissances", phase: 3,
    description: "Votre encyclopédie personnelle : panoramas, dossiers et focus reliés entre eux.",
    upcoming: ["Galerie de cartes illustrées", "Domaines, formats et statuts", "Frise chronologique", "Liens et liens retour"],
  },
  {
    path: "/themes", label: "Banque de thèmes", icon: Lightbulb, group: "connaissances", phase: 3,
    description: "Votre réserve de curiosité : les sujets à explorer un jour.",
    upcoming: ["Environ 400 sujets importés de Notion", "Sujet au hasard", "« Explorer ce sujet » → fiche"],
  },
  { path: "/notes", label: "Notes personnelles", icon: NotebookPen, group: "connaissances", phase: 1, description: "Vos notes libres." },
  {
    path: "/apprentissages", label: "Mes apprentissages", icon: GraduationCap, group: "apprentissage", phase: 4,
    description: "Vos matières et formations, organisées en chapitres et cours.",
    upcoming: ["Matières ajoutées sans toucher au code", "Dossiers, chapitres, sous-chapitres", "Séances et suivi des acquis"],
  },
  {
    path: "/anglais", label: "Anglais", icon: Languages, group: "apprentissage", phase: 4,
    description: "Séances, programme, cours, flashcards et lectures.",
    upcoming: ["Programme flexible et vos propositions", "Flashcards et révisions espacées", "Lectures par chapitre", "Connexion avec Claude (phase 5)"],
  },
];

export const SETTINGS_SPACE = { path: "/parametres", label: "Paramètres", icon: Settings };
export const AI_SPACE = { path: "/ia", label: "Journal de l’IA", icon: Bot };

export const GROUP_LABELS: Record<SpaceDef["group"], string> = {
  vie: "",
  connaissances: "Connaissances",
  apprentissage: "Apprentissage",
};

export function spaceLabel(space: string): string {
  const map: Record<string, string> = { notes: "Notes personnelles", journal: "Mon quotidien", culture: "Carnet de culture", anglais: "Anglais", cours: "Cours et fiches", lecture: "Lectures" };
  return map[space] ?? space;
}

export function spacePath(space: string): string {
  if (space === "notes") return "/notes";
  if (space === "journal") return "/quotidien";
  if (space === "cours") return "/anglais/cours";
  if (space === "lecture") return "/anglais/lectures";
  return `/${space}`;
}
