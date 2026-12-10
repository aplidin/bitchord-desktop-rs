import { useEffect, useState } from "react";
import { BarChart3, Clock, Disc3, Heart, Mic2, Play } from "lucide-react";
import { api } from "../api/tauri";
import type { NavRoute, ReplayPeriod, ReplayStats, Song } from "../api/types";

interface ReplayPageProps {
  currentVideoId: string | null;
  onPlaySong: (song: Song) => void;
  onNavigate: (route: NavRoute) => void;
}

const PERIODS: Array<{ id: ReplayPeriod; label: string }> = [
  { id: "week", label: "Last 7 Days" },
  { id: "month", label: "Last 30 Days" },
  { id: "allTime", label: "All Time" },
];

function formatMinutes(ms: number): string {
  const mins = Math.round(ms / 60_000);
  if (mins < 60) return `${mins} min`;
  const hrs = Math.floor(mins / 60);
  const rem = mins % 60;
  return `${hrs}h ${rem}m`;
}

export function ReplayPage({ currentVideoId, onPlaySong, onNavigate }: ReplayPageProps) {
  const [period, setPeriod] = useState<ReplayPeriod>("month");
  const [stats, setStats] = useState<ReplayStats | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    setLoading(true);
    api
      .getReplayStats(period)
      .then((res) => {
        if (active) setStats(res);
      })
      .catch(() => {})
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [period]);

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">BitChord Replay</h1>
          <p className="page-subtitle">Your local listening statistics, top tracks, artists, and albums</p>
        </div>
        <div className="segmented-control">
          {PERIODS.map((p) => (
            <button
              key={p.id}
              className={`segmented-option ${period === p.id ? "active" : ""}`}
              onClick={() => setPeriod(p.id)}
            >
              {p.label}
            </button>
          ))}
        </div>
      </div>

      {loading && !stats ? (
        <div className="skeleton-grid">
          {Array.from({ length: 4 }).map((_, i) => (
            <div key={i} className="skeleton-card" style={{ height: 112 }} />
          ))}
        </div>
      ) : !stats || stats.totalPlays === 0 ? (
        <div className="empty-state">
          <BarChart3 size={40} strokeWidth={1.4} />
          <h2>No listening stats for this period yet</h2>
          <p style={{ maxWidth: 420 }}>
            Every track you play is automatically logged locally in SQLite to build your private BitChord Replay.
          </p>
        </div>
      ) : (
        <>
          {/* Hero KPI Grid */}
          <div className="replay-kpi-grid">
            <div className="replay-kpi-card">
              <div className="replay-kpi-icon">
                <Clock size={18} />
              </div>
              <div className="replay-kpi-value">{formatMinutes(stats.totalListenMs)}</div>
              <div className="replay-kpi-label">Listening Time</div>
            </div>

            <div className="replay-kpi-card">
              <div className="replay-kpi-icon">
                <Play size={18} />
              </div>
              <div className="replay-kpi-value">{stats.totalPlays}</div>
              <div className="replay-kpi-label">Total Plays ({stats.uniqueTracks} unique)</div>
            </div>

            <div className="replay-kpi-card">
              <div className="replay-kpi-icon">
                <Mic2 size={18} />
              </div>
              <div className="replay-kpi-value">{stats.uniqueArtists}</div>
              <div className="replay-kpi-label">Artists Discovered</div>
            </div>

            <div className="replay-kpi-card">
              <div className="replay-kpi-icon">
                <Heart size={18} />
              </div>
              <div className="replay-kpi-value">{stats.likedCount}</div>
              <div className="replay-kpi-label">Liked Songs</div>
            </div>
          </div>

          {/* Top Songs */}
          {stats.topSongs.length > 0 && (
            <section className="shelf-section">
              <div className="shelf-header">
                <h2 className="shelf-title">Top Songs</h2>
                <button
                  className="icon-action-btn"
                  onClick={() =>
                    api.playQueue(
                      stats.topSongs.map((t) => t.song),
                      0,
                      "BitChord Replay Top Songs",
                      false,
                    )
                  }
                >
                  <Play size={13} fill="currentColor" />
                  <span>Play Mix</span>
                </button>
              </div>
              <div className="settings-card">
                {stats.topSongs.map((item, idx) => (
                  <div
                    key={item.song.videoId}
                    className="settings-row"
                    style={{ cursor: "pointer" }}
                    onClick={() => onPlaySong(item.song)}
                  >
                    <div style={{ display: "flex", alignItems: "center", gap: 14, flex: 1, minWidth: 0 }}>
                      <span className="replay-rank">#{idx + 1}</span>
                      {item.song.thumbnailUrl ? (
                        <img src={item.song.thumbnailUrl} alt="" className="track-thumb-sm" />
                      ) : (
                        <div className="track-thumb-sm" />
                      )}
                      <div className="track-meta" style={{ flex: 1 }}>
                        <div
                          className="track-title"
                          style={
                            item.song.videoId === currentVideoId
                              ? { color: "var(--nav-accent)" }
                              : undefined
                          }
                        >
                          {item.song.title}
                        </div>
                        <div className="track-artist">{item.song.artistText}</div>
                      </div>
                    </div>
                    <div style={{ textAlign: "right", fontSize: 12.5, color: "var(--secondary)" }}>
                      <strong style={{ color: "var(--fg)" }}>{item.playCount}</strong> plays •{" "}
                      {formatMinutes(item.totalMs)}
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}

          {/* Top Artists */}
          {stats.topArtists.length > 0 && (
            <section className="shelf-section">
              <div className="shelf-header">
                <h2 className="shelf-title">Top Artists</h2>
              </div>
              <div className="shelf-carousel">
                {stats.topArtists.map((artist, idx) => (
                  <article
                    key={`${artist.name}-${idx}`}
                    className="media-card artist-card"
                    onClick={() => {
                      if (artist.browseId) {
                        onNavigate({
                          page: "artist",
                          browseId: artist.browseId,
                          nameHint: artist.name,
                        });
                      }
                    }}
                  >
                    <div className="media-card-art-wrap">
                      {artist.thumbnailUrl ? (
                        <img src={artist.thumbnailUrl} alt={artist.name} className="media-card-art" />
                      ) : (
                        <div style={{ width: "100%", height: "100%", display: "grid", placeItems: "center" }}>
                          <Mic2 size={32} color="var(--secondary)" />
                        </div>
                      )}
                    </div>
                    <div className="media-card-title" style={{ textAlign: "center" }}>
                      {artist.name}
                    </div>
                    <div className="media-card-sub" style={{ textAlign: "center" }}>
                      {artist.playCount} plays • {formatMinutes(artist.totalMs)}
                    </div>
                  </article>
                ))}
              </div>
            </section>
          )}

          {/* Top Albums */}
          {stats.topAlbums.length > 0 && (
            <section className="shelf-section">
              <div className="shelf-header">
                <h2 className="shelf-title">Top Albums</h2>
              </div>
              <div className="shelf-carousel">
                {stats.topAlbums.map((alb, idx) => (
                  <article
                    key={`${alb.name}-${idx}`}
                    className="media-card"
                    onClick={() => {
                      if (alb.browseId) {
                        onNavigate({
                          page: "collection",
                          browseId: alb.browseId,
                          titleHint: alb.name,
                        });
                      }
                    }}
                  >
                    <div className="media-card-art-wrap">
                      {alb.thumbnailUrl ? (
                        <img src={alb.thumbnailUrl} alt={alb.name} className="media-card-art" />
                      ) : (
                        <div style={{ width: "100%", height: "100%", display: "grid", placeItems: "center" }}>
                          <Disc3 size={32} color="var(--secondary)" />
                        </div>
                      )}
                    </div>
                    <div className="media-card-title">{alb.name}</div>
                    <div className="media-card-sub">
                      {alb.artist} • {alb.playCount} plays
                    </div>
                  </article>
                ))}
              </div>
            </section>
          )}
        </>
      )}
    </div>
  );
}
