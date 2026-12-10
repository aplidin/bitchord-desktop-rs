import {
  Film,
  Loader2,
  Maximize2,
  Music,
  Pause,
  PictureInPicture2,
  Play,
  SkipBack,
  SkipForward,
  X,
} from "lucide-react";
import { api, formatTimeMs, isTauriRuntime } from "../api/tauri";
import type {
  ArtworkPalette,
  PlaybackSnapshot,
  TrackMotionVisual,
  VideoStreamData,
} from "../api/types";
import { MeshGradientCanvas } from "./MeshGradientCanvas";
import { UnifiedVideoSurface } from "./UnifiedVideoSurface";

interface PipWindowViewProps {
  playback: PlaybackSnapshot;
  displayPosMs: number;
  palette: ArtworkPalette;
  videoMode: boolean;
  videoStream: VideoStreamData | null;
  trackMotion: TrackMotionVisual | null;
  onToggleVideoMode: () => void;
  onExitPip: () => void;
}

export function PipWindowView({
  playback,
  displayPosMs,
  palette,
  videoMode,
  videoStream,
  trackMotion,
  onToggleVideoMode,
  onExitPip,
}: PipWindowViewProps) {
  const song = playback.currentSong;
  const isPlaying = playback.status === "playing";
  const isLoading = playback.status === "loading";
  const durationMs = Math.max(
    playback.durationMs,
    song?.durationSecs ? song.durationSecs * 1000 : 0,
  );
  const pct = durationMs > 0 ? Math.min(100, (displayPosMs / durationMs) * 100) : 0;
  const inTauri = isTauriRuntime();

  const activeVideoSrc = videoMode
    ? videoStream?.url ?? null
    : trackMotion?.videoUrl ?? null;

  return (
    <div
      className={`pip-shell ${inTauri ? "native-window" : "preview-card"}`}
      role="dialog"
      aria-label="Picture-in-Picture Player"
    >
      {/* Visual Surface: Synced Music Video, Motion Artwork, or Mesh + Cover */}
      {activeVideoSrc ? (
        <UnifiedVideoSurface
          src={activeVideoSrc}
          posterUrl={song?.thumbnailUrl}
          loop={!videoMode}
          isPlaying={isPlaying}
          syncPositionMs={videoMode ? displayPosMs : undefined}
          className="pip-video"
          objectFit={videoMode ? "contain" : "cover"}
        />
      ) : (
        <>
          <MeshGradientCanvas colors={palette.colors} animate={isPlaying} />
          {song?.thumbnailUrl && (
            <div className="pip-art-backdrop">
              <img src={song.thumbnailUrl} alt={song.title} className="pip-center-cover" />
            </div>
          )}
        </>
      )}

      {/* Hover-reveal glass controls overlay */}
      <div className="pip-overlay">
        <div className="pip-top" data-tauri-drag-region>
          <span className="pip-badge" data-tauri-drag-region>
            <PictureInPicture2 size={12} />
            <span>
              {videoMode && videoStream
                ? `Video ${videoStream.height}p`
                : trackMotion
                  ? "Motion"
                  : "BitChord PiP"}
            </span>
          </span>
          <div style={{ display: "flex", gap: 4 }}>
            <button
              className="mini-icon-btn"
              onClick={onToggleVideoMode}
              title={videoMode ? "Switch to Audio Artwork" : "Switch to Music Video"}
              aria-label="Toggle video mode"
            >
              {videoMode ? <Music size={13} /> : <Film size={13} />}
            </button>
            <button
              className="mini-icon-btn"
              onClick={onExitPip}
              title="Return to full BitChord window"
              aria-label="Exit Picture-in-Picture"
            >
              <Maximize2 size={13} />
            </button>
            {inTauri && (
              <button
                className="mini-icon-btn"
                onClick={() => api.windowControls.close()}
                title="Close BitChord"
                aria-label="Close"
              >
                <X size={14} />
              </button>
            )}
          </div>
        </div>

        <div className="pip-center-transport">
          <button
            className="pip-transport-btn"
            onClick={() => api.previousTrack()}
            disabled={!song}
            aria-label="Previous"
          >
            <SkipBack size={18} fill="currentColor" />
          </button>
          <button
            className="pip-play-fab"
            onClick={() => api.togglePlayPause()}
            disabled={!song}
            aria-label={isPlaying ? "Pause" : "Play"}
          >
            {isLoading ? (
              <Loader2 size={20} className="spin" />
            ) : isPlaying ? (
              <Pause size={20} fill="currentColor" />
            ) : (
              <Play size={20} fill="currentColor" style={{ marginLeft: 2 }} />
            )}
          </button>
          <button
            className="pip-transport-btn"
            onClick={() => api.nextTrack()}
            disabled={!playback.hasNext}
            aria-label="Next"
          >
            <SkipForward size={18} fill="currentColor" />
          </button>
        </div>

        <div className="pip-bottom">
          <div className="pip-meta">
            <div className="mini-title">{song ? song.title : "Nothing playing"}</div>
            <div className="mini-artist">
              {song ? `${song.artistText} • ${formatTimeMs(displayPosMs)} / ${formatTimeMs(durationMs)}` : ""}
            </div>
          </div>
          <div className="mini-progress-track">
            <div className="mini-progress-fill" style={{ width: `${pct}%` }} />
          </div>
        </div>
      </div>
    </div>
  );
}
