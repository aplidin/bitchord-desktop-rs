import { useEffect, useState } from "react";
import { Play, Radio, Shuffle } from "lucide-react";
import { api } from "../api/tauri";
import type { CollectionPageData, NavRoute, Song } from "../api/types";
import { TrackRow } from "../components/TrackRow";

interface CollectionPageProps {
  browseId: string;
  params?: string | null;
  titleHint?: string;
  currentVideoId: string | null;
  isPlaying: boolean;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  onToggleLike: (song: Song) => void;
  onDownload: (song: Song) => void;
  onNavigate: (route: NavRoute) => void;
  onToast: (msg: string) => void;
}

export function CollectionPage({
  browseId,
  params,
  titleHint,
  currentVideoId,
  isPlaying,
  likedIds,
  downloadedIds,
  onToggleLike,
  onDownload,
  onNavigate,
  onToast,
}: CollectionPageProps) {
  const [data, setData] = useState<CollectionPageData | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError(null);
    api
      .browseCollection(browseId, params)
      .then((res) => {
        if (active) setData(res);
      })
      .catch((err) => {
        if (active) setError(String(err));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [browseId, params]);

  const playAt = (index: number, shuffle = false) => {
    if (!data || data.tracks.length === 0) return;
    api.playQueue(data.tracks, index, data.title, shuffle).catch((err) => {
      onToast(`Playback error: ${err}`);
    });
  };

  if (loading) {
    return (
      <div>
        <div className="page-header">
          <h1 className="page-title">{titleHint ?? "Loading…"}</h1>
        </div>
        <div className="skeleton-grid">
          {Array.from({ length: 6 }).map((_, i) => (
            <div key={i} className="skeleton-card" style={{ height: 64 }} />
          ))}
        </div>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="error-banner">
        <span>Could not load collection: {error ?? "Not found"}</span>
      </div>
    );
  }

  return (
    <div>
      <section className="detail-hero">
        {data.thumbnailUrl && (
          <div
            className="detail-hero-bg"
            style={{ backgroundImage: `url(${data.thumbnailUrl})` }}
          />
        )}
        {data.thumbnailUrl ? (
          <img src={data.thumbnailUrl} alt={data.title} className="detail-cover" />
        ) : (
          <div className="detail-cover" style={{ background: "var(--surface)" }} />
        )}
        <div className="detail-info">
          <div className="detail-kind">{data.kind}</div>
          <h1 className="detail-title">{data.title}</h1>
          <div className="detail-sub">
            {data.artists.map((a, i) => (
              <span key={`${a.name}-${i}`}>
                {i > 0 && ", "}
                {a.browseId ? (
                  <button
                    className="track-artist-link"
                    style={{ color: "var(--fg)", fontWeight: 600 }}
                    onClick={() =>
                      onNavigate({ page: "artist", browseId: a.browseId!, nameHint: a.name })
                    }
                  >
                    {a.name}
                  </button>
                ) : (
                  a.name
                )}
              </span>
            ))}
            {data.artists.length > 0 && data.subtitle ? " • " : ""}
            {data.subtitle}
            {data.secondSubtitle ? ` • ${data.secondSubtitle}` : ""}
          </div>
          {data.description && <p className="detail-desc">{data.description}</p>}

          <div className="detail-actions">
            <button
              className="primary-pill-btn"
              onClick={() => playAt(0, false)}
              disabled={data.tracks.length === 0}
            >
              <Play size={16} fill="currentColor" />
              <span>Play</span>
            </button>
            <button
              className="secondary-pill-btn"
              onClick={() => playAt(0, true)}
              disabled={data.tracks.length === 0}
            >
              <Shuffle size={15} />
              <span>Shuffle</span>
            </button>
            {(data.playlistId || data.tracks[0]) && (
              <button
                className="secondary-pill-btn"
                onClick={() => {
                  api
                    .playRadio(
                      data.playlistId ? `RDAMPL${data.playlistId}` : null,
                      data.tracks[0]?.videoId ?? null,
                      `${data.title} Radio`,
                    )
                    .catch(() => {});
                  onToast(`Starting radio from "${data.title}"`);
                }}
              >
                <Radio size={15} />
                <span>Radio</span>
              </button>
            )}
          </div>
        </div>
      </section>

      <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
        {data.tracks.map((song: Song, idx: number) => (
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
            onPlay={() => playAt(idx, false)}
            onNavigate={onNavigate}
            onToast={onToast}
          />
        ))}
      </div>
    </div>
  );
}
