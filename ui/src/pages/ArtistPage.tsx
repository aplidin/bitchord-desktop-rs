import { useEffect, useState } from "react";
import { Radio, Shuffle, Sparkles } from "lucide-react";
import { api } from "../api/tauri";
import type { AppleArtistMotion, ArtistPageData, NavRoute, Song } from "../api/types";
import { ShelfRow } from "../components/ShelfRow";
import { TrackRow } from "../components/TrackRow";
import { UnifiedVideoSurface } from "../components/UnifiedVideoSurface";

interface ArtistPageProps {
  browseId: string;
  nameHint?: string;
  currentVideoId: string | null;
  isPlaying: boolean;
  artistMotionEnabled: boolean;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  onToggleLike: (song: Song) => void;
  onDownload: (song: Song) => void;
  onNavigate: (route: NavRoute) => void;
  onPlaySong: (song: Song) => void;
  onToast: (msg: string) => void;
}

export function ArtistPage({
  browseId,
  nameHint,
  currentVideoId,
  isPlaying,
  artistMotionEnabled,
  likedIds,
  downloadedIds,
  onToggleLike,
  onDownload,
  onNavigate,
  onPlaySong,
  onToast,
}: ArtistPageProps) {
  const [data, setData] = useState<ArtistPageData | null>(null);
  const [motion, setMotion] = useState<AppleArtistMotion | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setMotion(null);
    setError(null);
    api
      .browseArtist(browseId)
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
  }, [browseId]);

  useEffect(() => {
    if (!data || !artistMotionEnabled) {
      setMotion(null);
      return;
    }
    let active = true;
    api
      .fetchArtistMotion(data.name)
      .then((m) => {
        if (active) setMotion(m);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [data?.name, artistMotionEnabled]);

  if (loading) {
    return (
      <div>
        <div className="page-header">
          <h1 className="page-title">{nameHint ?? "Artist"}</h1>
        </div>
        <div className="skeleton-card" style={{ height: 240, marginBottom: 24 }} />
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="error-banner">
        <span>Could not load artist page: {error ?? "Not found"}</span>
      </div>
    );
  }

  const motionVideoUrl = motion?.wideVideoUrl ?? motion?.squareVideoUrl ?? null;
  const heroPoster = motion?.heroUrl ?? data.bannerUrl ?? data.thumbnailUrl;

  return (
    <div>
      <section
        className="artist-hero"
        style={motion?.backgroundHex ? { background: motion.backgroundHex } : undefined}
      >
        {motionVideoUrl ? (
          <UnifiedVideoSurface
            src={motionVideoUrl}
            posterUrl={heroPoster}
            loop={true}
            isPlaying={true}
            className="artist-hero-img"
            objectFit="cover"
          />
        ) : heroPoster ? (
          <img src={heroPoster} alt={data.name} className="artist-hero-img" />
        ) : null}

        <div className="artist-hero-scrim" />

        {motionVideoUrl && (
          <span className="artist-motion-tag">
            <Sparkles size={11} />
            <span>Artist Motion</span>
          </span>
        )}

        <div className="artist-hero-content">
          <div className="detail-kind">Artist</div>
          {motion?.logoUrl ? (
            <img
              src={motion.logoUrl}
              alt={data.name}
              className="artist-wordmark"
            />
          ) : (
            <h1 className="detail-title" style={{ fontSize: 42, marginTop: 4 }}>
              {data.name}
            </h1>
          )}
          {data.subscribers && (
            <div className="detail-sub" style={{ marginTop: 4 }}>
              {data.subscribers}
            </div>
          )}
          {(motion?.bio || data.description) && (
            <p className="detail-desc" style={{ color: "rgba(255,255,255,0.78)", marginTop: 6 }}>
              {motion?.bio ?? data.description}
            </p>
          )}
          <div className="detail-actions" style={{ marginTop: 14 }}>
            <button
              className="primary-pill-btn"
              onClick={() => {
                if (data.shufflePlaylistId) {
                  api.playRadio(data.shufflePlaylistId, null, `${data.name} Shuffle`).catch(() => {});
                } else if (data.topSongs.length > 0) {
                  api.playQueue(data.topSongs, 0, data.name, true).catch(() => {});
                }
              }}
            >
              <Shuffle size={15} />
              <span>Shuffle</span>
            </button>
            <button
              className="secondary-pill-btn"
              style={{
                background: "rgba(255,255,255,0.16)",
                color: "#ffffff",
                borderColor: "rgba(255,255,255,0.2)",
              }}
              onClick={() => {
                api
                  .playRadio(
                    data.radioPlaylistId,
                    data.topSongs[0]?.videoId ?? null,
                    `${data.name} Radio`,
                  )
                  .catch(() => {});
                onToast(`Starting ${data.name} Radio`);
              }}
            >
              <Radio size={15} />
              <span>Radio</span>
            </button>
          </div>
        </div>
      </section>

      {data.topSongs.length > 0 && (
        <section className="shelf-section">
          <div className="shelf-header">
            <h2 className="shelf-title">Top songs</h2>
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            {data.topSongs.map((song, idx) => (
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
                onPlay={() => api.playQueue(data.topSongs, idx, data.name, false)}
                onNavigate={onNavigate}
                onToast={onToast}
              />
            ))}
          </div>
        </section>
      )}

      {data.shelves.map((shelf, idx) => (
        <ShelfRow
          key={`${shelf.title}-${idx}`}
          shelf={shelf}
          currentVideoId={currentVideoId}
          onNavigate={onNavigate}
          onPlaySong={onPlaySong}
          onToast={onToast}
        />
      ))}
    </div>
  );
}
