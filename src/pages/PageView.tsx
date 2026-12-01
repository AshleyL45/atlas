// Écran d'une page : titre, éditeur, enregistrement automatique, historique.
import type { Editor as TEditor } from "@tiptap/core";
import { ChevronRight, Copy, Download, FileDown, History, Printer, Trash2 } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { CardCover, CardHeader, LinksPanel } from "../components/culture/CardHeader";
import { ChapterHeader, CourseHeader } from "../components/learning/PageHeaders";
import { useToast } from "../components/Toast";
import { forgetTitle } from "../editor/PageLink";
import { culture } from "../lib/api";
import { notifyChange } from "../lib/bus";
import { Editor } from "../editor/Editor";
import { api, errorText, type Page, type PagePatch, type PageVersion } from "../lib/api";
import { dateTime, relativeDate } from "../lib/format";
import { spaceLabel, spacePath } from "../lib/spaces";

type SaveStatus = "saved" | "saving" | "error";
const SAVE_DELAY = 700;

export function PageView() {
  const { id = "" } = useParams();
  const navigate = useNavigate();
  const toast = useToast();
  const [page, setPage] = useState<Page | null>(null);
  const [missing, setMissing] = useState(false);
  const [title, setTitle] = useState("");
  const [status, setStatus] = useState<SaveStatus>("saved");
  const [updatedAt, setUpdatedAt] = useState("");
  const [showHistory, setShowHistory] = useState(false);
  const [editorKey, setEditorKey] = useState(0);
  const [cover, setCover] = useState<string | null>(null);
  const [exportMenu, setExportMenu] = useState(false);
  const pending = useRef<PagePatch>({});
  const timer = useRef<number>();
  const editorRef = useRef<TEditor | null>(null);
  const titleRef = useRef<HTMLTextAreaElement>(null);

  const load = useCallback(() => {
    setMissing(false);
    api.getPage(id).then((p) => {
      setPage(p);
      setTitle(p.title);
      setCover(p.coverMedia);
      setUpdatedAt(p.updatedAt);
      setEditorKey((k) => k + 1);
    }).catch(() => setMissing(true));
  }, [id]);
  useEffect(load, [load]);

  const flush = useCallback(async () => {
    window.clearTimeout(timer.current);
    const patch = pending.current;
    if (!Object.keys(patch).length) return;
    pending.current = {};
    setStatus("saving");
    try {
      const saved = await api.updatePage(id, patch);
      setUpdatedAt(saved.updatedAt);
      if (patch.title !== undefined) { forgetTitle(id); notifyChange("culture"); }
      notifyChange("pages");
      if (!Object.keys(pending.current).length) setStatus("saved");
    } catch (e) {
      pending.current = { ...patch, ...pending.current };
      setStatus("error");
      toast(`Enregistrement impossible : ${errorText(e)}`);
    }
  }, [id, toast]);

  const queue = useCallback((patch: PagePatch) => {
    pending.current = { ...pending.current, ...patch };
    setStatus("saving");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(flush, SAVE_DELAY);
  }, [flush]);

  // Une IA a peut-être modifié cette page : on la recharge si rien n'est en cours.
  useEffect(() => {
    const onExternal = () => {
      api.getPage(id).then((p) => {
        if (p.updatedAt === updatedAt) return;
        if (Object.keys(pending.current).length) {
          toast("Cette page vient d’être modifiée par l’IA. Vos changements en cours seront enregistrés par-dessus ; l’historique garde la version précédente.");
          return;
        }
        load();
        toast("Page mise à jour par l’IA.");
      }).catch(() => {});
    };
    window.addEventListener("atlas:external", onExternal);
    return () => window.removeEventListener("atlas:external", onExternal);
  }, [id, updatedAt, load, toast]);

  // Ne rien perdre en changeant de page ou en fermant la fenêtre.
  useEffect(() => {
    const onHide = () => { void flush(); };
    window.addEventListener("beforeunload", onHide);
    document.addEventListener("visibilitychange", onHide);
    return () => {
      window.removeEventListener("beforeunload", onHide);
      document.removeEventListener("visibilitychange", onHide);
      void flush();
    };
  }, [flush]);

  useLayoutEffect(() => {
    const el = titleRef.current;
    if (el) { el.style.height = "auto"; el.style.height = `${el.scrollHeight}px`; }
  }, [title, page]);

  const onReady = useCallback((e: TEditor) => { editorRef.current = e; }, []);

  const trash = async () => {
    await flush();
    try {
      await api.trashPage(id);
      toast("Page mise à la corbeille (récupérable dans les Paramètres).");
      navigate(page ? spacePath(page.space) : "/");
    } catch (e) {
      toast(errorText(e));
    }
  };

  if (missing) {
    return (
      <div className="page page-narrow">
        <div className="empty"><h3>Page introuvable</h3><p>Elle a peut-être été supprimée.</p><Link className="btn" to="/notes">Retour aux notes</Link></div>
      </div>
    );
  }
  if (!page) return null;

  const isNew = !page.title && (page.content?.content?.length ?? 0) === 0;

  return (
    <div className="fade-in">
      <div className="doc-topbar">
        <nav className="crumbs" aria-label="Fil d’Ariane">
          <Link to={spacePath(page.space)}>{spaceLabel(page.space)}</Link>
          <ChevronRight size={14} />
          <span className="current">{title || "Sans titre"}</span>
        </nav>
        <div className="doc-actions">
          <span className="save-indicator" aria-live="polite">
            <span className={`dot ${status === "saved" ? "" : status}`} />
            {status === "saving" ? "Enregistrement…" : status === "error" ? "Non enregistré" : "Enregistré"}
          </span>
          <button type="button" className="icon-btn" title="Historique des versions" aria-label="Historique des versions" onClick={() => setShowHistory(true)}>
            <History size={16} strokeWidth={1.8} />
          </button>
          <button type="button" className="icon-btn" title="Dupliquer la page" aria-label="Dupliquer la page"
            onClick={async () => {
              await flush();
              try { const copy = await culture.duplicate(id); notifyChange("culture"); toast("Page dupliquée."); navigate(`/page/${copy}`); } catch (e) { toast(errorText(e)); }
            }}>
            <Copy size={16} strokeWidth={1.8} />
          </button>
          <div style={{ position: "relative" }}>
            <button type="button" className="icon-btn" title="Exporter" aria-label="Exporter" aria-expanded={exportMenu} onClick={() => setExportMenu(!exportMenu)}>
              <Download size={16} strokeWidth={1.8} />
            </button>
            {exportMenu && (
              <>
                <div className="menu-backdrop" onClick={() => setExportMenu(false)} />
                <div className="menu" role="menu">
                  <button role="menuitem" onClick={async () => {
                    setExportMenu(false);
                    await flush();
                    try { const x = await api.exportPage(id); toast(`Exportée : ${x.fileName}`); await api.reveal(x.path).catch(() => {}); } catch (e) { toast(errorText(e)); }
                  }}><FileDown size={15} /> Markdown (.md)</button>
                  <button role="menuitem" onClick={async () => { setExportMenu(false); await flush(); window.setTimeout(() => window.print(), 50); }}>
                    <Printer size={15} /> Imprimer ou PDF
                  </button>
                </div>
              </>
            )}
          </div>
          <button type="button" className="icon-btn" title="Mettre à la corbeille" aria-label="Mettre à la corbeille" onClick={trash}>
            <Trash2 size={16} strokeWidth={1.8} />
          </button>
        </div>
      </div>

      <article className="doc">
        {page.space === "culture" && <CardCover pageId={id} cover={cover} onCoverChange={setCover} />}
        <textarea
          ref={titleRef}
          className="doc-title"
          rows={1}
          value={title}
          placeholder="Sans titre"
          aria-label="Titre de la page"
          autoFocus={isNew}
          onChange={(e) => { setTitle(e.target.value.replace(/\n/g, "")); queue({ title: e.target.value.replace(/\n/g, "") }); }}
          onKeyDown={(e) => {
            if (e.key === "Enter" || (e.key === "ArrowDown" && !e.shiftKey)) {
              e.preventDefault();
              editorRef.current?.commands.focus("start");
            }
          }}
        />
        {page.space === "cours" || page.space === "lecture" ? (
          <>
            <div className="muted small" style={{ marginBottom: 14 }}>Modifiée {relativeDate(updatedAt)} · créée le {dateTime(page.createdAt)}</div>
            {page.space === "cours" ? <CourseHeader pageId={id} flush={flush} /> : <ChapterHeader pageId={id} flush={flush} />}
            <div style={{ borderBottom: "1px solid var(--border)", margin: "6px 0 26px" }} />
          </>
        ) : page.space === "culture" ? (
          <>
            <div className="muted small" style={{ marginBottom: 14 }}>Modifiée {relativeDate(updatedAt)} · créée le {dateTime(page.createdAt)}</div>
            <CardHeader pageId={id} />
            <div style={{ borderBottom: "1px solid var(--border)", margin: "6px 0 26px" }} />
          </>
        ) : (
          <div className="doc-meta">Modifiée {relativeDate(updatedAt)} · créée le {dateTime(page.createdAt)}</div>
        )}
        <Editor
          key={editorKey}
          initialContent={page.content}
          onChange={(content, contentText) => queue({ content, contentText })}
          onError={toast}
          onReady={onReady}
          pageId={id}
        />
      </article>
      <LinksPanel pageId={id} />

      {showHistory && (
        <VersionsModal
          pageId={id}
          onClose={() => setShowHistory(false)}
          onRestored={() => { setShowHistory(false); toast("Version restaurée. L’état précédent a été conservé."); load(); }}
          beforeRestore={flush}
        />
      )}
    </div>
  );
}

