import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AccountProfile,
  AppSettings,
  AppleArtistMotion,
  ArtistPageData,
  ArtworkPalette,
  AudioDeviceInfo,
  AutoMixSettings,
  AutoMixStatus,
  BrowserProfileInfo,
  CollectionPageData,
  CrossControlStatus,
  DiscordStatus,
  DownloadEntry,
  DownloadProgress,
  EqualizerPreset,
  EqualizerSettings,
  HomePageData,
  JsModuleInfo,
  JsModuleRunResult,
  ListenTogetherStatus,
  LocalFolderInfo,
  LocalPlaylist,
  LocalTrackEntry,
  LyricsData,
  LyricsTransformResult,
  PlaybackSnapshot,
  ReplayPeriod,
  ReplayStats,
  ScrobbleConfig,
  ScrobbleStatus,
  SearchFilter,
  SearchResultData,
  SearchSuggestionsData,
  ShelfItem,
  Song,
  SpotifyImportResult,
  TrackMotionVisual,
  VideoStreamData,
  WindowsCapabilities,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function shelfItemToSong(item: ShelfItem): Song | null {
  if (!item.videoId) return null;
  return {
    videoId: item.videoId,
    title: item.title,
    artists: item.artists,
    artistText:
      item.artists.length > 0
        ? item.artists.map((a) => a.name).join(", ")
        : item.subtitle,
    albumName: null,
    albumBrowseId: null,
    durationSecs: item.durationSecs,
    durationText: item.durationText,
    thumbnailUrl: item.thumbnailUrl,
    isExplicit: item.isExplicit,
    isVideo: item.kind === "video",
  };
}

