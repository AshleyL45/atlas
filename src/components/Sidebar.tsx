import { PanelLeft, Search } from "lucide-react";
import { NavLink } from "react-router-dom";
import { useSettings } from "../lib/settings";
import { AI_SPACE, GROUP_LABELS, SETTINGS_SPACE, SPACES, type SpaceDef } from "../lib/spaces";
import { AtlasLogo } from "./AtlasLogo";

export function Sidebar({ onSearch }: { onSearch: () => void }) {
  const { settings, update } = useSettings();
  const collapsed = settings.sidebarCollapsed;
  const groups = (["vie", "connaissances", "apprentissage"] as const).map((g) => ({
    key: g,
    title: GROUP_LABELS[g],
    items: SPACES.filter((s) => s.group === g),
  }));
  const link = (s: Pick<SpaceDef, "path" | "label" | "icon">) => {
    const Icon = s.icon;
    return (
      <NavLink key={s.path} to={s.path} end={s.path === "/"} className="nav-link" title={collapsed ? s.label : undefined}>
        <Icon size={17} strokeWidth={1.8} />
        <span className="label">{s.label}</span>
      </NavLink>
    );
  };

  return (
    <nav className={`sidebar${collapsed ? " collapsed" : ""}`} aria-label="Navigation principale">
      <div className="brand">
        <div className="brand-name">
          <span className="brand-logo"><AtlasLogo size={16} /></span>
          <span className="label">Atlas</span>
        </div>
        <button
          type="button"
          className="icon-btn"
          onClick={() => update("sidebarCollapsed", !collapsed)}
          aria-label={collapsed ? "Déplier la barre latérale" : "Replier la barre latérale"}
          title={collapsed ? "Déplier" : "Replier"}
        >
          <PanelLeft size={16} strokeWidth={1.8} />
        </button>
      </div>
      <button type="button" className="search-trigger" onClick={onSearch} aria-label="Rechercher (Ctrl+K)">
        <Search size={15} strokeWidth={1.8} />
        <span className="label" style={{ flex: 1 }}>Rechercher</span>
        <span className="kbd">Ctrl K</span>
      </button>
      {groups.map((g) => (
        <div key={g.key}>
          {g.title && <div className="section-title">{g.title}</div>}
          {g.items.map(link)}
        </div>
      ))}
      <div className="spacer" />
      {link(AI_SPACE)}
      {link(SETTINGS_SPACE)}
      <div className="save-state" title="Vos données sont enregistrées sur cet ordinateur">
        <span className="dot" />
        <span>Enregistré sur cet ordinateur</span>
      </div>
    </nav>
  );
}
