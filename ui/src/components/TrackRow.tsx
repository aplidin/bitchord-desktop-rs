import { Download, Heart, ListPlus, Play, Plus, Radio, Volume2 } from "lucide-react";
import { api } from "../api/tauri";
import type { NavRoute, Song } from "../api/types";

interface TrackRowProps {
  song: Song;
  index: number;
  isCurrent: boolean;
  isPlaying: boolean;
  isLiked?: boolean;
  isDownloaded?: boolean;
  onToggleLike?: (song: Song) => void;
  onDownload?: (song: Song) => void;
  onPlay: () => void;
  onNavigate: (route: NavRoute) => void;
  onToast: (msg: string) => void;
}

export function TrackRow({
  song,
  index,
  isCurrent,
  isPlaying,
  isLiked = false,
  isDownloaded = false,
  onToggleLike,
  onDownload,
  onPlay,
  onNavigate,
  onToast,
}: TrackRowProps) {
  return (
    <div
      className={`track-row ${isCurrent ? "active" : ""}`}
      onClick={onPlay}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "Enter") onPlay();
      }}
    >
      <div className="track-index">
        {isCurrent && isPlaying ? (
          <Volume2 size={15} style={{ display: "inline-block", color: "var(--nav-accent)" }} />
        ) : (
          index + 1
        )}
      </div>

      {song.thumbnailUrl ? (
        <img src={song.thumbnailUrl} alt="" className="track-thumb" loading="lazy" />
      ) : (
        <div className="track-thumb" />
      )}

      <div className="track-meta">
        <div className="track-title-line">
          <span className="track-title">{song.title}</span>
          {song.isExplicit && <span className="explicit-tag">E</span>}
          {isDownloaded && (
            <span className="offline-dot-badge" title="Available offline">
              Offline
            </span>
          )}
        </div>
        <div className="track-artist">
          {song.artists.length > 0
            ? song.artists.map((artist, i) => (
                <span key={`${artist.name}-${i}`}>
                  {i > 0 && ", "}
                  {artist.browseId ? (
                    <button
                      className="track-artist-link"
                      onClick={(e) => {
                        e.stopPropagation();
                        onNavigate({
                          page: "artist",
                          browseId: artist.browseId!,
                          nameHint: artist.name,
                        });
                      }}
                    >
                      {artist.name}
                    </button>
                  ) : (
                    artist.name
                  )}
                </span>
              ))
            : song.artistText}
        </div>
      </div>

      <div className="track-actions" style={isLiked ? { opacity: 1 } : undefined}>
        {onToggleLike && (
          <button
            className="micro-icon-btn"
            title={isLiked ? "Remove from Liked Songs" : "Like song"}
            style={isLiked ? { color: "var(--nav-accent)" } : undefined}
            onClick={(e) => {
              e.stopPropagation();
              onToggleLike(song);
            }}
          >
            <Heart size={14} fill={isLiked ? "currentColor" : "none"} />
          </button>
        )}
        {onDownload && !song.videoId.startsWith("local:") && !isDownloaded && (
          <button
            className="micro-icon-btn"
            title="Download for offline playback"
            onClick={(e) => {
              e.stopPropagation();
              onDownload(song);
            }}
          >
            <Download size={14} />
          </button>
        )}
        <button
          className="micro-icon-btn"
          title="Play now"
          onClick={(e) => {
            e.stopPropagation();
            onPlay();
          }}
        >
          <Play size={14} fill="currentColor" />
        </button>
        <button
          className="micro-icon-btn"
          title="Play next"
          onClick={(e) => {
            e.stopPropagation();
            api.queuePlayNext(song);
            onToast(`Playing "${song.title}" next`);
          }}
        >
          <ListPlus size={15} />
        </button>
        <button
          className="micro-icon-btn"
          title="Add to queue"
          onClick={(e) => {
            e.stopPropagation();
            api.queueAdd(song);
            onToast(`Added "${song.title}" to queue`);
          }}
        >
          <Plus size={15} />
        </button>
        {!song.videoId.startsWith("local:") && (
          <button
            className="micro-icon-btn"
            title="Start Radio"
            onClick={(e) => {
              e.stopPropagation();
              api.playRadio(null, song.videoId, `${song.title} Radio`).catch(() => {});
              onToast(`Starting radio from "${song.title}"`);
            }}
          >
            <Radio size={14} />
          </button>
        )}
      </div>

      <div className="track-duration">{song.durationText ?? "—"}</div>
    </div>
  );
}
