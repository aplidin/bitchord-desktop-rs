import { useCallback, useEffect, useMemo, useState } from "react";
import { api, DEFAULT_AUTOMIX, DEFAULT_EQUALIZER, isTauriRuntime } from "./api/tauri";
import type {
  AccountProfile,
  AppSettings,
  ArtworkPalette,
  DownloadEntry,
  DownloadProgress,
  LyricsData,
  NavRoute,
  Song,
  TrackMotionVisual,
  VideoStreamData,
  WindowsCapabilities,
} from "./api/types";
import { FloatingPlayer } from "./components/FloatingPlayer";
import { MiniPlayerView } from "./components/MiniPlayerView";
import { NowPlayingSheet } from "./components/NowPlayingSheet";
import { PipWindowView } from "./components/PipWindowView";
import { QueuePanel } from "./components/QueuePanel";
import { QuickSearchModal } from "./components/QuickSearchModal";
import { ShortcutsModal } from "./components/ShortcutsModal";
import { Sidebar } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { usePlayback } from "./hooks/usePlayback";
import { useShortcuts } from "./hooks/useShortcuts";
import { ArtistPage } from "./pages/ArtistPage";
import { CollectionPage } from "./pages/CollectionPage";
import { DownloadsPage } from "./pages/DownloadsPage";
import { ExplorePage } from "./pages/ExplorePage";
import { HomePage } from "./pages/HomePage";
import { LibraryPage } from "./pages/LibraryPage";
import { RadioPage } from "./pages/RadioPage";
import { ReplayPage } from "./pages/ReplayPage";
import { SearchPage } from "./pages/SearchPage";
import { SettingsPage } from "./pages/SettingsPage";
import { StudioPage } from "./pages/StudioPage";

const INITIAL_SETTINGS: AppSettings = {
  theme: "dark",
  playerStyle: "floating",
  playerLayout: "classic",
  blurEnabled: true,
  micaEnabled: true,
  meshGradientEnabled: true,
  sidebarCollapsed: false,
  volume: 0.85,
  audioQuality: "high",
  loudnessNormalization: true,
  autoplayEnabled: true,
  outputDevice: null,
  language: "en",
  region: "US",
  lyricsTranslationEnabled: false,
  lyricsTranslationLang: "es",
  lyricsRomanizationEnabled: false,
  lyricsFontScale: 1.0,
  lyricsOffsetMs: 0,
  discordRpcEnabled: false,
  musicVideoEnabled: true,
  preferredVideoHeight: 720,
  artistMotionEnabled: true,
  animatedArtworkEnabled: true,
  equalizer: DEFAULT_EQUALIZER,
  automix: DEFAULT_AUTOMIX,
  crossControlEnabled: false,
  crossControlPort: 47321,
};

const INITIAL_WIN_CAPS: WindowsCapabilities = {
  isWindows: false,
  isWindows11: false,
  supportsMica: false,
  systemDarkMode: true,
  buildNumber: 0,
};

const DEFAULT_PALETTE: ArtworkPalette = {
  colors: ["#2B1925", "#5B2435", "#1B253A", "#3C1E2E", "#1E1B2E", "#4C2232"],
  accent: "#FA586A",
  isDarkArt: true,
};

const EMPTY_ACCOUNT: AccountProfile = {
  signedIn: false,
  name: null,
  handle: null,
  avatarUrl: null,
  source: null,
};

