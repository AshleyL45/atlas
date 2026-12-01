import { listen } from "@tauri-apps/api/event";
import { enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { useEffect, useState } from "react";
import { HashRouter, Route, Routes, useLocation, useNavigate, useParams } from "react-router-dom";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { CommandPalette } from "./components/CommandPalette";
import { ComingSoon } from "./components/ComingSoon";
import { EnglishLayout } from "./pages/english/EnglishLayout";
import { EnglishHome } from "./pages/english/EnglishHome";
import { SessionsPage, SessionView } from "./pages/english/SessionsPage";
import { ProgrammePage } from "./pages/english/ProgrammePage";
import { EnglishCourses } from "./pages/english/CoursesPage";
import { DeckPage, FlashcardsPage, QuizPage, ReviewPage } from "./pages/english/FlashcardsPage";
import { BookPage, ReadingsPage } from "./pages/english/ReadingsPage";
import { LevelPage } from "./pages/english/LevelPage";
import { LearningPage, SubjectPage } from "./pages/LearningPage";
import { QuickCapture } from "./components/QuickCapture";
import { Sidebar } from "./components/Sidebar";
import { ToastProvider } from "./components/Toast";
import { api } from "./lib/api";
import { SettingsProvider, useSettings } from "./lib/settings";
import { SPACES } from "./lib/spaces";
import { notifyExternalChange } from "./lib/bus";
import { AiJournalPage } from "./pages/AiJournalPage";
import { UpdateBanner } from "./components/UpdateBanner";
import { BanquePage } from "./pages/BanquePage";
import { CalendarPage } from "./pages/CalendarPage";
import { CulturePage } from "./pages/CulturePage";
import { Home } from "./pages/Home";
import { PenseBetePage } from "./pages/PenseBetePage";
import { QuotidienPage } from "./pages/QuotidienPage";
import { NotesPage } from "./pages/NotesPage";
import { PageView } from "./pages/PageView";
import { SettingsPage } from "./pages/SettingsPage";

// Une page = un écran neuf : rien ne passe d'une page à l'autre.
function KeyedPageView() {
  const { id } = useParams();
  return <PageView key={id} />;
}

function Shell() {
  const [palette, setPalette] = useState(false);
  const [capture, setCapture] = useState(false);
  const navigate = useNavigate();
  const location = useLocation();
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

  // L'IA (serveur MCP, autre processus) a écrit dans Atlas.
  useEffect(() => {
    const un = listen("external-change", () => notifyExternalChange());
    return () => { void un.then((f) => f()); };
  }, []);

  // Liens internes cliqués dans l'éditeur.
  useEffect(() => {
    const go = (e: Event) => navigate((e as CustomEvent<string>).detail);
    window.addEventListener("atlas:navigate", go);
    return () => window.removeEventListener("atlas:navigate", go);
  }, [navigate]);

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
        <UpdateBanner />
        <ErrorBoundary resetKey={location.pathname}>
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/notes" element={<NotesPage />} />
          <Route path="/quotidien" element={<QuotidienPage />} />
          <Route path="/calendrier" element={<CalendarPage />} />
          <Route path="/pense-bete" element={<PenseBetePage />} />
          <Route path="/culture" element={<CulturePage />} />
          <Route path="/themes" element={<BanquePage />} />
          <Route path="/anglais" element={<EnglishLayout />}>
            <Route index element={<EnglishHome />} />
            <Route path="seances" element={<SessionsPage />} />
            <Route path="seances/:id" element={<SessionView />} />
            <Route path="programme" element={<ProgrammePage />} />
            <Route path="cours" element={<EnglishCourses />} />
            <Route path="flashcards" element={<FlashcardsPage />} />
            <Route path="flashcards/revision" element={<ReviewPage />} />
            <Route path="flashcards/:deckId" element={<DeckPage />} />
            <Route path="flashcards/:deckId/revision" element={<ReviewPage />} />
            <Route path="flashcards/:deckId/quiz" element={<QuizPage />} />
            <Route path="lectures" element={<ReadingsPage />} />
            <Route path="lectures/:bookId" element={<BookPage />} />
            <Route path="niveau" element={<LevelPage />} />
          </Route>
          <Route path="/apprentissages" element={<LearningPage />} />
          <Route path="/apprentissages/:id" element={<SubjectPage />} />
          <Route path="/page/:id" element={<KeyedPageView />} />
          <Route path="/ia" element={<AiJournalPage />} />
          <Route path="/parametres" element={<SettingsPage />} />
          {SPACES.filter((s) => s.phase > 4).map((s) => (
            <Route key={s.path} path={s.path} element={<ComingSoon space={s} />} />
          ))}
          <Route path="*" element={<Home />} />
        </Routes>
        </ErrorBoundary>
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
