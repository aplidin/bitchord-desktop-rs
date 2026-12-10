import { useState } from "react";
import {
  ChevronDown,
  Columns2,
  Film,
  ListMusic,
  Loader2,
  MessageSquareQuote,
  Minimize2,
  Music,
  Pause,
  PictureInPicture2,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Sparkles,
  Square,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import { api, formatTimeMs } from "../api/tauri";
import type {
  AppSettings,
  ArtworkPalette,
  LyricsData,
  NavRoute,
  PlaybackSnapshot,
  TrackMotionVisual,
  VideoStreamData,
} from "../api/types";
import { LyricsView } from "./LyricsView";
import { MeshGradientCanvas } from "./MeshGradientCanvas";
import { UnifiedVideoSurface } from "./UnifiedVideoSurface";

interface NowPlayingSheetProps {
  playback: PlaybackSnapshot;
  displayPosMs: number;
  palette: ArtworkPalette;
  lyrics: LyricsData | null;
  lyricsLoading: boolean;
  settings: AppSettings;
  initialTab: "none" | "lyrics" | "queue";
  videoMode: boolean;
  videoStream: VideoStreamData | null;
  videoLoading: boolean;
  trackMotion: TrackMotionVisual | null;
  onToggleVideoMode: () => void;
  onSelectVideoHeight: (height: number) => void;
  onEnterPip: () => void;
  onUpdateSettings: (next: AppSettings) => void;
  onClose: () => void;
  onEnterMiniPlayer: () => void;
  onNavigate: (route: NavRoute) => void;
}

export function NowPlayingSheet({
  playback,
  displayPosMs,
  palette,
  lyrics,
  lyricsLoading,
  settings,
  initialTab,
  videoMode,
  videoStream,
  videoLoading,
  trackMotion,
  onToggleVideoMode,
  onSelectVideoHeight,
  onEnterPip,
  onUpdateSettings,
  onClose,
  onEnterMiniPlayer,
  onNavigate,
}: NowPlayingSheetProps) {
  const [sideTab, setSideTab] = useState<"none" | "lyrics" | "queue">(
    settings.playerLayout === "classic" && initialTab === "none" ? "lyrics" : initialTab,
  );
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

  const isCenteredSingle = settings.playerLayout === "centered" && sideTab === "none";
  const curIdx = playback.queue.currentIndex ?? -1;
  const upcoming = curIdx >= 0 ? playback.queue.entries.slice(curIdx + 1) : [];

  const toggleTab = (tab: "lyrics" | "queue") => {
    setSideTab((prev) => (prev === tab ? "none" : tab));
  };

  const toggleLayout = () => {
    const next = settings.playerLayout === "classic" ? "centered" : "classic";
    onUpdateSettings({ ...settings, playerLayout: next });
    if (next === "centered") {
      setSideTab("none");
    } else if (sideTab === "none") {
      setSideTab("lyrics");
    }
  };

  const VolumeIcon =
    playback.muted || playback.volume === 0
      ? VolumeX
      : playback.volume < 0.5
        ? Volume1
        : Volume2;

  const showAnimatedArt =
    !videoMode && settings.animatedArtworkEnabled && Boolean(trackMotion?.videoUrl);

  return (
    <div className="np-sheet" role="dialog" aria-modal="true" aria-label="Now Playing">
      {/* Dynamic Mesh Gradient Background */}
      {settings.meshGradientEnabled ? (
        <MeshGradientCanvas colors={palette.colors} animate={isPlaying} />
      ) : (
        <div className="np-solid-bg" />
      )}

      {/* Top Window Bar */}
      <header className="np-topbar" data-tauri-drag-region>
        <button className="np-pill-btn" onClick={onClose} title="Close Now Playing (Esc)">
          <ChevronDown size={18} />
          <span>Back</span>
        </button>

        {/* Audio / Music Video Switcher */}
        {settings.musicVideoEnabled && song && !song.videoId.startsWith("local:") && (
          <div className="np-mode-switch" role="group" aria-label="Playback media mode">
            <button
              className={`np-mode-opt ${!videoMode ? "active" : ""}`}
              onClick={() => {
                if (videoMode) onToggleVideoMode();
              }}
            >
              <Music size={13} />
              <span>Song</span>
            </button>
            <button
              className={`np-mode-opt ${videoMode ? "active" : ""}`}
              onClick={() => {
                if (!videoMode) onToggleVideoMode();
              }}
            >
              {videoLoading ? <Loader2 size={13} className="spin" /> : <Film size={13} />}
              <span>Video</span>
            </button>
            {videoMode && videoStream && videoStream.availableHeights.length > 0 && (
              <select
                className="np-res-select"
                value={videoStream.height}
                onChange={(e) => onSelectVideoHeight(Number(e.target.value))}
                aria-label="Video resolution"
              >
                {videoStream.availableHeights.map((h) => (
                  <option key={h} value={h}>
                    {h}p
                  </option>
                ))}
              </select>
            )}
          </div>
        )}

        <div className="np-topbar-actions">
          <button
            className="np-pill-btn"
            onClick={toggleLayout}
            title={`Switch to ${settings.playerLayout === "classic" ? "Centered" : "Classic"} layout`}
          >
            {settings.playerLayout === "classic" ? <Square size={14} /> : <Columns2 size={14} />}
            <span>{settings.playerLayout === "classic" ? "Classic" : "Centered"}</span>
          </button>

          <button
            className={`np-pill-btn ${sideTab === "lyrics" ? "active" : ""}`}
            onClick={() => toggleTab("lyrics")}
            title="Lyrics (Ctrl+Alt+L)"
          >
            <MessageSquareQuote size={15} />
            <span>Lyrics</span>
          </button>

          <button
            className={`np-pill-btn ${sideTab === "queue" ? "active" : ""}`}
            onClick={() => toggleTab("queue")}
            title="Up Next Queue"
          >
            <ListMusic size={15} />
            <span>Queue</span>
          </button>

          <button
            className="np-pill-btn"
            onClick={onEnterPip}
            title="Picture-in-Picture (Ctrl+P)"
          >
            <PictureInPicture2 size={14} />
            <span>PiP</span>
          </button>

          <button
            className="np-pill-btn"
            onClick={onEnterMiniPlayer}
            title="Mini Player (Ctrl+M)"
          >
            <Minimize2 size={14} />
            <span>Mini</span>
          </button>
        </div>
      </header>

      {/* Body: Classic Split or Centered-to-Split */}
      <div className={`np-body ${isCenteredSingle ? "centered-single" : "split-view"}`}>
        {/* Left / Center Artwork, Music Video & Transport Column */}
        <div className={`np-player-col ${videoMode ? "video-active" : ""}`}>
          <div
            className={`np-art-stage ${isPlaying ? "playing" : "paused"} ${
              videoMode ? "video-stage" : ""
            }`}
          >
            {videoMode ? (
              videoStream?.url ? (
                <UnifiedVideoSurface
                  src={videoStream.url}
                  posterUrl={song?.thumbnailUrl}
                  loop={false}
                  isPlaying={isPlaying}
                  syncPositionMs={effectivePos}
                  className="np-art-img"
                  objectFit="contain"
                />
              ) : (
                <div className="np-video-fallback">
                  {song?.thumbnailUrl && (
                    <img
                      src={song.thumbnailUrl}
                      alt=""
                      className="np-art-img"
                      style={{ opacity: 0.35, position: "absolute", inset: 0 }}
                    />
                  )}
                  <div style={{ position: "relative", textAlign: "center", padding: 16 }}>
                    {videoLoading ? (
                      <>
                        <Loader2 size={28} className="spin" />
                        <div style={{ marginTop: 8, fontSize: 13 }}>Resolving Music Video…</div>
                      </>
                    ) : (
                      <>
                        <Film size={28} />
                        <div style={{ marginTop: 8, fontSize: 13, fontWeight: 600 }}>
                          {videoStream
                            ? `Video stream ready (${videoStream.height}p • ${videoStream.clientName})`
                            : "No video stream available for this track"}
                        </div>
                      </>
                    )}
                  </div>
                </div>
              )
            ) : showAnimatedArt ? (
              <>
                <UnifiedVideoSurface
                  src={trackMotion!.videoUrl}
                  posterUrl={trackMotion?.previewUrl ?? song?.thumbnailUrl}
                  loop={true}
                  isPlaying={isPlaying}
                  className="np-art-img"
                  objectFit="cover"
                />
                <span className="np-motion-badge">
                  <Sparkles size={11} />
                  <span>Motion</span>
                </span>
              </>
            ) : song?.thumbnailUrl ? (
              <img src={song.thumbnailUrl} alt={song.title} className="np-art-img" />
            ) : (
              <div className="np-art-placeholder" />
            )}
          </div>

          <div className="np-meta-block">
            <div className="np-title">{song ? song.title : "Nothing playing"}</div>
            <div className="np-artist">
              {song ? (
                song.artists[0]?.browseId ? (
                  <button
                    className="np-artist-link"
                    onClick={() => {
                      onClose();
                      onNavigate({
                        page: "artist",
                        browseId: song.artists[0].browseId!,
                        nameHint: song.artists[0].name,
                      });
                    }}
                  >
                    {song.artistText}
                  </button>
                ) : (
                  song.artistText
                )
              ) : (
                "Select a song to start listening"
              )}
            </div>
            {playback.streamInfo && (
              <div className="np-codec-badge">
                {playback.streamInfo.codec} • {playback.streamInfo.bitrateKbps} kbps •{" "}
                {(playback.streamInfo.sampleRate / 1000).toFixed(1)} kHz
                {videoMode && videoStream ? ` • Video ${videoStream.height}p` : ""}
              </div>
            )}
          </div>

          {/* Scrubber */}
          <div className="np-scrubber">
            <input
              type="range"
              className="thin-slider np-slider"
              min={0}
              max={durationMs || 1}
              value={Math.min(effectivePos, durationMs || 1)}
              disabled={!song || durationMs === 0}
              aria-label="Track progress"
              style={{
                background: `linear-gradient(to right, #ffffff ${pct}%, rgba(255,255,255,0.22) ${pct}%)`,
              }}
              onChange={(e) => setDraggingMs(Number(e.target.value))}
              onMouseUp={(e) => {
                const t = Number((e.target as HTMLInputElement).value);
                setDraggingMs(null);
                api.seekTo(t);
              }}
            />
            <div className="np-time-row">
              <span>{formatTimeMs(effectivePos)}</span>
              <span>-{formatTimeMs(Math.max(0, durationMs - effectivePos))}</span>
            </div>
          </div>

          {/* Main Transport Controls */}
          <div className="np-transport">
            <button
              className={`np-icon-btn ${playback.shuffle ? "active" : ""}`}
              onClick={() => api.toggleShuffle()}
              title="Shuffle (Alt+S)"
            >
              <Shuffle size={18} />
            </button>
            <button
              className="np-icon-btn"
              onClick={() => api.previousTrack()}
              disabled={!song}
              title="Previous"
            >
              <SkipBack size={24} fill="currentColor" />
            </button>
            <button
              className="np-play-fab"
              onClick={() => api.togglePlayPause()}
              disabled={!song}
              aria-label={isPlaying ? "Pause" : "Play"}
            >
              {isLoading ? (
                <Loader2 size={26} className="spin" />
              ) : isPlaying ? (
                <Pause size={26} fill="currentColor" />
              ) : (
                <Play size={26} fill="currentColor" style={{ marginLeft: 3 }} />
              )}
            </button>
            <button
              className="np-icon-btn"
              onClick={() => api.nextTrack()}
              disabled={!playback.hasNext}
              title="Next"
            >
              <SkipForward size={24} fill="currentColor" />
            </button>
            <button
              className={`np-icon-btn ${playback.repeat !== "off" ? "active" : ""}`}
              onClick={() => api.cycleRepeat()}
              title={`Repeat: ${playback.repeat}`}
            >
              {playback.repeat === "one" ? <Repeat1 size={18} /> : <Repeat size={18} />}
            </button>
          </div>

          {/* Volume Bar */}
          <div className="np-volume">
            <button className="np-icon-btn" onClick={() => api.toggleMute()} aria-label="Toggle mute">
              <VolumeIcon size={17} />
            </button>
            <input
              type="range"
              className="thin-slider np-slider"
              min={0}
              max={1}
              step={0.01}
              value={playback.muted ? 0 : playback.volume}
              aria-label="Volume"
              style={{
                background: `linear-gradient(to right, #ffffff ${(playback.muted ? 0 : playback.volume) * 100}%, rgba(255,255,255,0.22) ${(playback.muted ? 0 : playback.volume) * 100}%)`,
              }}
              onChange={(e) => api.setVolume(Number(e.target.value))}
            />
          </div>
        </div>

        {/* Right Panel (Lyrics or Queue) */}
        {sideTab !== "none" && (
          <div className="np-side-col">
            {sideTab === "lyrics" ? (
              <LyricsView
                lyrics={lyrics}
                loading={lyricsLoading}
                positionMs={effectivePos}
                settings={settings}
                onUpdateSettings={onUpdateSettings}
                onSeek={(ms) => api.seekTo(ms)}
              />
            ) : (
              <div className="np-queue-panel">
                <div className="np-queue-head">
                  <strong>Up Next ({upcoming.length})</strong>
                  {upcoming.length > 0 && (
                    <button
                      className="lyrics-chip-btn"
                      onClick={() => api.queueClearUpcoming()}
                    >
                      Clear
                    </button>
                  )}
                </div>
                <div className="np-queue-scroll">
                  {upcoming.length === 0 ? (
                    <div className="lyrics-empty">
                      <span>Queue is empty</span>
                    </div>
                  ) : (
                    upcoming.map((entry, offset) => {
                      const realIdx = curIdx + 1 + offset;
                      return (
                        <div
                          key={entry.uid}
                          className="np-queue-row"
                          onClick={() => api.queueJumpTo(realIdx)}
                        >
                          {entry.song.thumbnailUrl ? (
                            <img src={entry.song.thumbnailUrl} alt="" className="track-thumb-sm" />
                          ) : (
                            <div className="track-thumb-sm" />
                          )}
                          <div className="track-meta" style={{ flex: 1 }}>
                            <div className="track-title" style={{ color: "#ffffff" }}>
                              {entry.song.title}
                            </div>
                            <div className="track-artist" style={{ color: "rgba(255,255,255,0.65)" }}>
                              {entry.song.artistText}
                            </div>
                          </div>
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