export function App() {
  const { playback, displayPosMs } = usePlayback();

  const [settings, setSettings] = useState<AppSettings>(INITIAL_SETTINGS);
  const [winCaps, setWinCaps] = useState<WindowsCapabilities>(INITIAL_WIN_CAPS);
  const [autoRail, setAutoRail] = useState(() => window.innerWidth < 980);

  // Navigation history stack
  const [history, setHistory] = useState<NavRoute[]>([{ page: "home" }]);
  const [historyIndex, setHistoryIndex] = useState(0);
  const currentRoute = history[historyIndex];

  // Overlays & Modals
  const [queueOpen, setQueueOpen] = useState(false);
  const [quickSearchOpen, setQuickSearchOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [nowPlayingOpen, setNowPlayingOpen] = useState(false);
  const [nowPlayingInitialTab, setNowPlayingInitialTab] = useState<"none" | "lyrics" | "queue">("lyrics");
  const [miniPlayerOpen, setMiniPlayerOpen] = useState(false);
  const [pipOpen, setPipOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  // Phase 2 reactive state
  const [palette, setPalette] = useState<ArtworkPalette>(DEFAULT_PALETTE);
  const [lyrics, setLyrics] = useState<LyricsData | null>(null);
  const [lyricsLoading, setLyricsLoading] = useState(false);

  // Phase 4 Unified Video Engine & Motion Artwork state
  const [videoMode, setVideoMode] = useState(false);
  const [videoStream, setVideoStream] = useState<VideoStreamData | null>(null);
  const [videoLoading, setVideoLoading] = useState(false);
  const [trackMotion, setTrackMotion] = useState<TrackMotionVisual | null>(null);

  // Phase 3 SQLite Library, Account, and Offline Downloads state
  const [recentSongs, setRecentSongs] = useState<Song[]>([]);
  const [likedSongs, setLikedSongs] = useState<Song[]>([]);
  const [downloads, setDownloads] = useState<DownloadEntry[]>([]);
  const [activeDownloads, setActiveDownloads] = useState<DownloadProgress[]>([]);
  const [account, setAccount] = useState<AccountProfile>(EMPTY_ACCOUNT);

  const likedIds = useMemo(() => new Set(likedSongs.map((s) => s.videoId)), [likedSongs]);
  const downloadedIds = useMemo(
    () => new Set(downloads.map((d) => d.song.videoId)),
    [downloads],
  );

  const refreshLibraryState = useCallback(() => {
    api.getRecentSongs(50).then(setRecentSongs).catch(() => {});
    api.getLikedSongs().then(setLikedSongs).catch(() => {});
    api.listDownloads().then(setDownloads).catch(() => {});
    api.listActiveDownloads().then(setActiveDownloads).catch(() => {});
  }, []);

  useEffect(() => {
    api.getSettings().then(setSettings).catch(() => {});
    api.getWindowsCapabilities().then(setWinCaps).catch(() => {});
    api.getAccountProfile().then(setAccount).catch(() => {});
    refreshLibraryState();
  }, [refreshLibraryState]);

  // Subscribe to offline download progress events
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    api
      .subscribeDownloads((prog) => {
        if (!active) return;
        setActiveDownloads((prev) => {
          if (prog.status === "completed" || prog.status === "error") {
            return prev.filter((p) => p.videoId !== prog.videoId);
          }
          const exists = prev.some((p) => p.videoId === prog.videoId);
          return exists
            ? prev.map((p) => (p.videoId === prog.videoId ? prog : p))
            : [...prev, prog];
        });
        if (prog.status === "completed") {
          api.listDownloads().then(setDownloads).catch(() => {});
        }
      })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch(() => {});
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  // Responsive sidebar rail breakpoint matching DesktopSidebarWidthPolicy (980px)
  useEffect(() => {
    const onResize = () => setAutoRail(window.innerWidth < 980);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  // Apply theme & blur attributes to documentElement
  useEffect(() => {
    const resolvedTheme =
      settings.theme === "system"
        ? winCaps.systemDarkMode
          ? "dark"
          : "light"
        : settings.theme;
    document.documentElement.dataset.theme = resolvedTheme;
    document.documentElement.dataset.blur = settings.blurEnabled ? "on" : "off";
  }, [settings.theme, settings.blurEnabled, winCaps.systemDarkMode]);

  // Refresh recent history from SQLite whenever current track changes
  useEffect(() => {
    if (!playback.currentSong) return;
    api.getRecentSongs(50).then(setRecentSongs).catch(() => {});
  }, [playback.currentSong?.videoId]);

  // Extract artwork palette whenever track artwork changes
  useEffect(() => {
    const url = playback.currentSong?.thumbnailUrl;
    if (!url) {
      setPalette(DEFAULT_PALETTE);
      return;
    }
    let active = true;
    api
      .extractArtworkPalette(url)
      .then((p) => {
        if (active) setPalette(p);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [playback.currentSong?.thumbnailUrl]);

  // Fetch synchronized lyrics whenever track changes
  useEffect(() => {
    const song = playback.currentSong;
    if (!song) {
      setLyrics(null);
      setLyricsLoading(false);
      return;
    }
    let active = true;
    setLyricsLoading(true);
    api
      .fetchLyrics(
        song.videoId,
        song.title,
        song.artistText,
        song.albumName,
        playback.durationMs || (song.durationSecs ?? 0) * 1000,
      )
      .then((data) => {
        if (active) setLyrics(data);
      })
      .catch(() => {
        if (active) setLyrics(null);
      })
      .finally(() => {
        if (active) setLyricsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [playback.currentSong?.videoId]);

  // Phase 4: Fetch Apple Music Animated Album Artwork whenever track changes
  useEffect(() => {
    const song = playback.currentSong;
    if (!song || !settings.animatedArtworkEnabled) {
      setTrackMotion(null);
      return;
    }
    let active = true;
    api
      .fetchTrackMotion(song.videoId, song.title, song.artistText, song.albumName)
      .then((motion) => {
        if (active) setTrackMotion(motion);
      })
      .catch(() => {
        if (active) setTrackMotion(null);
      });
    return () => {
      active = false;
    };
  }, [playback.currentSong?.videoId, settings.animatedArtworkEnabled]);

  // Phase 4: Resolve synced Music Video stream when videoMode is active
  useEffect(() => {
    const song = playback.currentSong;
    if (
      !videoMode ||
      !settings.musicVideoEnabled ||
      !song ||
      song.videoId.startsWith("local:")
    ) {
      setVideoStream(null);
      setVideoLoading(false);
      if (!settings.musicVideoEnabled || song?.videoId.startsWith("local:")) {
        setVideoMode(false);
      }
      return;
    }
    let active = true;
    setVideoLoading(true);
    api
      .resolveMusicVideo(song.videoId, settings.preferredVideoHeight)
      .then((stream) => {
        if (active) setVideoStream(stream);
      })
      .catch(() => {
        if (active) setVideoStream(null);
      })
      .finally(() => {
        if (active) setVideoLoading(false);
      });
    return () => {
      active = false;
    };
  }, [
    videoMode,
    playback.currentSong?.videoId,
    settings.musicVideoEnabled,
    settings.preferredVideoHeight,
  ]);

  const showToast = useCallback((message: string) => {
    setToast(message);
    window.setTimeout(() => {
      setToast((cur) => (cur === message ? null : cur));
    }, 2600);
  }, []);

  const navigate = useCallback(
    (route: NavRoute) => {
      setHistory((prev) => {
        const sliced = prev.slice(0, historyIndex + 1);
        return [...sliced, route];
      });
      setHistoryIndex((i) => i + 1);
    },
    [historyIndex],
  );

  const goBack = useCallback(() => {
    setHistoryIndex((i) => Math.max(0, i - 1));
  }, []);

  const goForward = useCallback(() => {
    setHistoryIndex((i) => Math.min(history.length - 1, i + 1));
  }, [history.length]);

  const handleUpdateSettings = useCallback((next: AppSettings) => {
    setSettings(next);
    api.updateSettings(next).catch(() => {});
  }, []);

  const handlePlaySong = useCallback(
    (song: Song) => {
      api.playSong(song).catch((err) => showToast(`Could not play track: ${err}`));
    },
    [showToast],
  );

  const handleToggleLike = useCallback(
    async (song: Song) => {
      try {
        const liked = await api.toggleLikeSong(song);
        const updated = await api.getLikedSongs();
        setLikedSongs(updated);
        showToast(liked ? `Liked "${song.title}"` : `Removed "${song.title}" from Liked Songs`);
      } catch (err) {
        showToast(`Could not update like: ${err}`);
      }
    },
    [showToast],
  );

  const handleDownload = useCallback(
    async (song: Song) => {
      try {
        await api.startDownload(song);
        showToast(`Downloading "${song.title}" for offline playback…`);
        if (!isTauriRuntime()) {
          api.listDownloads().then(setDownloads).catch(() => {});
        }
      } catch (err) {
        showToast(`Download error: ${err}`);
      }
    },
    [showToast],
  );

  const openNowPlaying = useCallback((tab: "none" | "lyrics" | "queue" = "none") => {
    setNowPlayingInitialTab(tab);
    setNowPlayingOpen(true);
  }, []);

  const toggleMiniPlayer = useCallback(
    async (enable?: boolean) => {
      const next = enable ?? !miniPlayerOpen;
      if (next && pipOpen) {
        setPipOpen(false);
        await api.setPipMode(false).catch(() => {});
      }
      setMiniPlayerOpen(next);
      if (next) {
        setNowPlayingOpen(false);
        setQuickSearchOpen(false);
        setShortcutsOpen(false);
      }
      await api.setMiniPlayerMode(next).catch(() => {});
    },
    [miniPlayerOpen, pipOpen],
  );

  const togglePip = useCallback(
    async (enable?: boolean) => {
      const next = enable ?? !pipOpen;
      if (next && miniPlayerOpen) {
        setMiniPlayerOpen(false);
        await api.setMiniPlayerMode(false).catch(() => {});
      }
      setPipOpen(next);
      if (next) {
        setNowPlayingOpen(false);
        setQuickSearchOpen(false);
        setShortcutsOpen(false);
      }
      await api.setPipMode(next).catch(() => {});
    },
    [miniPlayerOpen, pipOpen],
  );

  const handleToggleVideoMode = useCallback(() => {
    if (!settings.musicVideoEnabled) {
      showToast("Music Videos are disabled in Settings");
      return;
    }
    setVideoMode((v) => !v);
  }, [settings.musicVideoEnabled, showToast]);

  const handleSelectVideoHeight = useCallback(
    (height: number) => {
      handleUpdateSettings({ ...settings, preferredVideoHeight: height });
    },
    [handleUpdateSettings, settings],
  );

  const shortcutHandlers = useMemo(
    () => ({
      onQuickSearch: () => {
        setShortcutsOpen(false);
        setQuickSearchOpen((v) => !v);
      },
      onToggleShortcuts: () => {
        setQuickSearchOpen(false);
        setShortcutsOpen((v) => !v);
      },
      onPlayPause: () => {
        api.togglePlayPause().catch(() => {});
      },
      onNext: () => {
        api.nextTrack().catch(() => {});
      },
      onPrevious: () => {
        api.previousTrack().catch(() => {});
      },
      onSeekDelta: (deltaMs: number) => {
        api.seekTo(Math.max(0, displayPosMs + deltaMs)).catch(() => {});
      },
      onVolumeDelta: (delta: number) => {
        api.setVolume(Math.min(1, Math.max(0, playback.volume + delta))).catch(() => {});
      },
      onToggleShuffle: () => {
        api.toggleShuffle().catch(() => {});
      },
      onCycleRepeat: () => {
        api.cycleRepeat().catch(() => {});
      },
      onGoHome: () => {
        setNowPlayingOpen(false);
        navigate({ page: "home" });
      },
      onGoSearch: () => {
        setNowPlayingOpen(false);
        navigate({ page: "search" });
      },
      onToggleQueue: () => setQueueOpen((v) => !v),
      onToggleLyrics: () => {
        if (nowPlayingOpen) {
          setNowPlayingOpen(false);
        } else {
          openNowPlaying("lyrics");
        }
      },
      onToggleMiniPlayer: () => {
        toggleMiniPlayer();
      },
      onTogglePip: () => {
        togglePip();
      },
      onEscape: () => {
        if (quickSearchOpen) setQuickSearchOpen(false);
        else if (shortcutsOpen) setShortcutsOpen(false);
        else if (nowPlayingOpen) setNowPlayingOpen(false);
        else if (pipOpen) togglePip(false);
      },
      modalOpen: quickSearchOpen || shortcutsOpen,
    }),
    [
      displayPosMs,
      navigate,
      nowPlayingOpen,
      openNowPlaying,
      pipOpen,
      playback.volume,
      quickSearchOpen,
      shortcutsOpen,
      toggleMiniPlayer,
      togglePip,
    ],
  );

  useShortcuts(shortcutHandlers);

  if (miniPlayerOpen && isTauriRuntime()) {
    return (
      <MiniPlayerView
        playback={playback}
        displayPosMs={displayPosMs}
        palette={palette}
        lyrics={lyrics}
        lyricsOffsetMs={settings.lyricsOffsetMs}
        onExitMiniPlayer={() => toggleMiniPlayer(false)}
      />
    );
  }

  if (pipOpen && isTauriRuntime()) {
    return (
      <PipWindowView
        playback={playback}
        displayPosMs={displayPosMs}
        palette={palette}
        videoMode={videoMode}
        videoStream={videoStream}
        trackMotion={trackMotion}
        onToggleVideoMode={handleToggleVideoMode}
        onExitPip={() => togglePip(false)}
      />
    );
  }

  const sidebarCollapsed = settings.sidebarCollapsed || autoRail;
  const micaActive =
    winCaps.supportsMica && settings.micaEnabled && settings.theme !== "pitchBlack";
  const currentVideoId = playback.currentSong?.videoId ?? null;
  const isPlaying = playback.status === "playing";

  return (
    <div
      className={`app-shell ${sidebarCollapsed ? "sidebar-rail" : ""} ${
        micaActive ? "mica-active" : ""
      }`}
    >
      <Sidebar
        currentPage={currentRoute.page}
        collapsed={sidebarCollapsed}
        account={account}
        downloadCount={downloads.length}
        onToggleCollapse={() =>
          handleUpdateSettings({ ...settings, sidebarCollapsed: !settings.sidebarCollapsed })
        }
        onNavigate={navigate}
        onOpenShortcuts={() => setShortcutsOpen(true)}
      />

      <div className="main-column">
        <TitleBar
          canGoBack={historyIndex > 0}
          canGoForward={historyIndex < history.length - 1}
          onBack={goBack}
          onForward={goForward}
          onOpenQuickSearch={() => setQuickSearchOpen(true)}
          onOpenNowPlaying={openNowPlaying}
          playerStyle={settings.playerStyle}
          playback={playback}
          displayPosMs={displayPosMs}
          queueOpen={queueOpen}
          onToggleQueue={() => setQueueOpen((v) => !v)}
        />

        <div className="workspace-body">
          <main
            className={`content-scroll ${
              settings.playerStyle === "topBar" ? "top-player-active" : ""
            }`}
          >
            {playback.errorMessage && (
              <div className="error-banner">
                <span>Playback error: {playback.errorMessage}</span>
              </div>
            )}

            {currentRoute.page === "home" && (
              <HomePage
                currentVideoId={currentVideoId}
                onNavigate={navigate}
                onPlaySong={handlePlaySong}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "explore" && (
              <ExplorePage
                currentVideoId={currentVideoId}
                onNavigate={navigate}
                onPlaySong={handlePlaySong}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "search" && (
              <SearchPage
                initialQuery={currentRoute.initialQuery}
                currentVideoId={currentVideoId}
                isPlaying={isPlaying}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onNavigate={navigate}
                onPlaySong={handlePlaySong}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "radio" && <RadioPage onToast={showToast} />}
            {currentRoute.page === "library" && (
              <LibraryPage
                recentSongs={recentSongs}
                likedSongs={likedSongs}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                currentVideoId={currentVideoId}
                isPlaying={isPlaying}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onNavigate={navigate}
                onPlaySong={handlePlaySong}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "downloads" && (
              <DownloadsPage
                downloads={downloads}
                activeDownloads={activeDownloads}
                currentVideoId={currentVideoId}
                onRefresh={refreshLibraryState}
                onPlaySong={handlePlaySong}
                onNavigate={navigate}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "replay" && (
              <ReplayPage
                currentVideoId={currentVideoId}
                onPlaySong={handlePlaySong}
                onNavigate={navigate}
              />
            )}
            {currentRoute.page === "studio" && (
              <StudioPage
                settings={settings}
                playback={playback}
                onUpdateSettings={handleUpdateSettings}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "collection" && (
              <CollectionPage
                browseId={currentRoute.browseId}
                params={currentRoute.params}
                titleHint={currentRoute.titleHint}
                currentVideoId={currentVideoId}
                isPlaying={isPlaying}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onNavigate={navigate}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "artist" && (
              <ArtistPage
                browseId={currentRoute.browseId}
                nameHint={currentRoute.nameHint}
                currentVideoId={currentVideoId}
                isPlaying={isPlaying}
                artistMotionEnabled={settings.artistMotionEnabled}
                likedIds={likedIds}
                downloadedIds={downloadedIds}
                onToggleLike={handleToggleLike}
                onDownload={handleDownload}
                onNavigate={navigate}
                onPlaySong={handlePlaySong}
                onToast={showToast}
              />
            )}
            {currentRoute.page === "settings" && (
              <SettingsPage
                settings={settings}
                winCaps={winCaps}
                account={account}
                onAccountChanged={setAccount}
                onLibraryChanged={refreshLibraryState}
                onUpdateSettings={handleUpdateSettings}
                onOpenShortcuts={() => setShortcutsOpen(true)}
                onToast={showToast}
              />
            )}
          </main>

          {queueOpen && (
            <QueuePanel queue={playback.queue} onClose={() => setQueueOpen(false)} />
          )}
        </div>

        {settings.playerStyle === "floating" && !miniPlayerOpen && !pipOpen && (
          <FloatingPlayer
            playback={playback}
            displayPosMs={displayPosMs}
            queueOpen={queueOpen}
            onToggleQueue={() => setQueueOpen((v) => !v)}
            onOpenNowPlaying={openNowPlaying}
            onEnterMiniPlayer={() => toggleMiniPlayer(true)}
            onNavigate={navigate}
          />
        )}
      </div>

      {nowPlayingOpen && (
        <NowPlayingSheet
          playback={playback}
          displayPosMs={displayPosMs}
          palette={palette}
          lyrics={lyrics}
          lyricsLoading={lyricsLoading}
          settings={settings}
          initialTab={nowPlayingInitialTab}
          videoMode={videoMode}
          videoStream={videoStream}
          videoLoading={videoLoading}
          trackMotion={trackMotion}
          onToggleVideoMode={handleToggleVideoMode}
          onSelectVideoHeight={handleSelectVideoHeight}
          onEnterPip={() => togglePip(true)}
          onUpdateSettings={handleUpdateSettings}
          onClose={() => setNowPlayingOpen(false)}
          onEnterMiniPlayer={() => toggleMiniPlayer(true)}
          onNavigate={navigate}
        />
      )}

      {miniPlayerOpen && !isTauriRuntime() && (
        <MiniPlayerView
          playback={playback}
          displayPosMs={displayPosMs}
          palette={palette}
          lyrics={lyrics}
          lyricsOffsetMs={settings.lyricsOffsetMs}
          onExitMiniPlayer={() => toggleMiniPlayer(false)}
        />
      )}

      {pipOpen && !isTauriRuntime() && (
        <PipWindowView
          playback={playback}
          displayPosMs={displayPosMs}
          palette={palette}
          videoMode={videoMode}
          videoStream={videoStream}
          trackMotion={trackMotion}
          onToggleVideoMode={handleToggleVideoMode}
          onExitPip={() => togglePip(false)}
        />
      )}

      {quickSearchOpen && (
        <QuickSearchModal
          onClose={() => setQuickSearchOpen(false)}
          onNavigate={navigate}
          onPlaySong={handlePlaySong}
        />
      )}

      {shortcutsOpen && <ShortcutsModal onClose={() => setShortcutsOpen(false)} />}

      {toast && (
        <div
          style={{
            position: "fixed",
            bottom: settings.playerStyle === "floating" ? 106 : 24,
            left: "50%",
            transform: "translateX(-50%)",
            padding: "9px 16px",
            borderRadius: "var(--radius-pill)",
            background: "var(--card-fill)",
            border: "1px solid var(--card-edge)",
            boxShadow: "var(--shadow-card)",
            fontSize: 13,
            fontWeight: 500,
            zIndex: 160,
          }}
        >
          {toast}
        </div>
      )}
    </div>
  );
}
