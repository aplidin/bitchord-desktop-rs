import {
  BarChart3,
  Compass,
  Download,
  Home,
  Keyboard,
  Library,
  PanelLeftClose,
  PanelLeftOpen,
  Radio,
  Search,
  Settings,
  SlidersHorizontal,
  UserCheck,
} from "lucide-react";
import type { AccountProfile, NavRoute } from "../api/types";
import { BitChordLogoMark } from "./Icons";

interface SidebarProps {
  currentPage: NavRoute["page"];
  collapsed: boolean;
  account: AccountProfile;
  downloadCount: number;
  onToggleCollapse: () => void;
  onNavigate: (route: NavRoute) => void;
  onOpenShortcuts: () => void;
}

const PRIMARY_ITEMS: Array<{
  page: NavRoute["page"];
  label: string;
  Icon: typeof Home;
}> = [
  { page: "home", label: "Home", Icon: Home },
  { page: "explore", label: "New", Icon: Compass },
  { page: "search", label: "Search", Icon: Search },
  { page: "radio", label: "Radio", Icon: Radio },
];

const COLLECTION_ITEMS: Array<{
  page: NavRoute["page"];
  label: string;
  Icon: typeof Library;
}> = [
  { page: "library", label: "Library", Icon: Library },
  { page: "downloads", label: "Downloads", Icon: Download },
  { page: "replay", label: "Replay", Icon: BarChart3 },
  { page: "studio", label: "Studio & Mix", Icon: SlidersHorizontal },
];

export function Sidebar({
  currentPage,
  collapsed,
  account,
  downloadCount,
  onToggleCollapse,
  onNavigate,
  onOpenShortcuts,
}: SidebarProps) {
  return (
    <aside className="sidebar" aria-label="Primary navigation">
      <div className="sidebar-brand" data-tauri-drag-region>
        <div
          className="brand-lockup"
          onClick={() => onNavigate({ page: "home" })}
          style={{ cursor: "pointer" }}
        >
          <div className="brand-mark">
            <BitChordLogoMark size={24} />
          </div>
          <span className="brand-name">BitChord</span>
        </div>
        {!collapsed && (
          <button
            className="rail-toggle-btn"
            onClick={onToggleCollapse}
            title="Collapse sidebar"
            aria-label="Collapse sidebar"
          >
            <PanelLeftClose size={16} />
          </button>
        )}
      </div>

      {collapsed && (
        <button
          className="rail-toggle-btn"
          style={{ marginBottom: 10 }}
          onClick={onToggleCollapse}
          title="Expand sidebar"
          aria-label="Expand sidebar"
        >
          <PanelLeftOpen size={16} />
        </button>
      )}

      <nav className="sidebar-nav">
        <div className="sidebar-section-label">Listen Now</div>
        {PRIMARY_ITEMS.map(({ page, label, Icon }) => {
          const active = currentPage === page;
          return (
            <button
              key={page}
              className={`nav-item ${active ? "active" : ""}`}
              onClick={() => onNavigate({ page } as NavRoute)}
              title={label}
            >
              <Icon className="nav-icon" size={18} strokeWidth={active ? 2.2 : 1.85} />
              <span className="nav-label">{label}</span>
            </button>
          );
        })}

        <div className="sidebar-section-label">Your Music</div>
        {COLLECTION_ITEMS.map(({ page, label, Icon }) => {
          const active = currentPage === page;
          return (
            <button
              key={page}
              className={`nav-item ${active ? "active" : ""}`}
              onClick={() => onNavigate({ page } as NavRoute)}
              title={label}
            >
              <Icon className="nav-icon" size={18} strokeWidth={active ? 2.2 : 1.85} />
              <span className="nav-label">{label}</span>
              {page === "downloads" && downloadCount > 0 && (
                <span className="nav-badge">{downloadCount}</span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="sidebar-spacer" />

      <div className="sidebar-footer">
        {account.signedIn && !collapsed && (
          <button
            className="sidebar-account-chip"
            onClick={() => onNavigate({ page: "settings" })}
            title={`Signed in via ${account.source ?? "YouTube Music"}`}
          >
            {account.avatarUrl ? (
              <img src={account.avatarUrl} alt="" className="sidebar-avatar" />
            ) : (
              <div className="sidebar-avatar-fallback">
                <UserCheck size={14} />
              </div>
            )}
            <div className="track-meta" style={{ flex: 1 }}>
              <div className="track-title" style={{ fontSize: 12.5 }}>
                {account.name ?? "Signed in"}
              </div>
              <div className="track-artist" style={{ fontSize: 11 }}>
                {account.handle ?? account.source ?? "YouTube Music"}
              </div>
            </div>
          </button>
        )}

        <button
          className="nav-item"
          onClick={onOpenShortcuts}
          title="Keyboard Shortcuts (Ctrl+/)"
        >
          <Keyboard className="nav-icon" size={18} strokeWidth={1.85} />
          <span className="nav-label">Shortcuts</span>
          <span className="nav-badge">Ctrl /</span>
        </button>

        <button
          className={`nav-item ${currentPage === "settings" ? "active" : ""}`}
          onClick={() => onNavigate({ page: "settings" })}
          title="Settings"
        >
          <Settings className="nav-icon" size={18} strokeWidth={1.85} />
          <span className="nav-label">Settings</span>
        </button>
      </div>
    </aside>
  );
}
