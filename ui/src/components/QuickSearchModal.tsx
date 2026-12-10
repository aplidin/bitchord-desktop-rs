import { useEffect, useRef, useState } from "react";
import { ArrowUpRight, Loader2, Play, Search, X } from "lucide-react";
import { api, shelfItemToSong } from "../api/tauri";
import type { NavRoute, SearchSuggestionsData, ShelfItem, Song } from "../api/types";

interface QuickSearchModalProps {
  onClose: () => void;
  onNavigate: (route: NavRoute) => void;
  onPlaySong: (song: Song) => void;
}

export function QuickSearchModal({
  onClose,
  onNavigate,
  onPlaySong,
}: QuickSearchModalProps) {
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(false);
  const [data, setData] = useState<SearchSuggestionsData>({
    queries: [],
    directItems: [],
  });
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    const trimmed = query.trim();
    if (!trimmed) {
      setData({ queries: [], directItems: [] });
      setLoading(false);
      return;
    }
    setLoading(true);
    const timer = window.setTimeout(() => {
      api
        .searchSuggestions(trimmed)
        .then((res) => setData(res))
        .catch(() => {})
        .finally(() => setLoading(false));
    }, 180);
    return () => window.clearTimeout(timer);
  }, [query]);

  const submitFullSearch = (q: string) => {
    const trimmed = q.trim();
    if (!trimmed) return;
    onNavigate({ page: "search", initialQuery: trimmed });
    onClose();
  };

  const handleDirectItem = (item: ShelfItem) => {
    if (item.videoId) {
      const song = shelfItemToSong(item);
      if (song) onPlaySong(song);
    } else if (item.kind === "artist" && item.browseId) {
      onNavigate({ page: "artist", browseId: item.browseId, nameHint: item.title });
    } else if (item.browseId) {
      onNavigate({ page: "collection", browseId: item.browseId, titleHint: item.title });
    }
    onClose();
  };

  return (
    <div
      className="modal-scrim"
      onClick={onClose}
      onKeyDown={(e) => {
        if (e.key === "Escape") onClose();
      }}
    >
      <div
        className="modal-card"
        role="dialog"
        aria-modal="true"
        aria-label="Quick Search"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-search-head">
          <Search size={18} color="var(--secondary)" />
          <input
            ref={inputRef}
            className="search-input"
            placeholder="Quick Search songs, artists, albums…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") submitFullSearch(query);
              if (e.key === "Escape") onClose();
            }}
          />
          {loading && <Loader2 size={16} className="spin" color="var(--secondary)" />}
          <button className="micro-icon-btn" onClick={onClose} aria-label="Close quick search">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          {!query.trim() ? (
            <div style={{ padding: "28px 14px", textAlign: "center", color: "var(--secondary)", fontSize: 13 }}>
              Type to search YouTube Music instantly, or press <strong style={{ color: "var(--fg)" }}>Enter</strong> for full filtered results.
            </div>
          ) : (
            <>
              {data.directItems.length > 0 && (
                <div style={{ marginBottom: 10 }}>
                  <div className="queue-subhead">Top Matches</div>
                  {data.directItems.map((item, idx) => (
                    <div
                      key={`${item.videoId ?? item.browseId ?? item.title}-${idx}`}
                      className="queue-item"
                      onClick={() => handleDirectItem(item)}
                    >
                      {item.thumbnailUrl ? (
                        <img src={item.thumbnailUrl} alt="" className="track-thumb-sm" />
                      ) : (
                        <div className="track-thumb-sm" />
                      )}
                      <div className="track-meta" style={{ flex: 1 }}>
                        <div className="track-title">{item.title}</div>
                        <div className="track-artist">{item.subtitle}</div>
                      </div>
                      {item.videoId ? (
                        <Play size={14} color="var(--nav-accent)" />
                      ) : (
                        <ArrowUpRight size={15} color="var(--secondary)" />
                      )}
                    </div>
                  ))}
                </div>
              )}

              {data.queries.length > 0 && (
                <div>
                  <div className="queue-subhead">Suggestions</div>
                  {data.queries.map((q) => (
                    <button
                      key={q}
                      className="nav-item"
                      onClick={() => submitFullSearch(q)}
                    >
                      <Search size={14} color="var(--secondary)" />
                      <span>{q}</span>
                    </button>
                  ))}
                </div>
              )}

              <button
                className="nav-item"
                style={{ marginTop: 6, color: "var(--nav-accent)" }}
                onClick={() => submitFullSearch(query)}
              >
                <Search size={14} />
                <span>Search all results for “{query.trim()}”</span>
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