export function formatTimeMs(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const hrs = Math.floor(totalSec / 3600);
  const mins = Math.floor((totalSec % 3600) / 60);
  const secs = totalSec % 60;
  if (hrs > 0) {
    return `${hrs}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  }
  return `${mins}:${String(secs).padStart(2, "0")}`;
}

// ---------------------------------------------------------------------------
// Browser-only preview fallback (when viewing Vite dev server outside Tauri)
// ---------------------------------------------------------------------------

export const DEFAULT_EQUALIZER: EqualizerSettings = {
  enabled: false,
  preset: "Flat",
  preampDb: 0,
  bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  bassBoostDb: 0,
  stereoWidth: 1.0,
};

export const DEFAULT_AUTOMIX: AutoMixSettings = {
  enabled: false,
  transitionSecs: 6.0,
  beatmatchEnabled: true,
  bassSwapEnabled: true,
  harmonicPriority: true,
};

const DEFAULT_SETTINGS: AppSettings = {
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

const PREVIEW_SONGS: Song[] = [
  {
    videoId: "fHI8X4OXluQ",
    title: "Blinding Lights",
    artists: [{ name: "The Weeknd", browseId: "UC0WP5P-ufpRfjbNrmOWwLBQ" }],
    artistText: "The Weeknd",
    albumName: "After Hours",
    albumBrowseId: "MPREb_demo_afterhours",
    durationSecs: 200,
    durationText: "3:20",
    thumbnailUrl: "https://i.ytimg.com/vi/fHI8X4OXluQ/hqdefault.jpg",
    isExplicit: false,
    isVideo: false,
  },
  {
    videoId: "5NPBIwQyPWE",
    title: "Instant Crush (feat. Julian Casablancas)",
    artists: [{ name: "Daft Punk", browseId: "UC_kRDKYrUlrbtrSiyu5Tflg" }],
    artistText: "Daft Punk",
    albumName: "Random Access Memories",
    albumBrowseId: "MPREb_demo_ram",
    durationSecs: 337,
    durationText: "5:37",
    thumbnailUrl: "https://i.ytimg.com/vi/a5uQMwRMHcs/hqdefault.jpg",
    isExplicit: false,
    isVideo: false,
  },
  {
    videoId: "34Na4j8AVgA",
    title: "Starboy",
    artists: [{ name: "The Weeknd", browseId: "UC0WP5P-ufpRfjbNrmOWwLBQ" }],
    artistText: "The Weeknd, Daft Punk",
    albumName: "Starboy",
    albumBrowseId: "MPREb_demo_starboy",
    durationSecs: 230,
    durationText: "3:50",
    thumbnailUrl: "https://i.ytimg.com/vi/34Na4j8AVgA/hqdefault.jpg",
    isExplicit: true,
    isVideo: false,
  },
  {
    videoId: "4NRXx6U8ABQ",
    title: "Midnight City",
    artists: [{ name: "M83", browseId: "UCdemo_m83" }],
    artistText: "M83",
    albumName: "Hurry Up, We're Dreaming",
    albumBrowseId: "MPREb_demo_m83",
    durationSecs: 243,
    durationText: "4:03",
    thumbnailUrl: "https://i.ytimg.com/vi/dX3k_QDnzHE/hqdefault.jpg",
    isExplicit: false,
    isVideo: false,
  },
];

let previewSettings: AppSettings = { ...DEFAULT_SETTINGS };
let previewLiked: Song[] = [PREVIEW_SONGS[0], PREVIEW_SONGS[2]];
let previewPlaylists: LocalPlaylist[] = [
  {
    id: "pl_demo_1",
    name: "Midnight Synth Drive",
    description: "Curated desktop collection",
    source: "local",
    coverUrl: PREVIEW_SONGS[0].thumbnailUrl,
    createdAt: Math.floor(Date.now() / 1000) - 86400,
    tracks: PREVIEW_SONGS,
  },
];
let previewDownloads: DownloadEntry[] = [
  {
    song: PREVIEW_SONGS[0],
    filePath: "C:\\Users\\Demo\\Music\\BitChord\\Downloads\\fHI8X4OXluQ.m4a",
    sizeBytes: 5_120_000,
    codec: "AAC (M4A)",
    bitrateKbps: 256,
    downloadedAt: Math.floor(Date.now() / 1000) - 3600,
  },
];
let previewFolders: LocalFolderInfo[] = [];
let previewLocalTracks: LocalTrackEntry[] = [];
let previewAccount: AccountProfile = {
  signedIn: false,
  name: null,
  handle: null,
  avatarUrl: null,
  source: null,
};
let previewPlayback: PlaybackSnapshot = {
  status: "paused",
  currentSong: PREVIEW_SONGS[0],
  positionMs: 64_000,
  durationMs: 200_000,
  volume: 0.85,
  muted: false,
  shuffle: false,
  repeat: "off",
  hasNext: true,
  hasPrevious: false,
  streamInfo: {
    clientName: "VISIONOS",
    codec: "AAC (M4A)",
    bitrateKbps: 256,
    sampleRate: 44100,
    loudnessDb: -1.4,
  },
  errorMessage: null,
  queue: {
    entries: PREVIEW_SONGS.map((song, i) => ({
      uid: i + 1,
      song,
      tier: i === 0 ? "source" : "autoPlay",
    })),
    currentIndex: 0,
    shuffle: false,
    repeat: "off",
    sourceTitle: "Quick picks",
  },
};

const previewListeners = new Set<(snap: PlaybackSnapshot) => void>();
function emitPreview() {
  for (const fn of previewListeners) fn({ ...previewPlayback });
}

const PREVIEW_HOME: HomePageData = {
  continuation: null,
  shelves: [
    {
      title: "Quick picks",
      strapline: "START RADIO FROM A SONG",
      layout: "quickPicksList",
      moreBrowseId: null,
      moreParams: null,
      items: PREVIEW_SONGS.map((s) => ({
        kind: "song",
        title: s.title,
        subtitle: `${s.artistText} • ${s.albumName ?? ""}`,
        thumbnailUrl: s.thumbnailUrl,
        videoId: s.videoId,
        browseId: null,
        playlistId: null,
        params: null,
        durationSecs: s.durationSecs,
        durationText: s.durationText,
        artists: s.artists,
        isExplicit: s.isExplicit,
        accentColor: null,
      })),
    },
    {
      title: "Forgotten favorites",
      strapline: "CURATED FOR YOUR DESKTOP SESSION",
      layout: "carousel",
      moreBrowseId: null,
      moreParams: null,
      items: [
        {
          kind: "album",
          title: "After Hours",
          subtitle: "Album • The Weeknd • 2020",
          thumbnailUrl: "https://i.ytimg.com/vi/fHI8X4OXluQ/hqdefault.jpg",
          videoId: null,
          browseId: "MPREb_demo_afterhours",
          playlistId: null,
          params: null,
          durationSecs: null,
          durationText: null,
          artists: [{ name: "The Weeknd", browseId: "UC0WP5P-ufpRfjbNrmOWwLBQ" }],
          isExplicit: true,
          accentColor: null,
        },
        {
          kind: "album",
          title: "Random Access Memories",
          subtitle: "Album • Daft Punk • 2013",
          thumbnailUrl: "https://i.ytimg.com/vi/a5uQMwRMHcs/hqdefault.jpg",
          videoId: null,
          browseId: "MPREb_demo_ram",
          playlistId: null,
          params: null,
          durationSecs: null,
          durationText: null,
          artists: [{ name: "Daft Punk", browseId: "UC_kRDKYrUlrbtrSiyu5Tflg" }],
          isExplicit: false,
          accentColor: null,
        },
        {
          kind: "album",
          title: "Starboy",
          subtitle: "Album • The Weeknd • 2016",
          thumbnailUrl: "https://i.ytimg.com/vi/34Na4j8AVgA/hqdefault.jpg",
          videoId: null,
          browseId: "MPREb_demo_starboy",
          playlistId: null,
          params: null,
          durationSecs: null,
          durationText: null,
          artists: [{ name: "The Weeknd", browseId: "UC0WP5P-ufpRfjbNrmOWwLBQ" }],
          isExplicit: true,
          accentColor: null,
        },
        {
          kind: "album",
          title: "Hurry Up, We're Dreaming",
          subtitle: "Album • M83 • 2011",
          thumbnailUrl: "https://i.ytimg.com/vi/dX3k_QDnzHE/hqdefault.jpg",
          videoId: null,
          browseId: "MPREb_demo_m83",
          playlistId: null,
          params: null,
          durationSecs: null,
          durationText: null,
          artists: [{ name: "M83", browseId: "UCdemo_m83" }],
          isExplicit: false,
          accentColor: null,
        },
      ],
    },
  ],
};

// ---------------------------------------------------------------------------
// Unified API surface
// ---------------------------------------------------------------------------

export const api = {
  async browseHome(): Promise<HomePageData> {
    if (!isTauriRuntime()) return PREVIEW_HOME;
    return invoke<HomePageData>("browse_home");
  },

  async browseExplore(): Promise<HomePageData> {
    if (!isTauriRuntime()) {
      return {
        continuation: null,
        shelves: [
          PREVIEW_HOME.shelves[1],
          {
            title: "Moods & genres",
            strapline: null,
            layout: "moodGrid",
            moreBrowseId: null,
            moreParams: null,
            items: [
              { kind: "moodGenre", title: "Focus", subtitle: "", thumbnailUrl: null, videoId: null, browseId: "FEmusic_moods_and_genres_category", playlistId: null, params: null, durationSecs: null, durationText: null, artists: [], isExplicit: false, accentColor: "#FA586A" },
              { kind: "moodGenre", title: "Chill", subtitle: "", thumbnailUrl: null, videoId: null, browseId: "FEmusic_moods_and_genres_category", playlistId: null, params: null, durationSecs: null, durationText: null, artists: [], isExplicit: false, accentColor: "#30D158" },
              { kind: "moodGenre", title: "Synthwave", subtitle: "", thumbnailUrl: null, videoId: null, browseId: "FEmusic_moods_and_genres_category", playlistId: null, params: null, durationSecs: null, durationText: null, artists: [], isExplicit: false, accentColor: "#0A84FF" },
              { kind: "moodGenre", title: "Workout", subtitle: "", thumbnailUrl: null, videoId: null, browseId: "FEmusic_moods_and_genres_category", playlistId: null, params: null, durationSecs: null, durationText: null, artists: [], isExplicit: false, accentColor: "#FF9F0A" },
            ],
          },
        ],
      };
    }
    return invoke<HomePageData>("browse_explore");
  },

  async browseCollection(
    browseId: string,
    params?: string | null,
  ): Promise<CollectionPageData> {
    if (!isTauriRuntime()) {
      return {
        browseId,
        playlistId: null,
        kind: "album",
        title: "After Hours",
        subtitle: "Album • 2020",
        secondSubtitle: "4 songs • 17 minutes",
        description: "Preview collection rendered in browser fallback mode.",
        thumbnailUrl: PREVIEW_SONGS[0].thumbnailUrl,
        artists: PREVIEW_SONGS[0].artists,
        tracks: PREVIEW_SONGS,
      };
    }
    return invoke<CollectionPageData>("browse_collection", {
      browseId,
      params: params ?? null,
    });
  },

  async browseArtist(browseId: string): Promise<ArtistPageData> {
    if (!isTauriRuntime()) {
      return {
        browseId,
        name: "The Weeknd",
        description: "Canadian singer, songwriter, and record producer.",
        subscribers: "36.4M subscribers",
        thumbnailUrl: PREVIEW_SONGS[0].thumbnailUrl,
        bannerUrl: PREVIEW_SONGS[0].thumbnailUrl,
        shufflePlaylistId: null,
        radioPlaylistId: null,
        topSongs: PREVIEW_SONGS,
        shelves: [PREVIEW_HOME.shelves[1]],
      };
    }
    return invoke<ArtistPageData>("browse_artist", { browseId });
  },

  async searchMusic(
    query: string,
    filter: SearchFilter = "all",
  ): Promise<SearchResultData> {
    if (!isTauriRuntime()) {
      const q = query.toLowerCase();
      const matched = PREVIEW_HOME.shelves[0].items.filter(
        (i) =>
          i.title.toLowerCase().includes(q) ||
          i.subtitle.toLowerCase().includes(q),
      );
      return {
        query,
        topResult: matched[0] ?? PREVIEW_HOME.shelves[0].items[0],
        sections: [{ title: "Songs", items: matched.length ? matched : PREVIEW_HOME.shelves[0].items }],
      };
    }
    return invoke<SearchResultData>("search_music", { query, filter });
  },

  async searchSuggestions(input: string): Promise<SearchSuggestionsData> {
    if (!isTauriRuntime()) {
      if (!input.trim()) return { queries: [], directItems: [] };
      return {
        queries: [`${input} live`, `${input} remix`, `${input} instrumental`],
        directItems: PREVIEW_HOME.shelves[0].items.slice(0, 3),
      };
    }
    return invoke<SearchSuggestionsData>("search_suggestions", { input });
  },

  async getPlaybackState(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) return { ...previewPlayback };
    return invoke<PlaybackSnapshot>("get_playback_state");
  },

  async playSong(song: Song): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      previewPlayback = {
        ...previewPlayback,
        status: "playing",
        currentSong: song,
        positionMs: 0,
        durationMs: (song.durationSecs ?? 210) * 1000,
      };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("play_song", { song });
  },

  async playQueue(
    songs: Song[],
    startIndex: number,
    sourceTitle?: string | null,
    shuffle = false,
  ): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      const song = songs[startIndex] ?? songs[0] ?? null;
      previewPlayback = {
        ...previewPlayback,
        status: song ? "playing" : "idle",
        currentSong: song,
        positionMs: 0,
        durationMs: (song?.durationSecs ?? 210) * 1000,
        shuffle,
        queue: {
          entries: songs.map((s, idx) => ({ uid: idx + 1, song: s, tier: "source" })),
          currentIndex: song ? startIndex : null,
          shuffle,
          repeat: previewPlayback.repeat,
          sourceTitle: sourceTitle ?? null,
        },
      };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("play_queue", {
      songs,
      startIndex,
      sourceTitle: sourceTitle ?? null,
      shuffle,
    });
  },

  async playRadio(
    playlistId?: string | null,
    seedVideoId?: string | null,
    title?: string | null,
  ): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      return api.playQueue(PREVIEW_SONGS, 0, title ?? "Radio", false);
    }
    return invoke<PlaybackSnapshot>("play_radio", {
      playlistId: playlistId ?? null,
      seedVideoId: seedVideoId ?? null,
      title: title ?? null,
    });
  },

  async togglePlayPause(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      previewPlayback = {
        ...previewPlayback,
        status: previewPlayback.status === "playing" ? "paused" : "playing",
      };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("toggle_play_pause");
  },

  async nextTrack(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      const entries = previewPlayback.queue.entries;
      const cur = previewPlayback.queue.currentIndex ?? 0;
      const next = (cur + 1) % Math.max(1, entries.length);
      const song = entries[next]?.song ?? previewPlayback.currentSong;
      previewPlayback = {
        ...previewPlayback,
        currentSong: song,
        positionMs: 0,
        durationMs: (song?.durationSecs ?? 200) * 1000,
        queue: { ...previewPlayback.queue, currentIndex: next },
      };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("next_track");
  },

  async previousTrack(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      const entries = previewPlayback.queue.entries;
      const cur = previewPlayback.queue.currentIndex ?? 0;
      const prev = Math.max(0, cur - 1);
      const song = entries[prev]?.song ?? previewPlayback.currentSong;
      previewPlayback = {
        ...previewPlayback,
        currentSong: song,
        positionMs: 0,
        durationMs: (song?.durationSecs ?? 200) * 1000,
        queue: { ...previewPlayback.queue, currentIndex: prev },
      };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("previous_track");
  },

  async seekTo(positionMs: number): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      previewPlayback = { ...previewPlayback, positionMs };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("seek_to", { positionMs: Math.round(positionMs) });
  },

  async setVolume(volume: number): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      previewPlayback = { ...previewPlayback, volume, muted: false };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("set_volume", { volume });
  },

  async toggleMute(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      previewPlayback = { ...previewPlayback, muted: !previewPlayback.muted };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("toggle_mute");
  },

  async toggleShuffle(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      previewPlayback = { ...previewPlayback, shuffle: !previewPlayback.shuffle };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("toggle_shuffle");
  },

  async cycleRepeat(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) {
      const order: Array<"off" | "all" | "one"> = ["off", "all", "one"];
      const next = order[(order.indexOf(previewPlayback.repeat) + 1) % 3];
      previewPlayback = { ...previewPlayback, repeat: next };
      emitPreview();
      return previewPlayback;
    }
    return invoke<PlaybackSnapshot>("cycle_repeat");
  },

  async queuePlayNext(song: Song): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) return previewPlayback;
    return invoke<PlaybackSnapshot>("queue_play_next", { song });
  },

  async queueAdd(song: Song): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) return previewPlayback;
    return invoke<PlaybackSnapshot>("queue_add", { song });
  },

  async queueRemove(index: number): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) return previewPlayback;
    return invoke<PlaybackSnapshot>("queue_remove", { index });
  },

  async queueClearUpcoming(): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) return previewPlayback;
    return invoke<PlaybackSnapshot>("queue_clear_upcoming");
  },

  async queueJumpTo(index: number): Promise<PlaybackSnapshot> {
    if (!isTauriRuntime()) return previewPlayback;
    return invoke<PlaybackSnapshot>("queue_jump_to", { index });
  },

  async getSettings(): Promise<AppSettings> {
    if (!isTauriRuntime()) return { ...previewSettings };
    return invoke<AppSettings>("get_settings");
  },

  async updateSettings(settings: AppSettings): Promise<AppSettings> {
    if (!isTauriRuntime()) {
      previewSettings = { ...settings };
      return previewSettings;
    }
    return invoke<AppSettings>("update_settings", { settings });
  },

  async listAudioDevices(): Promise<AudioDeviceInfo[]> {
    if (!isTauriRuntime()) {
      return [
        { name: "Speakers (Realtek High Definition Audio)", isDefault: true },
        { name: "Headphones (WASAPI Exclusive Ready)", isDefault: false },
      ];
    }
    return invoke<AudioDeviceInfo[]>("list_audio_devices");
  },

  async getWindowsCapabilities(): Promise<WindowsCapabilities> {
    if (!isTauriRuntime()) {
      return {
        isWindows: true,
        isWindows11: true,
        supportsMica: true,
        systemDarkMode: true,
        buildNumber: 22631,
      };
    }
    return invoke<WindowsCapabilities>("get_windows_capabilities");
  },

  async fetchLyrics(
    videoId: string,
    title: string,
    artist: string,
    album: string | null,
    durationMs: number,
  ): Promise<LyricsData | null> {
    if (!isTauriRuntime()) {
      return {
        videoId,
        provider: "LyricsPlus",
        syncKind: "wordSynced",
        lines: [
          {
            startMs: 12000,
            endMs: 16500,
            text: "I've been tryna call",
            isBackground: false,
            words: [
              { text: "I've ", startMs: 12000, endMs: 12900 },
              { text: "been ", startMs: 12900, endMs: 13800 },
              { text: "tryna ", startMs: 13800, endMs: 15000 },
              { text: "call", startMs: 15000, endMs: 16500 },
            ],
          },
          {
            startMs: 16500,
            endMs: 22000,
            text: "I've been on my own for long enough",
            isBackground: false,
            words: [
              { text: "I've ", startMs: 16500, endMs: 17100 },
              { text: "been ", startMs: 17100, endMs: 17800 },
              { text: "on ", startMs: 17800, endMs: 18400 },
              { text: "my ", startMs: 18400, endMs: 19000 },
              { text: "own ", startMs: 19000, endMs: 19800 },
              { text: "for ", startMs: 19800, endMs: 20400 },
              { text: "long ", startMs: 20400, endMs: 21100 },
              { text: "enough", startMs: 21100, endMs: 22000 },
            ],
          },
          {
            startMs: 58000,
            endMs: 63500,
            text: "I look around and Sin City's cold and empty",
            isBackground: false,
            words: [
              { text: "I ", startMs: 58000, endMs: 58500 },
              { text: "look ", startMs: 58500, endMs: 59100 },
              { text: "around ", startMs: 59100, endMs: 60100 },
              { text: "and ", startMs: 60100, endMs: 60600 },
              { text: "Sin ", startMs: 60600, endMs: 61100 },
              { text: "City's ", startMs: 61100, endMs: 61900 },
              { text: "cold ", startMs: 61900, endMs: 62600 },
              { text: "and ", startMs: 62600, endMs: 62900 },
              { text: "empty", startMs: 62900, endMs: 63500 },
            ],
          },
          {
            startMs: 63500,
            endMs: 69000,
            text: "No one's around to judge me",
            isBackground: false,
            words: [
              { text: "No ", startMs: 63500, endMs: 64300 },
              { text: "one's ", startMs: 64300, endMs: 65100 },
              { text: "around ", startMs: 65100, endMs: 66300 },
              { text: "to ", startMs: 66300, endMs: 67000 },
              { text: "judge ", startMs: 67000, endMs: 68100 },
              { text: "me", startMs: 68100, endMs: 69000 },
            ],
          },
          {
            startMs: 69000,
            endMs: 74500,
            text: "I can't see clearly when you're gone",
            isBackground: false,
            words: [
              { text: "I ", startMs: 69000, endMs: 69500 },
              { text: "can't ", startMs: 69500, endMs: 70400 },
              { text: "see ", startMs: 70400, endMs: 71200 },
              { text: "clearly ", startMs: 71200, endMs: 72400 },
              { text: "when ", startMs: 72400, endMs: 73100 },
              { text: "you're ", startMs: 73100, endMs: 73700 },
              { text: "gone", startMs: 73700, endMs: 74500 },
            ],
          },
          {
            startMs: 74500,
            endMs: 81000,
            text: "I said, ooh, I'm blinded by the lights",
            isBackground: false,
            words: [
              { text: "I ", startMs: 74500, endMs: 75100 },
              { text: "said, ", startMs: 75100, endMs: 75900 },
              { text: "ooh, ", startMs: 75900, endMs: 77400 },
              { text: "I'm ", startMs: 77400, endMs: 78100 },
              { text: "blinded ", startMs: 78100, endMs: 79300 },
              { text: "by ", startMs: 79300, endMs: 79800 },
              { text: "the ", startMs: 79800, endMs: 80200 },
              { text: "lights", startMs: 80200, endMs: 81000 },
            ],
          },
          {
            startMs: 81000,
            endMs: 87000,
            text: "No, I can't sleep until I feel your touch",
            isBackground: false,
            words: [],
          },
        ],
      };
    }
    return invoke<LyricsData | null>("fetch_lyrics", {
      videoId,
      title,
      artist,
      album,
      durationMs: Math.round(durationMs),
    });
  },

  async translateLyrics(
    videoId: string,
    lines: string[],
    targetLang: string,
  ): Promise<LyricsTransformResult> {
    if (!isTauriRuntime()) {
      const sampleEs: Record<string, string> = {
        "I've been tryna call": "He estado intentando llamar",
        "I've been on my own for long enough": "He estado solo durante suficiente tiempo",
        "I look around and Sin City's cold and empty": "Miro alrededor y Sin City está fría y vacía",
        "No one's around to judge me": "No hay nadie cerca para juzgarme",
        "I can't see clearly when you're gone": "No puedo ver con claridad cuando no estás",
        "I said, ooh, I'm blinded by the lights": "Dije, ooh, estoy cegado por las luces",
        "No, I can't sleep until I feel your touch": "No, no puedo dormir hasta sentir tu tacto",
      };
      return {
        sourceLanguage: "en",
        texts: lines.map((l) => sampleEs[l] ?? `[${targetLang.toUpperCase()}] ${l}`),
      };
    }
    return invoke<LyricsTransformResult>("translate_lyrics", {
      videoId,
      lines,
      targetLang,
    });
  },

  async romanizeLyrics(
    videoId: string,
    lines: string[],
  ): Promise<LyricsTransformResult> {
    if (!isTauriRuntime()) {
      return { sourceLanguage: "en", texts: lines.map(() => "") };
    }
    return invoke<LyricsTransformResult>("romanize_lyrics", { videoId, lines });
  },

  async extractArtworkPalette(url: string): Promise<ArtworkPalette> {
    if (!isTauriRuntime()) {
      return {
        colors: ["#5C1F2B", "#8F3426", "#27182B", "#A4462A", "#1C1D30", "#6B2737"],
        accent: "#FA586A",
        isDarkArt: true,
      };
    }
    return invoke<ArtworkPalette>("extract_artwork_palette", { url });
  },

  async getDiscordStatus(): Promise<DiscordStatus> {
    if (!isTauriRuntime()) {
      return {
        enabled: previewSettings.discordRpcEnabled,
        connected: previewSettings.discordRpcEnabled,
        statusText: previewSettings.discordRpcEnabled
          ? "Connected to local Discord client (Preview)"
          : "Disabled",
      };
    }
    return invoke<DiscordStatus>("get_discord_status");
  },

  async refreshDiscord(): Promise<DiscordStatus> {
    if (!isTauriRuntime()) {
      return api.getDiscordStatus();
    }
    return invoke<DiscordStatus>("refresh_discord");
  },

  async setMiniPlayerMode(enabled: boolean): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("set_mini_player_mode", { enabled });
  },

  // ---- Phase 3: Library, Replay, Downloads, Local Music, Spotify, Auth, Backup

  async getRecentSongs(limit = 50): Promise<Song[]> {
    if (!isTauriRuntime()) return PREVIEW_SONGS;
    return invoke<Song[]>("get_recent_songs", { limit });
  },

  async getLikedSongs(): Promise<Song[]> {
    if (!isTauriRuntime()) return previewLiked;
    return invoke<Song[]>("get_liked_songs");
  },

  async toggleLikeSong(song: Song): Promise<boolean> {
    if (!isTauriRuntime()) {
      const idx = previewLiked.findIndex((s) => s.videoId === song.videoId);
      if (idx >= 0) {
        previewLiked = previewLiked.filter((s) => s.videoId !== song.videoId);
        return false;
      }
      previewLiked = [song, ...previewLiked];
      return true;
    }
    return invoke<boolean>("toggle_like_song", { song });
  },

  async getReplayStats(period: ReplayPeriod): Promise<ReplayStats> {
    if (!isTauriRuntime()) {
      const mult = period === "week" ? 1 : period === "month" ? 3 : 8;
      return {
        period,
        totalPlays: 18 * mult,
        totalListenMs: 3_840_000 * mult,
        uniqueTracks: 11 * mult,
        uniqueArtists: 5 * mult,
        likedCount: previewLiked.length,
        topSongs: PREVIEW_SONGS.map((song, i) => ({
          song,
          playCount: (6 - i) * mult,
          totalMs: (song.durationSecs ?? 200) * 1000 * (6 - i) * mult,
        })),
        topArtists: [
          {
            name: "The Weeknd",
            browseId: "UC0WP5P-ufpRfjbNrmOWwLBQ",
            thumbnailUrl: PREVIEW_SONGS[0].thumbnailUrl,
            playCount: 11 * mult,
            totalMs: 2_350_000 * mult,
          },
          {
            name: "Daft Punk",
            browseId: "UC_kRDKYrUlrbtrSiyu5Tflg",
            thumbnailUrl: PREVIEW_SONGS[1].thumbnailUrl,
            playCount: 5 * mult,
            totalMs: 1_520_000 * mult,
          },
          {
            name: "M83",
            browseId: "UCdemo_m83",
            thumbnailUrl: PREVIEW_SONGS[3].thumbnailUrl,
            playCount: 4 * mult,
            totalMs: 970_000 * mult,
          },
        ],
        topAlbums: [
          {
            name: "After Hours",
            artist: "The Weeknd",
            browseId: "MPREb_demo_afterhours",
            thumbnailUrl: PREVIEW_SONGS[0].thumbnailUrl,
            playCount: 7 * mult,
          },
          {
            name: "Random Access Memories",
            artist: "Daft Punk",
            browseId: "MPREb_demo_ram",
            thumbnailUrl: PREVIEW_SONGS[1].thumbnailUrl,
            playCount: 5 * mult,
          },
        ],
      };
    }
    return invoke<ReplayStats>("get_replay_stats", { period });
  },

  async listLocalPlaylists(): Promise<LocalPlaylist[]> {
    if (!isTauriRuntime()) return previewPlaylists;
    return invoke<LocalPlaylist[]>("list_local_playlists");
  },

  async createLocalPlaylist(name: string, description?: string | null): Promise<LocalPlaylist> {
    if (!isTauriRuntime()) {
      const pl: LocalPlaylist = {
        id: `pl_${Date.now()}`,
        name,
        description: description ?? null,
        source: "local",
        coverUrl: null,
        createdAt: Math.floor(Date.now() / 1000),
        tracks: [],
      };
      previewPlaylists = [pl, ...previewPlaylists];
      return pl;
    }
    return invoke<LocalPlaylist>("create_local_playlist", {
      name,
      description: description ?? null,
    });
  },

  async addToLocalPlaylist(playlistId: string, song: Song): Promise<void> {
    if (!isTauriRuntime()) {
      previewPlaylists = previewPlaylists.map((p) =>
        p.id === playlistId ? { ...p, tracks: [...p.tracks, song] } : p,
      );
      return;
    }
    await invoke("add_to_local_playlist", { playlistId, song });
  },

  async deleteLocalPlaylist(playlistId: string): Promise<void> {
    if (!isTauriRuntime()) {
      previewPlaylists = previewPlaylists.filter((p) => p.id !== playlistId);
      return;
    }
    await invoke("delete_local_playlist", { playlistId });
  },

  async importSpotifyPlaylist(url: string): Promise<SpotifyImportResult> {
    if (!isTauriRuntime()) {
      const pl: LocalPlaylist = {
        id: `sp_${Date.now()}`,
        name: "Night Drive (Spotify Import)",
        description: "Imported from Spotify (4/4 tracks matched)",
        source: "spotify",
        coverUrl: PREVIEW_SONGS[0].thumbnailUrl,
        createdAt: Math.floor(Date.now() / 1000),
        tracks: PREVIEW_SONGS,
      };
      previewPlaylists = [pl, ...previewPlaylists];
      return { playlist: pl, totalSourceTracks: 4, matchedTracks: 4 };
    }
    return invoke<SpotifyImportResult>("import_spotify_playlist", { url });
  },

  async startDownload(song: Song): Promise<void> {
    if (!isTauriRuntime()) {
      if (!previewDownloads.some((d) => d.song.videoId === song.videoId)) {
        previewDownloads = [
          {
            song,
            filePath: `C:\\Users\\Demo\\Music\\BitChord\\Downloads\\${song.videoId}.m4a`,
            sizeBytes: 4_850_000,
            codec: "AAC (M4A)",
            bitrateKbps: 256,
            downloadedAt: Math.floor(Date.now() / 1000),
          },
          ...previewDownloads,
        ];
      }
      return;
    }
    await invoke("start_download", { song });
  },

  async listDownloads(): Promise<DownloadEntry[]> {
    if (!isTauriRuntime()) return previewDownloads;
    return invoke<DownloadEntry[]>("list_downloads");
  },

  async listActiveDownloads(): Promise<DownloadProgress[]> {
    if (!isTauriRuntime()) return [];
    return invoke<DownloadProgress[]>("list_active_downloads");
  },

  async deleteDownload(videoId: string): Promise<void> {
    if (!isTauriRuntime()) {
      previewDownloads = previewDownloads.filter((d) => d.song.videoId !== videoId);
      return;
    }
    await invoke("delete_download", { videoId });
  },

  async getDownloadDir(): Promise<string> {
    if (!isTauriRuntime()) return "C:\\Users\\Demo\\Music\\BitChord\\Downloads";
    return invoke<string>("get_download_dir");
  },

  async subscribeDownloads(
    callback: (progress: DownloadProgress) => void,
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      return () => {};
    }
    return listen<DownloadProgress>("downloads://progress", (event) => {
      callback(event.payload);
    });
  },

  async addLocalMusicFolder(folderPath: string): Promise<number> {
    if (!isTauriRuntime()) {
      previewFolders = [
        { path: folderPath, trackCount: 2, addedAt: Math.floor(Date.now() / 1000) },
        ...previewFolders.filter((f) => f.path !== folderPath),
      ];
      return 2;
    }
    return invoke<number>("add_local_music_folder", { folderPath });
  },

  async removeLocalMusicFolder(folderPath: string): Promise<void> {
    if (!isTauriRuntime()) {
      previewFolders = previewFolders.filter((f) => f.path !== folderPath);
      return;
    }
    await invoke("remove_local_music_folder", { folderPath });
  },

  async listLocalMusicFolders(): Promise<LocalFolderInfo[]> {
    if (!isTauriRuntime()) return previewFolders;
    return invoke<LocalFolderInfo[]>("list_local_music_folders");
  },

  async listLocalMusicTracks(): Promise<LocalTrackEntry[]> {
    if (!isTauriRuntime()) return previewLocalTracks;
    return invoke<LocalTrackEntry[]>("list_local_music_tracks");
  },

  async rescanLocalMusic(): Promise<number> {
    if (!isTauriRuntime()) return previewLocalTracks.length;
    return invoke<number>("rescan_local_music");
  },

  async listBrowserProfiles(): Promise<BrowserProfileInfo[]> {
    if (!isTauriRuntime()) {
      return [
        {
          id: "chromium_1",
          browser: "Microsoft Edge",
          profile: "Default",
          family: "chromium",
          label: "Microsoft Edge · Default",
        },
        {
          id: "chromium_2",
          browser: "Google Chrome",
          profile: "Default",
          family: "chromium",
          label: "Google Chrome · Default",
        },
      ];
    }
    return invoke<BrowserProfileInfo[]>("list_browser_profiles");
  },

  async getAccountProfile(): Promise<AccountProfile> {
    if (!isTauriRuntime()) return previewAccount;
    return invoke<AccountProfile>("get_account_profile");
  },

  async importBrowserSession(profileId: string): Promise<AccountProfile> {
    if (!isTauriRuntime()) {
      previewAccount = {
        signedIn: true,
        name: "YouTube Music Listener",
        handle: "@listener",
        avatarUrl: null,
        source: profileId === "chromium_1" ? "Microsoft Edge · Default" : "Google Chrome · Default",
      };
      return previewAccount;
    }
    return invoke<AccountProfile>("import_browser_session", { profileId });
  },

  async signInWithCookie(cookie: string): Promise<AccountProfile> {
    if (!isTauriRuntime()) {
      previewAccount = {
        signedIn: true,
        name: "YouTube Music Session",
        handle: "@cookie-session",
        avatarUrl: null,
        source: "Manual Cookie",
      };
      return previewAccount;
    }
    return invoke<AccountProfile>("sign_in_with_cookie", { cookie });
  },

  async signOutAccount(): Promise<void> {
    if (!isTauriRuntime()) {
      previewAccount = { signedIn: false, name: null, handle: null, avatarUrl: null, source: null };
      return;
    }
    await invoke("sign_out_account");
  },

  async exportBackupJson(): Promise<string> {
    if (!isTauriRuntime()) {
      return JSON.stringify(
        {
          version: 1,
          exportedAt: Math.floor(Date.now() / 1000),
          likedSongs: previewLiked,
          playlists: previewPlaylists,
          recentHistory: [],
        },
        null,
        2,
      );
    }
    return invoke<string>("export_backup_json");
  },

  async importBackupJson(json: string): Promise<number> {
    if (!isTauriRuntime()) return 4;
    return invoke<number>("import_backup_json", { json });
  },

  // ---- Phase 4: Unified Video Engine, Apple Artist Motion & Picture-in-Picture

  async resolveMusicVideo(
    videoId: string,
    maxHeight?: number,
  ): Promise<VideoStreamData | null> {
    if (!isTauriRuntime()) {
      return {
        videoId,
        url: "",
        width: 1280,
        height: maxHeight ?? 720,
        mimeType: 'video/mp4; codecs="avc1.64001F"',
        availableHeights: [1080, 720, 480, 360],
        clientName: "VISIONOS",
      };
    }
    try {
      return await invoke<VideoStreamData>("resolve_music_video", {
        videoId,
        maxHeight: maxHeight ?? null,
      });
    } catch {
      return null;
    }
  },

  async fetchArtistMotion(artistName: string): Promise<AppleArtistMotion | null> {
    if (!isTauriRuntime()) {
      return {
        artistName,
        heroUrl: PREVIEW_SONGS[0].thumbnailUrl,
        wideVideoUrl: null,
        squareVideoUrl: null,
        logoUrl: null,
        backgroundHex: "#1E0E18",
        accentHex: "#FA586A",
        bio: "Apple Artist Motion ready — loops live HLS artist video & transparent wordmark in Windows Tauri runtime.",
      };
    }
    return invoke<AppleArtistMotion | null>("fetch_artist_motion", { artistName });
  },

  async fetchTrackMotion(
    videoId: string,
    title: string,
    artist: string,
    album: string | null,
  ): Promise<TrackMotionVisual | null> {
    if (!isTauriRuntime()) return null;
    return invoke<TrackMotionVisual | null>("fetch_track_motion", {
      videoId,
      title,
      artist,
      album,
    });
  },

  async setPipMode(enabled: boolean): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("set_pip_mode", { enabled });
  },

  // ---- Phase 5: Equalizer, AutoMix AI, JS Modules (rquickjs), Scrobbling, Cross Control, Listen Together

  async getEqPresets(): Promise<EqualizerPreset[]> {
    if (!isTauriRuntime()) return PREVIEW_EQ_PRESETS;
    return invoke<EqualizerPreset[]>("get_eq_presets");
  },

  async updateEqualizer(equalizer: EqualizerSettings): Promise<EqualizerSettings> {
    if (!isTauriRuntime()) {
      previewSettings = { ...previewSettings, equalizer };
      return equalizer;
    }
    return invoke<EqualizerSettings>("update_equalizer", { equalizer });
  },

  async getAutoMixStatus(): Promise<AutoMixStatus> {
    if (!isTauriRuntime()) {
      const cfg = previewSettings.automix;
      return {
        enabled: cfg.enabled,
        activeTransition: false,
        currentAnalysis: {
          videoId: PREVIEW_SONGS[0].videoId,
          bpm: 171.0,
          keyName: "F minor",
          camelot: "4A",
          energy: 0.84,
          loudnessLufs: -8.6,
          introCueMs: 6400,
          outroCueMs: 188000,
          beatGridMs: [6400, 6750, 7100, 7450],
        },
        nextAnalysis: {
          videoId: PREVIEW_SONGS[1].videoId,
          bpm: 110.0,
          keyName: "C minor",
          camelot: "5A",
          energy: 0.72,
          loudnessLufs: -10.1,
          introCueMs: 4200,
          outroCueMs: 318000,
          beatGridMs: [4200, 4745, 5290, 5835],
        },
        plannedTransition: {
          fromVideoId: PREVIEW_SONGS[0].videoId,
          toVideoId: PREVIEW_SONGS[1].videoId,
          style: cfg.bassSwapEnabled ? "Beatmatch Bass-Swap" : "Harmonic Filter Sweep",
          harmonicScore: 92,
          bpmDelta: -14.5,
          durationSecs: cfg.transitionSecs,
          outroStartMs: 188000,
          introStartMs: 4200,
          tempoRatio: 0.96,
        },
      };
    }
    return invoke<AutoMixStatus>("get_automix_status");
  },

  async updateAutoMix(automix: AutoMixSettings): Promise<AutoMixStatus> {
    if (!isTauriRuntime()) {
      previewSettings = { ...previewSettings, automix };
      return api.getAutoMixStatus();
    }
    return invoke<AutoMixStatus>("update_automix", { automix });
  },

  async listJsModules(): Promise<JsModuleInfo[]> {
    if (!isTauriRuntime()) return previewModules;
    return invoke<JsModuleInfo[]>("list_js_modules");
  },

  async saveJsModule(module: JsModuleInfo): Promise<JsModuleInfo> {
    if (!isTauriRuntime()) {
      const idx = previewModules.findIndex((m) => m.id === module.id);
      if (idx >= 0) previewModules[idx] = module;
      else previewModules = [...previewModules, module];
      return module;
    }
    return invoke<JsModuleInfo>("save_js_module", { module });
  },

  async toggleJsModule(moduleId: string, enabled: boolean): Promise<JsModuleInfo> {
    if (!isTauriRuntime()) {
      previewModules = previewModules.map((m) => (m.id === moduleId ? { ...m, enabled } : m));
      return previewModules.find((m) => m.id === moduleId)!;
    }
    return invoke<JsModuleInfo>("toggle_js_module", { moduleId, enabled });
  },

  async deleteJsModule(moduleId: string): Promise<void> {
    if (!isTauriRuntime()) {
      previewModules = previewModules.filter((m) => m.id !== moduleId || m.builtin);
      return;
    }
    await invoke("delete_js_module", { moduleId });
  },

  async runJsModule(moduleId: string, inputJson: string): Promise<JsModuleRunResult> {
    if (!isTauriRuntime()) {
      const mod = previewModules.find((m) => m.id === moduleId);
      if (!mod) {
        return { moduleId, ok: false, output: "Module not found", logs: [], elapsedMs: 1 };
      }
      const logs: string[] = [];
      const started = performance.now();
      try {
        const input = JSON.parse(inputJson || "{}");
        const hostApi = {
          version: "0.5.0-rs",
          moduleId,
          log: (m: unknown) => logs.push(String(m)),
        };
        const fn = new Function("BitChord", "input", mod.code);
        const res = fn(hostApi, input);
        return {
          moduleId,
          ok: true,
          output: typeof res === "string" ? res : JSON.stringify(res, null, 2),
          logs,
          elapsedMs: Math.max(1, Math.round(performance.now() - started)),
        };
      } catch (err) {
        return {
          moduleId,
          ok: false,
          output: String(err),
          logs,
          elapsedMs: Math.max(1, Math.round(performance.now() - started)),
        };
      }
    }
    return invoke<JsModuleRunResult>("run_js_module", { moduleId, inputJson });
  },

  async getScrobbleStatus(): Promise<ScrobbleStatus> {
    if (!isTauriRuntime()) return previewScrobbleStatus;
    return invoke<ScrobbleStatus>("get_scrobble_status");
  },

  async getScrobbleConfig(): Promise<ScrobbleConfig> {
    if (!isTauriRuntime()) return previewScrobbleConfig;
    return invoke<ScrobbleConfig>("get_scrobble_config");
  },

  async updateScrobbleConfig(config: ScrobbleConfig): Promise<ScrobbleStatus> {
    if (!isTauriRuntime()) {
      previewScrobbleConfig = { ...config };
      previewScrobbleStatus = {
        ...previewScrobbleStatus,
        lastfmEnabled: config.lastfmEnabled,
        listenbrainzEnabled: config.listenbrainzEnabled,
        scrobbleThresholdPct: config.scrobbleThresholdPct,
      };
      return previewScrobbleStatus;
    }
    return invoke<ScrobbleStatus>("update_scrobble_config", { config });
  },

  async connectListenBrainz(token: string): Promise<ScrobbleStatus> {
    if (!isTauriRuntime()) {
      previewScrobbleConfig = {
        ...previewScrobbleConfig,
        listenbrainzEnabled: true,
        listenbrainzToken: token,
        listenbrainzUsername: "bitchord_listener",
      };
      previewScrobbleStatus = {
        ...previewScrobbleStatus,
        listenbrainzEnabled: true,
        listenbrainzConnected: true,
        listenbrainzUsername: "bitchord_listener",
      };
      return previewScrobbleStatus;
    }
    return invoke<ScrobbleStatus>("connect_listenbrainz", { token });
  },

  async connectLastFm(
    apiKey: string,
    apiSecret: string,
    username: string,
    passwordOrSessionKey: string,
    isSessionKey: boolean,
  ): Promise<ScrobbleStatus> {
    if (!isTauriRuntime()) {
      previewScrobbleConfig = {
        ...previewScrobbleConfig,
        lastfmEnabled: true,
        lastfmApiKey: apiKey,
        lastfmApiSecret: apiSecret,
        lastfmSessionKey: passwordOrSessionKey,
        lastfmUsername: username || "bitchord_user",
      };
      previewScrobbleStatus = {
        ...previewScrobbleStatus,
        lastfmEnabled: true,
        lastfmConnected: true,
        lastfmUsername: username || "bitchord_user",
      };
      return previewScrobbleStatus;
    }
    return invoke<ScrobbleStatus>("connect_lastfm", {
      apiKey,
      apiSecret,
      username,
      passwordOrSessionKey,
      isSessionKey,
    });
  },

  async getCrossControlStatus(): Promise<CrossControlStatus> {
    if (!isTauriRuntime()) return previewCrossControl;
    return invoke<CrossControlStatus>("get_cross_control_status");
  },

  async startCrossControl(port?: number): Promise<CrossControlStatus> {
    if (!isTauriRuntime()) {
      const p = port ?? 47321;
      previewCrossControl = {
        running: true,
        port: p,
        bindUrl: `http://192.168.1.42:${p}`,
        pairingCode: "482915",
        connectedClients: 1,
        lastCommand: "toggle",
      };
      return previewCrossControl;
    }
    return invoke<CrossControlStatus>("start_cross_control", { port: port ?? null });
  },

  async stopCrossControl(): Promise<CrossControlStatus> {
    if (!isTauriRuntime()) {
      previewCrossControl = {
        ...previewCrossControl,
        running: false,
        pairingCode: "------",
        connectedClients: 0,
      };
      return previewCrossControl;
    }
    return invoke<CrossControlStatus>("stop_cross_control");
  },

  async getListenTogetherStatus(): Promise<ListenTogetherStatus> {
    if (!isTauriRuntime()) return previewRoom;
    return invoke<ListenTogetherStatus>("get_listen_together_status");
  },

  async hostListenTogether(displayName: string, port?: number): Promise<ListenTogetherStatus> {
    if (!isTauriRuntime()) {
      previewRoom = {
        role: "host",
        roomCode: "BC-7K4M",
        wsUrl: `ws://192.168.1.42:${port ?? 47322}`,
        displayName: displayName || "Host",
        participants: [
          { id: "host", name: displayName || "Host", role: "host" },
          { id: "guest_1", name: "Alex (LAN)", role: "guest" },
        ],
        syncedTrackTitle: previewPlayback.currentSong?.title ?? "Blinding Lights",
        driftMs: 0,
        lastEvent: "Hosting room BC-7K4M",
      };
      return previewRoom;
    }
    return invoke<ListenTogetherStatus>("host_listen_together", {
      displayName,
      port: port ?? null,
    });
  },

  async joinListenTogether(
    wsUrl: string,
    roomCode: string,
    displayName: string,
  ): Promise<ListenTogetherStatus> {
    if (!isTauriRuntime()) {
      previewRoom = {
        role: "guest",
        roomCode: roomCode.toUpperCase() || "BC-7K4M",
        wsUrl,
        displayName: displayName || "Guest",
        participants: [
          { id: "host", name: "Room Host", role: "host" },
          { id: "self", name: displayName || "Guest", role: "guest" },
        ],
        syncedTrackTitle: previewPlayback.currentSong?.title ?? "Blinding Lights",
        driftMs: 18,
        lastEvent: `Joined room ${roomCode.toUpperCase() || "BC-7K4M"}`,
      };
      return previewRoom;
    }
    return invoke<ListenTogetherStatus>("join_listen_together", {
      wsUrl,
      roomCode,
      displayName,
    });
  },

  async leaveListenTogether(): Promise<ListenTogetherStatus> {
    if (!isTauriRuntime()) {
      previewRoom = {
        role: "idle",
        roomCode: null,
        wsUrl: null,
        displayName: "Listener",
        participants: [],
        syncedTrackTitle: null,
        driftMs: 0,
        lastEvent: "Left room",
      };
      return previewRoom;
    }
    return invoke<ListenTogetherStatus>("leave_listen_together");
  },

  async subscribePlayback(
    callback: (snapshot: PlaybackSnapshot) => void,
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      previewListeners.add(callback);
      return () => {
        previewListeners.delete(callback);
      };
    }
    return listen<PlaybackSnapshot>("playback://state", (event) => {
      callback(event.payload);
    });
  },

  windowControls: {
    async minimize() {
      if (isTauriRuntime()) await getCurrentWindow().minimize();
    },
    async toggleMaximize() {
      if (isTauriRuntime()) await getCurrentWindow().toggleMaximize();
    },
    async isMaximized(): Promise<boolean> {
      if (isTauriRuntime()) return getCurrentWindow().isMaximized();
      return false;
    },
    async close() {
      if (isTauriRuntime()) await getCurrentWindow().close();
    },
  },
};

