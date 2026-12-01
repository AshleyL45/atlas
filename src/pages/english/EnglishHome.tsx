// Vue d'ensemble de l'anglais : où j'en suis, ce qui vient, ce qui attend.
import { ArrowRight, BookOpen, Layers } from "lucide-react";
import { useMemo } from "react";
import { Link } from "react-router-dom";
import { QuickAdd, RemoveBtn, Section, longDate, useEnglish, useLoad } from "../../components/learning/common";
import { notifyChange } from "../../lib/bus";
import {
  COURSE_STATUS_LABELS, SESSION_KIND_LABELS, indicativeDates, learning, skillLabel, type LearningContext,
} from "../../lib/learning";

export function EnglishHome() {
  const en = useEnglish();
  const [ctx] = useLoad<LearningContext>(en ? () => learning.context(en.id) : null, ["learning", "cards", "reading", "pages"], [en?.id]);
  const [due] = useLoad(() => learning.dueCount(), ["cards"]);
  const [books] = useLoad(() => learning.books(), ["reading"]);
  const reading = books?.find((b) => b.status === "en_cours") ?? null;

  const dates = useMemo(() => (ctx ? indicativeDates(ctx.nextSessions.length, ctx.rhythmPerWeek) : []), [ctx]);
  if (!en || !ctx) return null;
  const next = ctx.nextSessions[0];
  const last = ctx.recentSessions[0];

  return (
    <div className="grid-3">
      <section className="card card-soft">
        <div className="card-head"><h2>Prochaine séance</h2><Link className="card-link" to="/anglais/programme">Programme</Link></div>
        {next ? (
          <>
            <div className="pill pill-accent" style={{ marginBottom: 8 }}>{SESSION_KIND_LABELS[next.kind]}</div>
            <div style={{ fontSize: 17, fontWeight: 600, lineHeight: 1.35 }}>{next.title}</div>
            {next.objective && <p className="muted" style={{ margin: "8px 0 0", fontSize: 13.5 }}>{next.objective}</p>}
            <Link className="btn btn-primary btn-sm" style={{ marginTop: 14 }} to={`/anglais/seances/${next.id}`}>Ouvrir la séance <ArrowRight size={14} /></Link>
          </>
        ) : (
          <p className="muted small" style={{ margin: 0 }}>Aucune séance prévue. Ajoutez-en une dans le programme, ou demandez à Claude de vous en proposer.</p>
        )}
      </section>

      <Section title="Bloc-notes" action={<span className="muted small">Lu au début de chaque séance</span>}>
        <QuickAdd placeholder="Une question, un mot, une envie…" onAdd={async (t) => { await learning.addNote(en.id, t); notifyChange("learning"); }} />
        <div style={{ marginTop: 6 }}>
          {ctx.notepad.length === 0 && <p className="muted small" style={{ margin: "6px 2px" }}>Notez ici ce dont vous voulez parler à la prochaine séance.</p>}
          {ctx.notepad.map((n) => (
            <div key={n.id} className="mini-row">
              <button type="button" className="mini-check" aria-label="Traité" onClick={async () => { await learning.updateNote(n.id, { done: true }); notifyChange("learning"); }} />
              <span style={{ flex: 1 }}>{n.text}</span>
              <RemoveBtn onClick={async () => { await learning.deleteNote(n.id); notifyChange("learning"); }} />
            </div>
          ))}
        </div>
      </Section>

      <Section title="À revoir" action={<Link className="card-link" to="/anglais/flashcards">Flashcards</Link>}>
        <div style={{ display: "flex", alignItems: "center", gap: 12, marginBottom: 12 }}>
          <div className="big-num">{due ?? 0}</div>
          <div className="muted small" style={{ flex: 1 }}>{due ? `carte${due > 1 ? "s" : ""} à revoir aujourd’hui` : "Rien à revoir aujourd’hui. Bravo, ou profitez-en pour lire."}</div>
          {!!due && <Link className="btn btn-sm" to="/anglais/flashcards/revision"><Layers size={14} /> Réviser</Link>}
        </div>
        {ctx.reviewNotions.slice(0, 4).map((n) => (
          <div key={n.id} className="mini-row">
            <button type="button" className="mini-check" aria-label="Revu" onClick={async () => { await learning.reviewNotionDone(n.id); notifyChange("learning"); }} />
            <span style={{ flex: 1 }}>{n.notion}</span>
          </div>
        ))}
        {ctx.errors.slice(0, 3).map((e) => (
          <div key={e.id} className="err-line">
            <span className="wrong">{e.wrong}</span> <ArrowRight size={12} className="muted" /> <span className="right">{e.correct}</span>
            {e.count > 1 && <span className="muted small"> ×{e.count}</span>}
          </div>
        ))}
      </Section>

      <Section title="Programme glissant" action={<Link className="card-link" to="/anglais/programme">Réorganiser</Link>}>
        {ctx.nextSessions.slice(0, 5).map((s, i) => (
          <Link key={s.id} to={`/anglais/seances/${s.id}`} className="list-row" style={{ padding: "7px 8px" }}>
            <span className="queue-num">{i + 1}</span>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="list-title" style={{ fontSize: 13.5 }}>{s.title}</div>
              <div className="list-meta">{SESSION_KIND_LABELS[s.kind]} · vers le {dates[i]?.toLocaleDateString("fr-FR", { weekday: "short", day: "numeric", month: "short" })}</div>
            </div>
          </Link>
        ))}
        {ctx.nextSessions.length === 0 && <p className="muted small" style={{ margin: 0 }}>Le programme est vide.</p>}
        <p className="muted small" style={{ margin: "10px 2px 0" }}>Dates indicatives, à {ctx.rhythmPerWeek} séance{ctx.rhythmPerWeek > 1 ? "s" : ""} par semaine. Elles glissent si vous faites une pause.</p>
      </Section>

      <Section title="Dernière appréciation" action={last ? <Link className="card-link" to={`/anglais/seances/${last.id}`}>Compte rendu</Link> : undefined}>
        {last ? (
          <>
            <div className="muted small" style={{ marginBottom: 6 }}>{longDate(last.date)} · {last.title}</div>
            <p className="clamp-6" style={{ margin: 0, fontSize: 14, lineHeight: 1.55 }}>{last.appreciation || last.strengths || "Pas d’appréciation enregistrée."}</p>
          </>
        ) : <p className="muted small" style={{ margin: 0 }}>Vos comptes rendus apparaîtront ici.</p>}
      </Section>

      <Section title="Lecture en cours" action={<Link className="card-link" to="/anglais/lectures">Lectures</Link>}>
        {reading ? (
          <Link to={`/anglais/lectures/${reading.id}`} className="reading-mini">
            <BookOpen size={20} strokeWidth={1.6} />
            <div style={{ flex: 1 }}>
              <div style={{ fontWeight: 600 }}>{reading.title}</div>
              <div className="muted small">{reading.author ?? ""}</div>
              <div className="progress" style={{ marginTop: 8 }}><span style={{ width: `${progress(reading.chaptersDone, reading.chaptersTotal ?? reading.chaptersCount)}%` }} /></div>
              <div className="muted small" style={{ marginTop: 4 }}>{reading.chaptersDone} chapitre{reading.chaptersDone > 1 ? "s" : ""} lu{reading.chaptersDone > 1 ? "s" : ""}{reading.chaptersTotal ? ` sur ${reading.chaptersTotal}` : ""}</div>
            </div>
          </Link>
        ) : <p className="muted small" style={{ margin: 0 }}>Aucune lecture en cours.</p>}
      </Section>

      <Section title="Derniers cours" action={<Link className="card-link" to="/anglais/cours">Tout voir</Link>} className="card span-2">
        {ctx.courses.length === 0 && <p className="muted small" style={{ margin: 0 }}>Vos cours et fiches apparaîtront ici.</p>}
        {[...ctx.courses].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt)).slice(0, 5).map((c) => (
          <Link key={c.pageId} to={`/page/${c.pageId}`} className="list-row">
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="list-title">{c.title || "Sans titre"}</div>
              <div className="list-excerpt">{c.excerpt || "Page vide"}</div>
            </div>
            <span className={`pill status-${c.status}`}>{COURSE_STATUS_LABELS[c.status]}</span>
          </Link>
        ))}
      </Section>

      <Section title="Niveau" action={<Link className="card-link" to="/anglais/niveau">Détail</Link>}>
        {ctx.levels.length === 0 && <p className="muted small" style={{ margin: 0 }}>Pas encore d’évaluation. Elles seront datées et justifiées.</p>}
        {ctx.levels.map((l) => (
          <div key={l.id} className="level-row"><span>{skillLabel(l.skill)}</span><span className="level-badge">{l.level}</span></div>
        ))}
        {ctx.untestedSkills.length > 0 && ctx.levels.length > 0 && (
          <p className="muted small" style={{ margin: "8px 2px 0" }}>Pas encore évalué : {ctx.untestedSkills.map(skillLabel).join(", ").toLowerCase()}.</p>
        )}
      </Section>
    </div>
  );
}

export function progress(done: number, total: number | null | undefined) {
  if (!total) return done > 0 ? 100 : 0;
  return Math.min(100, Math.round((done / total) * 100));
}

