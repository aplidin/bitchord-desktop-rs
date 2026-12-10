import { Trash2, X } from "lucide-react";
import { api } from "../api/tauri";
import type { QueueSnapshot } from "../api/types";

interface QueuePanelProps {
  queue: QueueSnapshot;
  onClose: () => void;
}

export function QueuePanel({ queue, onClose }: QueuePanelProps) {
  const curIdx = queue.currentIndex ?? -1;
  const currentEntry = curIdx >= 0 ? queue.entries[curIdx] : null;
  const upcoming = curIdx >= 0 ? queue.entries.slice(curIdx + 1) : queue.entries;

  return (
    <aside className="queue-panel" aria-label="Up Next queue">
      <div className="queue-header">
        <div>
          <div className="queue-title">Up Next</div>
          {queue.sourceTitle && (
            <div style={{ fontSize: 11.5, color: "var(--secondary)" }}>
              From {queue.sourceTitle}
            </div>
          )}
        </div>
        <button className="micro-icon-btn" onClick={onClose} aria-label="Close queue">
          <X size={16} />
        </button>
      </div>

      <div className="queue-list">
        {currentEntry && (
          <>
            <div className="queue-subhead">
              <span>Now Playing</span>
            </div>
            <div className="queue-item current">
              {currentEntry.song.thumbnailUrl ? (
                <img src={currentEntry.song.thumbnailUrl} alt="" className="track-thumb-sm" />
              ) : (
                <div className="track-thumb-sm" />
              )}
              <div className="track-meta" style={{ flex: 1 }}>
                <div className="track-title">{currentEntry.song.title}</div>
                <div className="track-artist">{currentEntry.song.artistText}</div>
              </div>
            </div>
          </>
        )}

        <div className="queue-subhead" style={{ marginTop: 8 }}>
          <span>Up Next ({upcoming.length})</span>
          {upcoming.length > 0 && (
            <button
              style={{
                fontSize: 11,
                color: "var(--nav-accent)",
                fontWeight: 600,
                textTransform: "none",
                letterSpacing: 0,
              }}
              onClick={() => api.queueClearUpcoming()}
            >
              Clear
            </button>
          )}
        </div>

        {upcoming.length === 0 ? (
          <div style={{ padding: "24px 12px", color: "var(--secondary)", fontSize: 12.5, textAlign: "center" }}>
            No upcoming tracks in queue.
          </div>
        ) : (
          upcoming.map((entry, offset) => {
            const realIndex = curIdx >= 0 ? curIdx + 1 + offset : offset;
            return (
              <div
                key={entry.uid}
                className="queue-item"
                onClick={() => api.queueJumpTo(realIndex)}
              >
                {entry.song.thumbnailUrl ? (
                  <img src={entry.song.thumbnailUrl} alt="" className="track-thumb-sm" loading="lazy" />
                ) : (
                  <div className="track-thumb-sm" />
                )}
                <div className="track-meta" style={{ flex: 1 }}>
                  <div className="track-title">{entry.song.title}</div>
                  <div className="track-artist">
                    {entry.song.artistText}
                    {entry.tier === "autoPlay" ? " • AutoPlay" : ""}
                  </div>
                </div>
                <button
                  className="micro-icon-btn"
                  title="Remove from queue"
                  onClick={(e) => {
                    e.stopPropagation();
                    api.queueRemove(realIndex);
                  }}
                >
                  <Trash2 size={14} />
                </button>
              </div>
            );
          })
        )}
      </div>
    </aside>
  );
}
