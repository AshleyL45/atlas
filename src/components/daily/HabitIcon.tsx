import {
  Activity, BookOpen, Brain, Check, Coffee, Droplets, Dumbbell, Footprints, Heart, Languages, Leaf, Moon, Music, PenLine,
  Sparkles, Sun, type LucideIcon,
} from "lucide-react";

export const HABIT_ICONS: Record<string, LucideIcon> = {
  check: Check,
  languages: Languages,
  footprints: Footprints,
  activity: Activity,
  dumbbell: Dumbbell,
  "book-open": BookOpen,
  brain: Brain,
  "pen-line": PenLine,
  music: Music,
  leaf: Leaf,
  droplets: Droplets,
  coffee: Coffee,
  moon: Moon,
  sun: Sun,
  heart: Heart,
  sparkles: Sparkles,
};

export function HabitIcon({ name, size = 16 }: { name: string | null; size?: number }) {
  const Icon = (name && HABIT_ICONS[name]) || Check;
  return <Icon size={size} strokeWidth={1.8} className="habit-icon" aria-hidden="true" />;
}
