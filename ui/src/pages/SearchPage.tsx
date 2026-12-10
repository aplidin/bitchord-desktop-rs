import { useEffect, useState } from "react";
import { Loader2, Play, Search, X } from "lucide-react";
import { api, shelfItemToSong } from "../api/tauri";
import type { NavRoute, SearchFilter, SearchResultData, ShelfItem, Song } from "../api/types";
import { TrackRow } from "../components/TrackRow";

const FILTERS: Array<{ id: SearchFilter; label: string }> = [
  { id: "all", label: "All" },
  { id: "songs", label: "Songs" },
  { id: "videos", label: "Videos" },
  { id: "albums", label: "Albums" },
  { id: "artists", label: "Artists" },
  { id: "playlists", label: "Playlists" },
];

interface SearchPageProps {
  initialQuery?: string;
  currentVideoId: string | null;
  isPlaying: boolean;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  onToggleLike: (song: Song) => void;
  onDownload: (song: Song) => void;
  onNavigate: (route: NavRoute) => void;
  onPlaySong: (song: Song) => void;
  onToast: (msg: string) => void;
}

export function SearchPage({
  initialQuery = "",
  currentVideoId,
  isPlaying,
  likedIds,
  downloadedIds,
  onToggleLike,
  onDownload,
  onNavigate,
  onPlaySong,
  onToast,
}: SearchPageProps) {
  const [query, setQuery] = useState(initialQuery);
  const [filter, setFilter] = useState<SearchFilter>("all");
  const [loading, setLoading] = useState(false);
  const [result, setResult] = useState<SearchResultData | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (initialQuery) setQuery(initialQuery);
  }, [initialQuery]);

  useEffect(() => {
    const trimmed = query.trim();
    if (!trimmed) {
      setResult(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    const timer = window.setTimeout(() => {
      api
        .searchMusic(trimmed, filter)
        .then((res) => {
          if (!cancelled) setResult(res);
        })
        .catch((err) => {
          if (!cancelled) setError(String(err));
        })
        .finally(() => {
          if (!cancelled) setLoading(false);
        });
    }, 220);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [query, filter]);

  const openItem = (item: ShelfItem) => {
    if (item.videoId) {
      const song = shelfItemToSong(item);
      if (song) onPlaySong(song);
      return;
    }
    if (item.kind === "artist" && item.browseId) {
      onNavigate({ page: "artist", browseId: item.browseId, nameHint: item.title });
      return;
    }
    if (item.browseId) {
      onNavigate({ page: "collection", browseId: item.browseId, titleHint: item.title });
    }
  };

  return (
    <div>
      <div className="page-header" style={{ marginBottom: 16 }}>
        <h1 className="page-title">Search</h1>
      </div>

      <div className="search-bar-hero">
        <Search size={18} color="var(--secondary)" />
        <input
          className="search-input"
          placeholder="Songs, artists, albums, or playlists…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          autoFocus
        />
        {loading && <Loader2 size={16} className="spin" color="var(--secondary)" />}
        {query && (
          <button className="micro-icon-btn" onClick={() => setQuery("")} aria-label="Clear search">
            <X size={16} />
          </button>
        )}
      </div>

      <div className="filter-chips">
        {FILTERS.map((f) => (
          <button
            key={f.id}
            className={`filter-chip ${filter === f.id ? "active" : ""}`}
            onClick={() => setFilter(f.id)}
          >
            {f.label}
          </button>
        ))}
      </div>

      {error && <div className="error-banner">Search failed: {error}</div>}

      {!query.trim() ? (
        <div className="empty-state">
          <Search size={36} strokeWidth={1.5} />
          <h2>Search YouTube Music</h2>
          <p>Find any track, album, artist, or playlist—or hit Ctrl+K from anywhere.</p>
        </div>
      ) : result ? (
        <div>
          {result.topResult && (
            <section className="shelf-section">
              <div className="shelf-header">
                <h2 className="shelf-title">Top result</h2>
              </div>
              <div className="top-result-card" onClick={() => openItem(result.topResult!)}>
                {result.topResult.thumbnailUrl ? (
                  <img
                    src={result.topResult.thumbnailUrl}
                    alt={result.topResult.title}
                    className="top-result-art"
                    style={result.topResult.kind === "artist" ? { borderRadius: "50%" } : undefined}
                  />
                ) : (
                  <div className="top-result-art" />
                )}
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className="detail-kind" style={{ marginBottom: 4 }}>
                    {result.topResult.kind}
                  </div>
                  <div style={{ fontSize: 22, fontWeight: 700, letterSpacing: "-0.02em" }}>
                    {result.topResult.title}
                  </div>
                  <div style={{ fontSize: 13.5, color: "var(--secondary)", marginTop: 2 }}>
                    {result.topResult.subtitle}
                  </div>
                </div>
                <button className="primary-pill-btn">
                  <Play size={15} fill="currentColor" />
                  <span>{result.topResult.videoId ? "Play" : "Open"}</span>
                </button>
              </div>
            </section>
          )}

          {result.sections.map((section, sIdx) => (
            <section key={`${section.title}-${sIdx}`} className="shelf-section">
              <div className="shelf-header">
                <h2 className="shelf-title">{section.title}</h2>
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                {section.items.map((item, idx) => {
                  const song = shelfItemToSong(item);
                  if (song) {
                    return (
                      <TrackRow
                        key={`${song.videoId}-${idx}`}
                        song={song}
                        index={idx}
                        isCurrent={song.videoId === currentVideoId}
                        isPlaying={isPlaying}
                        isLiked={likedIds.has(song.videoId)}
                        isDownloaded={downloadedIds.has(song.videoId)}
                        onToggleLike={onToggleLike}
                        onDownload={onDownload}
                        onPlay={() => onPlaySong(song)}
                        onNavigate={onNavigate}
                        onToast={onToast}
                      />
                    );
                  }
                  return (
                    <div
                      key={`${item.browseId ?? item.title}-${idx}`}
                      className="queue-item"
                      style={{ padding: "8px 10px" }}
                      onClick={() => openItem(item)}
                    >
                      {item.thumbnailUrl ? (
                        <img
                          src={item.thumbnailUrl}
                          alt=""
                          className="track-thumb"
                          style={item.kind === "artist" ? { borderRadius: "50%" } : undefined}
                        />
                      ) : (
                        <div className="track-thumb" />
                      )}
                      <div className="track-meta" style={{ flex: 1 }}>
                        <div className="track-title">{item.title}</div>
                        <div className="track-artist">{item.subtitle}</div>
                      </div>
                    </div>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      ) : null}
    </div>
  );
}
