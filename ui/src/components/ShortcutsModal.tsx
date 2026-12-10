import { Keyboard, X } from "lucide-react";
import { BITCHORD_SHORTCUTS } from "../hooks/useShortcuts";

interface ShortcutsModalProps {
  onClose: () => void;
}

export function ShortcutsModal({ onClose }: ShortcutsModalProps) {
  const categories = ["General", "Playback", "Navigation", "Lyrics"] as const;

  return (
    <div className="modal-scrim" onClick={onClose}>
      <div
        className="modal-card"
        role="dialog"
        aria-modal="true"
        aria-label="Keyboard Shortcuts"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-search-head" style={{ justifyContent: "space-between" }}>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <Keyboard size={18} color="var(--nav-accent)" />
            <strong style={{ fontSize: 15 }}>Keyboard Shortcuts</strong>
          </div>
          <button className="micro-icon-btn" onClick={onClose} aria-label="Close shortcuts">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          <div className="shortcut-grid">
            {categories.map((cat) => {
              const items = BITCHORD_SHORTCUTS.filter((s) => s.category === cat);
              return (
                <div key={cat}>
                  <div className="queue-subhead">{cat}</div>
                  {items.map((shortcut) => (
                    <div key={shortcut.id} className="shortcut-row">
                      <span style={{ fontSize: 13.5 }}>{shortcut.label}</span>
                      <div className="keycaps">
                        {shortcut.keycaps.map((cap, i) => (
                          <span key={`${shortcut.id}-${i}`} className="keycap">
                            {cap}
                          </span>
                        ))}
                      </div>
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
