import { Check } from "lucide-react";
import type { SpaceDef } from "../lib/spaces";

export function ComingSoon({ space }: { space: SpaceDef }) {
  const Icon = space.icon;
  return (
    <div className="page page-narrow fade-in">
      <div className="page-header">
        <div>
          <h1>{space.label}</h1>
          <p>{space.description}</p>
        </div>
      </div>
      <div className="empty" style={{ alignItems: "flex-start", textAlign: "left", padding: 32 }}>
        <span className="brand-logo" style={{ width: 40, height: 40, borderRadius: 11 }}><Icon size={20} strokeWidth={1.8} /></span>
        <h3>Arrive en phase {space.phase}</h3>
        <p>Cet espace est prévu et sera construit dans la suite du développement. Au programme :</p>
        <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: 8 }}>
          {space.upcoming?.map((u) => (
            <li key={u} style={{ display: "flex", gap: 10, alignItems: "center", color: "var(--text-2)" }}>
              <Check size={15} strokeWidth={2.2} color="var(--accent)" /> {u}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