const PREVIEW_EQ_PRESETS: EqualizerPreset[] = [
  { name: "Flat", bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], preampDb: 0, bassBoostDb: 0 },
  { name: "Apple Music Boost", bands: [2.5, 2.0, 1.2, 0.4, 0, 0.5, 1.4, 2.2, 2.5, 1.8], preampDb: -1.0, bassBoostDb: 1.5 },
  { name: "Bass Booster", bands: [6.0, 5.2, 3.8, 1.8, 0, 0, 0.4, 0.8, 1.0, 1.0], preampDb: -2.5, bassBoostDb: 4.0 },
  { name: "Vocal Clarity", bands: [-1.5, -1.0, -0.5, 0.8, 2.4, 3.6, 3.2, 1.8, 0.6, 0], preampDb: -1.0, bassBoostDb: 0 },
  { name: "Electronic / Club", bands: [4.8, 4.0, 2.0, 0, -1.2, 0.6, 2.2, 3.4, 4.2, 3.6], preampDb: -2.0, bassBoostDb: 3.0 },
  { name: "Rock", bands: [3.8, 2.6, 1.2, -0.8, -1.4, 0.4, 2.0, 3.2, 3.6, 2.8], preampDb: -1.5, bassBoostDb: 1.0 },
  { name: "Acoustic", bands: [1.8, 1.2, 0.8, 0.5, 1.0, 1.4, 2.2, 2.6, 2.0, 1.2], preampDb: -0.8, bassBoostDb: 0.5 },
  { name: "Classical", bands: [2.0, 1.4, 0.6, 0, -0.4, 0, 0.8, 1.8, 2.6, 3.0], preampDb: -0.5, bassBoostDb: 0 },
  { name: "Late Night", bands: [2.2, 1.8, 1.0, 0.5, 1.2, 1.8, 1.6, 0.4, -1.2, -2.0], preampDb: -1.0, bassBoostDb: 1.0 },
  { name: "Hip-Hop", bands: [5.4, 4.5, 2.8, 0.6, -0.6, 0.8, 1.8, 2.4, 2.8, 2.0], preampDb: -2.0, bassBoostDb: 3.5 },
];