function VersionsModal({ pageId, onClose, onRestored, beforeRestore }: {
  pageId: string; onClose: () => void; onRestored: () => void; beforeRestore: () => Promise<void>;
}) {
  const [versions, setVersions] = useState<PageVersion[] | null>(null);
  const toast = useToast();
  useEffect(() => { api.versions(pageId).then(setVersions).catch(() => setVersions([])); }, [pageId]);
  const actor = (a: string) => (a === "user" ? "vous" : a.startsWith("ai:") ? a.slice(3).replace(/^./, (c) => c.toUpperCase()) : "Atlas");
  return (
    <div className="overlay" onMouseDown={onClose} onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div className="modal" role="dialog" aria-label="Historique des versions" onMouseDown={(e) => e.stopPropagation()}>
        <header><h2>Historique des versions</h2><button className="icon-btn" onClick={onClose} aria-label="Fermer" autoFocus>✕</button></header>
        <div className="body">
          {versions === null ? null : versions.length === 0 ? (
            <p style={{ color: "var(--muted)" }}>Pas encore de version enregistrée. Atlas en conserve une toutes les dix minutes de modification, et avant chaque changement fait par une IA.</p>
          ) : versions.map((v) => (
            <div key={v.id} className="list-row" style={{ cursor: "default" }}>
              <div style={{ flex: 1 }}>
                <div className="list-title">{v.title || "Sans titre"}</div>
                <div className="list-meta">{dateTime(v.createdAt)} · avant une modification par {actor(v.actor)}</div>
              </div>
              <button className="btn btn-sm" onClick={async () => {
                try { await beforeRestore(); await api.restoreVersion(v.id); onRestored(); } catch (e) { toast(errorText(e)); }
              }}>Restaurer</button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
