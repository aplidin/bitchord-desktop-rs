import { useState } from "react";
import {
  ListMusic,
  Loader2,
  Maximize2,
  MessageSquareQuote,
  Minimize2,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import { api, formatTimeMs } from "../api/tauri";
import type { NavRoute, PlaybackSnapshot } from "../api/types";

interface FloatingPlayerProps {
  playback: PlaybackSnapshot;
  displayPosMs: number;
  queueOpen: boolean;
  onToggleQueue: () => void;
  onOpenNowPlaying: (tab?: "none" | "lyrics" | "queue") => void;
  onEnterMiniPlayer: () => void;
  onNavigate: (route: NavRoute) => void;
}

export function FloatingPlayer({
  playback,
  displayPosMs,
  queueOpen,
  onToggleQueue,
  onOpenNowPlaying,
  onEnterMiniPlayer,
  onNavigate,
}: FloatingPlayerProps) {
  const [draggingMs, setDraggingMs] = useState<number | null>(null);

  const song = playback.currentSong;
  const isPlaying = playback.status === "playing";
  const isLoading = playback.status === "loading";
  const durationMs = Math.max(
    playback.durationMs,
    song?.durationSecs ? song.durationSecs * 1000 : 0,
  );
  const effectivePos = draggingMs ?? displayPosMs;
  const pct = durationMs > 0 ? Math.min(100, (effectivePos / durationMs) * 100) : 0;

  const VolumeIcon =
    playback.muted || playback.volume === 0
      ? VolumeX
      : playback.volume < 0.5
        ? Volume1
        : Volume2;

  return (
    <div className={`floating-player-dock ${queueOpen ? "queue-open" : ""}`}>
      <div className="floating-player" role="region" aria-label="Music player">
        {/* Left: Artwork (click to expand Now Playing) + Track Metadata */}
        <div className="player-now">
          <button
            className="player-art-wrap player-art-btn"
            onClick={() => onOpenNowPlaying("none")}
            title="Expand Now Playing"
            aria-label="Expand Now Playing"
          >
            {song?.thumbnailUrl ? (
              <img src={song.thumbnailUrl} alt={song.title} className="player-art" />
            ) : null}
            <span className="player-art-expand-hint">
              <Maximize2 size={14} />
            </span>
          </button>
          <div className="player-track-info">
            <button
              className="player-track-title"
              style={{ textAlign: "left" }}
              onClick={() => onOpenNowPlaying("none")}
              title={song?.title ?? "Nothing playing"}
            >
              {song ? song.title : "Nothing playing"}
            </button>
            <div className="player-track-artist">
              {song ? (
                song.artists[0]?.browseId ? (
                  <button
                    className="track-artist-link"
                    onClick={() =>
                      onNavigate({
                        page: "artist",
                        browseId: song.artists[0].browseId!,
                        nameHint: song.artists[0].name,
                      })
                    }
                  >
                    {song.artistText}
                  </button>
                ) : (
                  song.artistText
                )
              ) : (
                "Pick a track from Home or press Ctrl+K"
              )}
            </div>
            {playback.streamInfo && (
              <div className="player-codec-tag">
                {playback.streamInfo.codec} • {playback.streamInfo.bitrateKbps} kbps
              </div>
            )}
          </div>
        </div>

        {/* Center: Transport + Thin Scrubber */}
        <div className="player-center">
          <div className="transport-row">
            <button
              className={`transport-btn ${playback.shuffle ? "active" : ""}`}
              onClick={() => api.toggleShuffle()}
              title="Shuffle (Alt+S)"
              aria-label="Toggle shuffle"
            >
              <Shuffle size={15} />
            </button>

            <button
              className="transport-btn"
              onClick={() => api.previousTrack()}
              disabled={!song}
              title="Previous (Ctrl+←)"
              aria-label="Previous track"
            >
              <SkipBack size={17} fill="currentColor" />
            </button>

            <button
              className="transport-play-btn"
              onClick={() => api.togglePlayPause()}
              disabled={!song}
              title="Play / Pause (Space)"
              aria-label={isPlaying ? "Pause" : "Play"}
            >
              {isLoading ? (
                <Loader2 size={18} className="spin" />
              ) : isPlaying ? (
                <Pause size={18} fill="currentColor" />
              ) : (
                <Play size={18} fill="currentColor" style={{ marginLeft: 2 }} />
              )}
            </button>

            <button
              className="transport-btn"
              onClick={() => api.nextTrack()}
              disabled={!playback.hasNext}
              title="Next (Ctrl+→)"
              aria-label="Next track"
            >
              <SkipForward size={17} fill="currentColor" />
            </button>

            <button
              className={`transport-btn ${playback.repeat !== "off" ? "active" : ""}`}
              onClick={() => api.cycleRepeat()}
              title={`Repeat: ${playback.repeat} (Alt+R)`}
              aria-label="Cycle repeat mode"
            >
              {playback.repeat === "one" ? <Repeat1 size={15} /> : <Repeat size={15} />}
            </button>
          </div>

          <div className="scrubber-row">
            <span className="time-label">{formatTimeMs(effectivePos)}</span>
            <input
              type="range"
              className="thin-slider"
              min={0}
              max={durationMs || 1}
              value={Math.min(effectivePos, durationMs || 1)}
              disabled={!song || durationMs === 0}
              aria-label="Seek track position"
              style={{
                background: `linear-gradient(to right, var(--nav-accent) ${pct}%, var(--subtle-fill) ${pct}%)`,
              }}
              onChange={(e) => setDraggingMs(Number(e.target.value))}
              onMouseUp={(e) => {
                const target = Number((e.target as HTMLInputElement).value);
                setDraggingMs(null);
                api.seekTo(target);
              }}
              onTouchEnd={(e) => {
                const target = Number((e.target as HTMLInputElement).value);
                setDraggingMs(null);
                api.seekTo(target);
              }}
            />
            <span className="time-label end">{formatTimeMs(durationMs)}</span>
          </div>
        </div>

        {/* Right: Lyrics, Mini Player, Volume, Queue */}
        <div className="player-right">
          <button
            className="transport-btn"
            onClick={() => onOpenNowPlaying("lyrics")}
            title="Lyrics (Ctrl+Alt+L)"
            aria-label="Open Lyrics"
          >
            <MessageSquareQuote size={16} />
          </button>

          {!queueOpen && (
            <button
              className="transport-btn"
              onClick={onEnterMiniPlayer}
              title="Mini Player (Ctrl+M)"
              aria-label="Open Mini Player"
            >
              <Minimize2 size={15} />
            </button>
          )}

          <div className="volume-group">
            <button
              className="transport-btn"
              onClick={() => api.toggleMute()}
              title="Mute / Unmute"
              aria-label="Toggle mute"
            >
              <VolumeIcon size={16} />
            </button>
            <input
              type="range"
              className="thin-slider"
              min={0}
              max={1}
              step={0.01}
              value={playback.muted ? 0 : playback.volume}
              aria-label="Volume"
              style={{
                background: `linear-gradient(to right, var(--fg) ${(playback.muted ? 0 : playback.volume) * 100}%, var(--subtle-fill) ${(playback.muted ? 0 : playback.volume) * 100}%)`,
              }}
              onChange={(e) => api.setVolume(Number(e.target.value))}
            />
          </div>

          <button
            className={`transport-btn ${queueOpen ? "active" : ""}`}
            onClick={onToggleQueue}
            title="Up Next Queue (Ctrl+Q)"
            aria-label="Toggle queue"
          >
            <ListMusic size={17} />
          </button>
        </div>
      </div>
    </div>
  );
}
