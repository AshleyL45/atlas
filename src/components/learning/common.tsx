// Briques partagées des écrans d'apprentissage.
import { Plus, X } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { errorText } from "../../lib/api";
import { useOnChange, type Topic } from "../../lib/bus";
import { learning, type Subject } from "../../lib/learning";
import { useToast } from "../Toast";

let englishCache: Subject | null = null;

/** La matière Anglais (créée au premier lancement). */
export function useEnglish(): Subject | null {
  const [s, setS] = useState<Subject | null>(englishCache);
  useEffect(() => {
    if (englishCache) return;
    learning.english().then((x) => { englishCache = x; setS(x); }).catch(() => {});
  }, []);
  return s;
}

/** Charge une donnée et la recharge quand un sujet du bus change. */
export function useLoad<T>(fn: (() => Promise<T>) | null, topics: Topic[], deps: unknown[] = []): [T | null, () => void] {
  const [data, setData] = useState<T | null>(null);
  const toast = useToast();
  const ref = useRef(fn);
  ref.current = fn;
  const reload = useCallback(() => {
    if (!ref.current) return;
    ref.current().then(setData).catch((e) => toast(errorText(e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [toast, ...deps]);
  useEffect(reload, [reload, fn === null]);
  useOnChange(topics, reload);
  return [data, reload];
}

/** Champ d'ajout rapide : on écrit, Entrée, c'est ajouté. */
export function QuickAdd({ placeholder, onAdd, autoFocus }: { placeholder: string; onAdd: (text: string) => Promise<unknown>; autoFocus?: boolean }) {
  const [v, setV] = useState("");
  const toast = useToast();
  const submit = async () => {
    const t = v.trim();
    if (!t) return;
    try { await onAdd(t); setV(""); } catch (e) { toast(errorText(e)); }
  };
  return (
    <form className="quick-add" onSubmit={(e) => { e.preventDefault(); void submit(); }}>
      <Plus size={15} strokeWidth={2} className="muted" />
      <input value={v} onChange={(e) => setV(e.target.value)} placeholder={placeholder} autoFocus={autoFocus} aria-label={placeholder} />
    </form>
  );
}

/** Zone de texte qui grandit avec son contenu et s'enregistre en quittant le champ. */
export function AutoText({ value, onSave, placeholder, className = "auto-text", rows = 2 }: {
  value: string | null; onSave: (v: string) => void | Promise<void>; placeholder?: string; className?: string; rows?: number;
}) {
  const [v, setV] = useState(value ?? "");
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => setV(value ?? ""), [value]);
  useLayoutEffect(() => {
    const el = ref.current;
    if (el) { el.style.height = "auto"; el.style.height = `${el.scrollHeight + 2}px`; }
  }, [v]);
  return (
    <textarea ref={ref} className={className} rows={rows} value={v} placeholder={placeholder}
      onChange={(e) => setV(e.target.value)}
      onBlur={() => { if (v !== (value ?? "")) void onSave(v); }} />
  );
}

export function Section({ title, action, children, className = "card" }: { title: ReactNode; action?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={className}>
      <div className="card-head"><h2>{title}</h2>{action}</div>
      {children}
    </section>
  );
}

export function RemoveBtn({ onClick, label = "Supprimer" }: { onClick: () => void; label?: string }) {
  return (
    <button type="button" className="icon-btn row-x" title={label} aria-label={label} onClick={onClick}><X size={14} /></button>
  );
}

export function shortDate(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso.length <= 10 ? `${iso}T12:00:00` : iso);
  return d.toLocaleDateString("fr-FR", { day: "numeric", month: "short", year: d.getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
}

export function longDate(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso.length <= 10 ? `${iso}T12:00:00` : iso);
  return d.toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" });
}
