import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { api } from "./api";

export type ThemeChoice = "light" | "dark" | "system";
export type Accent = "bleu" | "ardoise" | "sauge" | "lavande";

export interface Settings {
  theme: ThemeChoice;
  accent: Accent;
  sidebarCollapsed: boolean;
  closeToTray: boolean;
  showStats: boolean;
  remindersEnabled: boolean;
  reviewReminder: boolean;
  reviewReminderTime: string;
  newCardsPerDay: number;
  autoUpdate: boolean;
}

const DEFAULTS: Settings = {
  theme: "system",
  accent: "bleu",
  sidebarCollapsed: false,
  closeToTray: true,
  showStats: true,
  remindersEnabled: true,
  reviewReminder: false,
  reviewReminderTime: "18:00",
  newCardsPerDay: 15,
  autoUpdate: true,
};

interface Ctx {
  settings: Settings;
  ready: boolean;
  update: <K extends keyof Settings>(key: K, value: Settings[K]) => void;
}

const SettingsContext = createContext<Ctx | null>(null);

function applyTheme(s: Settings) {
  const dark = s.theme === "dark" || (s.theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  document.documentElement.dataset.accent = s.accent;
}

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<Settings>(DEFAULTS);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    api
      .settings()
      .then((stored) => setSettings({ ...DEFAULTS, ...(stored as Partial<Settings>) }))
      .catch(() => {})
      .finally(() => setReady(true));
  }, []);

  useEffect(() => {
    applyTheme(settings);
    if (settings.theme !== "system") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => applyTheme(settings);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, [settings]);

  const update = useCallback(<K extends keyof Settings>(key: K, value: Settings[K]) => {
    setSettings((s) => ({ ...s, [key]: value }));
    api.setSetting(key, value).catch(() => {});
  }, []);

  const value = useMemo(() => ({ settings, ready, update }), [settings, ready, update]);
  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
}

export function useSettings() {
  const ctx = useContext(SettingsContext);
  if (!ctx) throw new Error("useSettings hors de SettingsProvider");
  return ctx;
}
