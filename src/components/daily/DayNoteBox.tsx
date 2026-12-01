// Le petit mot du jour : une phrase, privée, enregistrée automatiquement.
import { Lock, Maximize2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { daily, errorText } from "../../lib/api";
import { useToast } from "../Toast";

export function DayNoteBox({ date, placeholder }: { date: string; placeholder?: string }) {
  const [text, setText] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [saved, setSaved] = useState(true);
  const timer = useRef<number>();
  const latest = useRef({ date, text });
  const dirty = useRef(false);
  const navigate = useNavigate();
  const toast = useToast();

  useEffect(() => {
    setLoaded(false);
    daily.day(date).then((d) => { setText(d.note.text); setLoaded(true); }).catch(() => setLoaded(true));
  }, [date]);

  const save = async (d: string, t: string) => {
    try {
      await daily.setNote(d, t);
      if (latest.current.text === t) { dirty.current = false; setSaved(true); }
    } catch (e) { toast(errorText(e)); }
  };

  // Enregistrer en quittant (changement de jour ou d'écran).
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    if (dirty.current) void save(latest.current.date, latest.current.text);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [date]);

  const onChange = (t: string) => {
    setText(t);
    setSaved(false);
    dirty.current = true;
    latest.current = { date, text: t };
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => save(date, t), 600);
  };

  const expand = async () => {
    window.clearTimeout(timer.current);
    await save(date, text);
    try { navigate(`/page/${await daily.notePage(date)}`); } catch (e) { toast(errorText(e)); }
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      <textarea
        className="daynote"
        value={text}
        disabled={!loaded}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder ?? "Un mot sur la journée, si l’envie vous prend…"}
        aria-label="Petit mot du jour"
      />
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <span className="private-tag" title="Le petit mot n’est jamais visible par une IA"><Lock size={11} strokeWidth={2} /> Privé{!saved && " · enregistrement…"}</span>
        <button type="button" className="card-link" onClick={expand} style={{ display: "inline-flex", alignItems: "center", gap: 5 }}>
          <Maximize2 size={12} /> Écrire plus
        </button>
      </div>
    </div>
  );
}