let previewModules: JsModuleInfo[] = [
  {
    id: "builtin.smart_title_cleaner",
    name: "Smart Title Cleaner",
    version: "1.0.0",
    author: "BitChord Core",
    description: "Strips YouTube video noise like (Official Video) or [4K Remastered] before lyrics & scrobble lookups.",
    enabled: true,
    hooks: ["transformTitle", "onTrackChange"],
    builtin: true,
    code: `const raw = (input && input.title) ? String(input.title) : "Blinding Lights (Official Music Video) [4K]";
const cleaned = raw.replace(/\\s*[\\(\\[]\\s*(official|music video|lyric video|audio|4k|hd|remastered)[^\\)\\]]*[\\)\\]]/gi, "").trim();
BitChord.log("Cleaned title: " + raw + " -> " + cleaned);
return { original: raw, cleaned, changed: raw !== cleaned };`,
  },
  {
    id: "builtin.camelot_dj_tagger",
    name: "Camelot DJ Tag Formatter",
    version: "1.0.0",
    author: "BitChord Core",
    description: "Formats AutoMix BPM and Camelot harmonic keys into DJ-friendly status strings.",
    enabled: true,
    hooks: ["onAutoMixPlan"],
    builtin: true,
    code: `const bpm = Number((input && input.bpm) || 122);
const camelot = (input && input.camelot) || "8A";
const title = (input && input.title) || "Track";
const badge = "[" + Math.round(bpm) + " BPM · " + camelot + "] " + title;
BitChord.log("Generated DJ badge: " + badge);
return { badge, energyClass: bpm >= 124 ? "Peak Hour" : bpm >= 105 ? "Groove" : "Warmup" };`,
  },
  {
    id: "builtin.scrobble_filter",
    name: "Scrobble Noise Filter",
    version: "1.0.0",
    author: "BitChord Core",
    description: "Skips scrobbling short interludes (< 30s) and cleans '- Topic' suffixes from artist names.",
    enabled: false,
    hooks: ["beforeScrobble"],
    builtin: true,
    code: `const artist = String((input && input.artist) || "The Weeknd - Topic").replace(/\\s*-\\s*Topic$/i, "");
const durationSecs = Number((input && input.durationSecs) || 200);
const allow = durationSecs >= 30;
BitChord.log("Scrobble decision for " + artist + ": " + (allow ? "ALLOW" : "SKIP"));
return { allow, normalizedArtist: artist, durationSecs };`,
  },
];

let previewScrobbleConfig: ScrobbleConfig = {
  lastfmEnabled: false,
  lastfmApiKey: "",
  lastfmApiSecret: "",
  lastfmSessionKey: "",
  lastfmUsername: null,
  listenbrainzEnabled: false,
  listenbrainzToken: "",
  listenbrainzUsername: null,
  scrobbleThresholdPct: 50,
};

let previewScrobbleStatus: ScrobbleStatus = {
  lastfmEnabled: false,
  lastfmConnected: false,
  lastfmUsername: null,
  listenbrainzEnabled: false,
  listenbrainzConnected: false,
  listenbrainzUsername: null,
  scrobbleThresholdPct: 50,
  scrobbledCount: 0,
  lastScrobbleTitle: null,
  lastError: null,
};

let previewCrossControl: CrossControlStatus = {
  running: false,
  port: 47321,
  bindUrl: "http://192.168.1.42:47321",
  pairingCode: "------",
  connectedClients: 0,
  lastCommand: null,
};

let previewRoom: ListenTogetherStatus = {
  role: "idle",
  roomCode: null,
  wsUrl: null,
  displayName: "Listener",
  participants: [],
  syncedTrackTitle: null,
  driftMs: 0,
  lastEvent: null,
};

