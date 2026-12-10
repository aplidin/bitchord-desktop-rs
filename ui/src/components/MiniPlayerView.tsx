import { useMemo } from "react";
import {
  Loader2,
  Maximize2,
  Pause,
  Pin,
  Play,
  SkipBack,
  SkipForward,
  X,
} from "lucide-react";
import { api, formatTimeMs, isTauriRuntime } from "../api/tauri";
import type { ArtworkPalette, LyricsData, PlaybackSnapshot } from "../api/types";
import { MeshGradientCanvas } from "./MeshGradientCanvas";

interface MiniPlayerViewProps {
  playback: PlaybackSnapshot;
  displayPosMs: number;
  palette: ArtworkPalette;
  lyrics: LyricsData | null;
  lyricsOffsetMs: number;
  onExitMiniPlayer: () => void;
}

export function MiniPlayerView({
  playback,
  displayPosMs,
  palette,
  lyrics,
  lyricsOffsetMs,
  onExitMiniPlayer,
}: MiniPlayerViewProps) {
  const song = playback.currentSong;
  const isPlaying = playback.status === "playing";
  const isLoading = playback.status === "loading";
  const durationMs = Math.max(
    playback.durationMs,
    song?.durationSecs ? song.durationSecs * 1000 : 0,
  );
  const pct = durationMs > 0 ? Math.min(100, (displayPosMs / durationMs) * 100) : 0;

  const activeLyric = useMemo(() => {
    if (!lyrics || lyrics.syncKind === "plain") return null;
    const pos = Math.max(0, displayPosMs + lyricsOffsetMs);
    let current: string | null = null;
    for (const line of lyrics.lines) {
      if (pos >= line.startMs) current = line.text;
      else break;
    }
    return current;
  }, [lyrics, displayPosMs, lyricsOffsetMs]);

  const inTauri = isTauriRuntime();

  return (
    <div className={`mini-player-shell ${inTauri ? "native-window" : "preview-card"}`}>
      <MeshGradientCanvas colors={palette.colors} animate={isPlaying} />

      <div className="mini-player-inner">
        <div className="mini-header" data-tauri-drag-region>
          <div className="mini-pin-badge" data-tauri-drag-region>
            <Pin size={11} />
            <span>BitChord Mini</span>
          </div>
          <div className="mini-win-actions">
            <button
              className="mini-icon-btn"
              onClick={onExitMiniPlayer}
              title="Return to full player"
              aria-label="Expand player"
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

        <div className="mini-main">
          {song?.thumbnailUrl ? (
            <img src={song.thumbnailUrl} alt={song.title} className="mini-art" />
          ) : (
            <div className="mini-art" />
          )}

          <div className="mini-info">
            <div className="mini-title">{song ? song.title : "Nothing playing"}</div>
            <div className="mini-artist">{song ? song.artistText : "Select a song"}</div>
            {activeLyric && <div className="mini-lyric-line">{activeLyric}</div>}
          </div>

          <div className="mini-controls">
            <button
              className="mini-icon-btn"
              onClick={() => api.previousTrack()}
              disabled={!song}
              aria-label="Previous"
            >
              <SkipBack size={16} fill="currentColor" />
            </button>
            <button
              className="mini-play-btn"
              onClick={() => api.togglePlayPause()}
              disabled={!song}
              aria-label={isPlaying ? "Pause" : "Play"}
            >
              {isLoading ? (
                <Loader2 size={16} className="spin" />
              ) : isPlaying ? (
                <Pause size={16} fill="currentColor" />
              ) : (
                <Play size={16} fill="currentColor" style={{ marginLeft: 2 }} />
              )}
            </button>
            <button
              className="mini-icon-btn"
              onClick={() => api.nextTrack()}
              disabled={!playback.hasNext}
              aria-label="Next"
            >
              <SkipForward size={16} fill="currentColor" />
            </button>
          </div>
        </div>

        <div className="mini-progress-wrap">
          <span className="mini-time">{formatTimeMs(displayPosMs)}</span>
          <div className="mini-progress-track">
            <div className="mini-progress-fill" style={{ width: `${pct}%` }} />
          </div>
          <span className="mini-time">{formatTimeMs(durationMs)}</span>
        </div>
      </div>
    </div>
  );
}
