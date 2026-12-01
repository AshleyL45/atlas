// Petit bus d'événements : quand une donnée change quelque part, les écrans
// qui l'affichent se rafraîchissent (ex. capture rapide → pense-bête).
import { useEffect, useRef } from "react";

export type Topic = "habits" | "inbox" | "events" | "pages" | "daynote" | "culture" | "themes" | "learning" | "cards" | "reading";

export function notifyChange(topic: Topic) {
  window.dispatchEvent(new CustomEvent("atlas:change", { detail: topic }));
}

export const ALL_TOPICS: Topic[] = ["habits", "inbox", "events", "pages", "daynote", "culture", "themes", "learning", "cards", "reading"];

/** Une IA a modifié Atlas depuis l'extérieur : tout se rafraîchit. */
export function notifyExternalChange() {
  ALL_TOPICS.forEach(notifyChange);
  window.dispatchEvent(new CustomEvent("atlas:external"));
}

export function useOnChange(topics: Topic[], cb: () => void) {
  const ref = useRef(cb);
  ref.current = cb;
  const key = topics.join(",");
  useEffect(() => {
    const handler = (e: Event) => {
      if (key.split(",").includes((e as CustomEvent).detail)) ref.current();
    };
    window.addEventListener("atlas:change", handler);
    return () => window.removeEventListener("atlas:change", handler);
  }, [key]);
}
