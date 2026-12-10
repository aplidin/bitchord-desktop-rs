import { useEffect, useState } from "react";
import {
  ChevronLeft,
  ChevronRight,
  ListMusic,
  Loader2,
  MessageSquareQuote,
  Pause,
  Play,
  Search,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import { api, formatTimeMs } from "../api/tauri";
import type { PlaybackSnapshot, PlayerBarStyle } from "../api/types";
import { WinCloseIcon, WinMaximizeIcon, WinMinimizeIcon } from "./Icons";

interface TitleBarProps {
  canGoBack: boolean;
  canGoForward: boolean;
  onBack: () => void;
  onForward: () => void;
  onOpenQuickSearch: () => void;
  onOpenNowPlaying: (tab?: "none" | "lyrics" | "queue") => void;
  playerStyle: PlayerBarStyle;
  playback: PlaybackSnapshot;
  displayPosMs: number;
  queueOpen: boolean;
  onToggleQueue: () => void;
}

export function TitleBar({
  canGoBack,
  canGoForward,
  onBack,
  onForward,
  onOpenQuickSearch,
  onOpenNowPlaying,
  playerStyle,
  playback,
  displayPosMs,
  queueOpen,
  onToggleQueue,
}: TitleBarProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    api.windowControls.isMaximized().then(setMaximized).catch(() => {});
  }, []);

  const handleToggleMax = async () => {
    await api.windowControls.toggleMaximize();
    const state = await api.windowControls.isMaximized().catch(() => !maximized);
    setMaximized(state);
  };

  const song = playback.currentSong;
  const isPlaying = playback.status === "playing";
  const isLoading = playback.status === "loading";

  return (
    <header
      className={`titlebar ${playerStyle === "topBar" ? "top-player-mode" : ""}`}
      data-tauri-drag-region
    >
      <div className="titlebar-left" data-tauri-drag-region>
        <button
          className="history-btn"
          onClick={onBack}
          disabled={!canGoBack}
          title="Back"
          aria-label="Go back"
        >
          <ChevronLeft size={18} />
        </button>
        <button
          className="history-btn"
          onClick={onForward}
          disabled={!canGoForward}
          title="Forward"
          aria-label="Go forward"
        >
          <ChevronRight size={18} />
        </button>
      </div>

      <div className="titlebar-center" data-tauri-drag-region>
        {playerStyle === "topBar" ? (
          <div className="top-player-strip">
            <div className="transport-row" style={{ gap: 6 }}>
              <button
                className="transport-btn"
                onClick={() => api.previousTrack()}
                disabled={!song}
                title="Previous (Ctrl+←)"
              >
                <SkipBack size={16} />
              </button>
              <button
                className="transport-play-btn"
                style={{ width: 30, height: 30 }}
                onClick={() => api.togglePlayPause()}
                disabled={!song}
                title="Play / Pause (Space)"
              >
                {isLoading ? (
                  <Loader2 size={15} className="spin" />
                ) : isPlaying ? (
                  <Pause size={15} fill="currentColor" />
                ) : (
                  <Play size={15} fill="currentColor" style={{ marginLeft: 1 }} />
                )}
              </button>
              <button
                className="transport-btn"
                onClick={() => api.nextTrack()}
                disabled={!playback.hasNext}
                title="Next (Ctrl+→)"
              >
                <SkipForward size={16} />
              </button>
            </div>

            <div className="top-player-card">
              <button
                onClick={() => onOpenNowPlaying("none")}
                title="Open Now Playing"
                style={{ display: "flex", alignItems: "center" }}
              >
                {song?.thumbnailUrl ? (
                  <img src={song.thumbnailUrl} alt="" className="track-thumb-sm" style={{ width: 30, height: 30 }} />
                ) : (
                  <div className="track-thumb-sm" style={{ width: 30, height: 30 }} />
                )}
              </button>
              <div
                className="player-track-info"
                style={{ flex: 1, cursor: "pointer" }}
                onClick={() => onOpenNowPlaying("none")}
              >
                <div className="player-track-title" style={{ fontSize: 12.5 }}>
                  {song ? song.title : "BitChord"}
                </div>
                <div className="player-track-artist" style={{ fontSize: 11 }}>
                  {song ? `${song.artistText} • ${formatTimeMs(displayPosMs)} / ${formatTimeMs(playback.durationMs)}` : "Ready to play"}
                </div>
              </div>
              <button
                className="micro-icon-btn"
                onClick={() => onOpenNowPlaying("lyrics")}
                title="Lyrics (Ctrl+Alt+L)"
              >
                <MessageSquareQuote size={15} />
              </button>
              <button
                className="micro-icon-btn"
                onClick={() => api.toggleMute()}
                title="Mute / Unmute"
              >
                {playback.muted || playback.volume === 0 ? <VolumeX size={15} /> : <Volume2 size={15} />}
              </button>
              <button
                className={`micro-icon-btn ${queueOpen ? "active" : ""}`}
                onClick={onToggleQueue}
                title="Up Next Queue (Ctrl+Q)"
                style={queueOpen ? { color: "var(--nav-accent)" } : undefined}
              >
                <ListMusic size={15} />
              </button>
            </div>

            <button
              className="micro-icon-btn"
              onClick={onOpenQuickSearch}
              title="Quick Search (Ctrl+K)"
            >
              <Search size={16} />
            </button>
          </div>
        ) : (
          <button
            className="quick-search-pill"
            onClick={onOpenQuickSearch}
            title="Quick Search (Ctrl+K)"
          >
            <Search size={14} />
            <span>Search songs, albums, artists…</span>
            <kbd>Ctrl K</kbd>
          </button>
        )}
      </div>

      <div className="titlebar-right">
        <button
          className="win-caption-btn"
          onClick={() => api.windowControls.minimize()}
          aria-label="Minimize"
          title="Minimize"
        >
          <WinMinimizeIcon />
        </button>
        <button
          className="win-caption-btn"
          onClick={handleToggleMax}
          aria-label={maximized ? "Restore" : "Maximize"}
          title={maximized ? "Restore" : "Maximize"}
        >
          <WinMaximizeIcon maximized={maximized} />
        </button>
        <button
          className="win-caption-btn close"
          onClick={() => api.windowControls.close()}
          aria-label="Close"
          title="Close"
        >
          <WinCloseIcon />
        </button>
      </div>
    </header>
  );
}
