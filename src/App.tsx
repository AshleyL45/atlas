import { listen } from "@tauri-apps/api/event";
import { enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { useEffect, useState } from "react";
import { HashRouter, Route, Routes, useNavigate } from "react-router-dom";
import { CommandPalette } from "./components/CommandPalette";
import { ComingSoon } from "./components/ComingSoon";
import { QuickCapture } from "./components/QuickCapture";
import { Sidebar } from "./components/Sidebar";
import { ToastProvider } from "./components/Toast";
import { api } from "./lib/api";
import { SettingsProvider, useSettings } from "./lib/settings";
import { SPACES } from "./lib/spaces";
import { CalendarPage } from "./pages/CalendarPage";
import { Home } from "./pages/Home";
import { PenseBetePage } from "./pages/PenseBetePage";
import { QuotidienPage } from "./pages/QuotidienPage";
import { NotesPage } from "./pages/NotesPage";
import { PageView } from "./pages/PageView";
import { SettingsPage } from "./pages/SettingsPage";

function Shell() {
  const [palette, setPalette] = useState(false);
  const [capture, setCapture] = useState(false);
  const navigate = useNavigate();
  const { ready } = useSettings();

  useEffect(() => {
    const onKey = async (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === "k") { e.preventDefault(); setPalette((v) => !v); }
      else if (mod && e.key.toLowerCase() === "n" && !e.shiftKey) {
        e.preventDefault();
        const p = await api.createPage({ space: "notes" });
        navigate(`/page/${p.id}`);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);

  // Capture rapide globale (Ctrl+Alt+N), envoyée par la partie Rust.
  useEffect(() => {
    const un = listen("quick-capture", () => { setPalette(false); setCapture(true); });
    return () => { void un.then((f) => f()); };
  }, []);

  // Premier lancement : activer le démarrage avec Windows (désactivable ensuite).
  useEffect(() => {
    api.settings().then(async (s) => {
      if (s.autostartInitialized) return;
      try { if (!(await isEnabled())) await enable(); } catch { /* ignoré hors Windows */ }
      await api.setSetting("autostartInitialized", true);
    }).catch(() => {});
  }, []);

  if (!ready) return null;
  return (
    <div className="app">
      <Sidebar onSearch={() => setPalette(true)} />
      <main className="main">
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/notes" element={<NotesPage />} />
          <Route path="/quotidien" element={<QuotidienPage />} />
          <Route path="/calendrier" element={<CalendarPage />} />
          <Route path="/pense-bete" element={<PenseBetePage />} />
          <Route path="/page/:id" element={<PageView />} />
          <Route path="/parametres" element={<SettingsPage />} />
          {SPACES.filter((s) => s.phase > 2).map((s) => (
            <Route key={s.path} path={s.path} element={<ComingSoon space={s} />} />
          ))}
          <Route path="*" element={<Home />} />
        </Routes>
      </main>
      {palette && <CommandPalette onClose={() => setPalette(false)} />}
      {capture && <QuickCapture onClose={() => setCapture(false)} />}
    </div>
  );
}

export default function App() {
  return (
    <SettingsProvider>
      <ToastProvider>
        <HashRouter>
          <Shell />
        </HashRouter>
      </ToastProvider>
    </SettingsProvider>
  );
}
