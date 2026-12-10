export interface ArtistRef {
  name: string;
  browseId: string | null;
}

export interface Song {
  videoId: string;
  title: string;
  artists: ArtistRef[];
  artistText: string;
  albumName: string | null;
  albumBrowseId: string | null;
  durationSecs: number | null;
  durationText: string | null;
  thumbnailUrl: string | null;
  isExplicit: boolean;
  isVideo: boolean;
}

export type BrowseItemKind =
  | "song"
  | "video"
  | "album"
  | "single"
  | "artist"
  | "playlist"
  | "radio"
  | "moodGenre";

export interface ShelfItem {
  kind: BrowseItemKind;
  title: string;
  subtitle: string;
  thumbnailUrl: string | null;
  videoId: string | null;
  browseId: string | null;
  playlistId: string | null;
  params: string | null;
  durationSecs: number | null;
  durationText: string | null;
  artists: ArtistRef[];
  isExplicit: boolean;
  accentColor: string | null;
}

export type ShelfLayout =
  | "carousel"
  | "quickPicksList"
  | "moodGrid"
  | "videoCarousel";

export interface HomeShelf {
  title: string;
  strapline: string | null;
  layout: ShelfLayout;
  items: ShelfItem[];
  moreBrowseId: string | null;
  moreParams: string | null;
}

export interface HomePageData {
  shelves: HomeShelf[];
  continuation: string | null;
}

export type SearchFilter =
  | "all"
  | "songs"
  | "videos"
  | "albums"
  | "artists"
  | "playlists";

export interface SearchSection {
  title: string;
  items: ShelfItem[];
}

export interface SearchResultData {
  query: string;
  topResult: ShelfItem | null;
  sections: SearchSection[];
}

export interface SearchSuggestionsData {
  queries: string[];
  directItems: ShelfItem[];
}

export interface CollectionPageData {
  browseId: string;
  playlistId: string | null;
  kind: BrowseItemKind;
  title: string;
  subtitle: string;
  secondSubtitle: string | null;
  description: string | null;
  thumbnailUrl: string | null;
  artists: ArtistRef[];
  tracks: Song[];
}

export interface ArtistPageData {
  browseId: string;
  name: string;
  description: string | null;
  subscribers: string | null;
  thumbnailUrl: string | null;
  bannerUrl: string | null;
  shufflePlaylistId: string | null;
  radioPlaylistId: string | null;
  topSongs: Song[];
  shelves: HomeShelf[];
}

export type RepeatMode = "off" | "all" | "one";
export type QueueTier = "manual" | "source" | "autoPlay";
export type PlaybackStatus = "idle" | "loading" | "playing" | "paused" | "error";

export interface QueueEntry {
  uid: number;
  song: Song;
  tier: QueueTier;
}

export interface QueueSnapshot {
  entries: QueueEntry[];
  currentIndex: number | null;
  shuffle: boolean;
  repeat: RepeatMode;
  sourceTitle: string | null;
}

export interface StreamInfo {
  clientName: string;
  codec: string;
  bitrateKbps: number;
  sampleRate: number;
  loudnessDb: number | null;
}

export interface PlaybackSnapshot {
  status: PlaybackStatus;
  currentSong: Song | null;
  positionMs: number;
  durationMs: number;
  volume: number;
  muted: boolean;
  shuffle: boolean;
  repeat: RepeatMode;
  hasNext: boolean;
  hasPrevious: boolean;
  streamInfo: StreamInfo | null;
  errorMessage: string | null;
  queue: QueueSnapshot;
}

export type ThemeMode = "system" | "dark" | "pitchBlack" | "light";
export type PlayerBarStyle = "floating" | "topBar";
export type PlayerLayoutMode = "classic" | "centered";
export type AudioQuality = "low" | "medium" | "high" | "best";
export type LyricsSyncKind = "wordSynced" | "lineSynced" | "plain";

export interface LyricWord {
  text: string;
  startMs: number;
  endMs: number;
}

export interface LyricLine {
  startMs: number;
  endMs: number;
  text: string;
  words: LyricWord[];
  isBackground: boolean;
}

export interface LyricsData {
  videoId: string;
  provider: string;
  syncKind: LyricsSyncKind;
  lines: LyricLine[];
}

export interface LyricsTransformResult {
  texts: string[];
  sourceLanguage: string | null;
}

export interface ArtworkPalette {
  colors: string[];
  accent: string;
  isDarkArt: boolean;
}

export interface DiscordStatus {
  enabled: boolean;
  connected: boolean;
  statusText: string;
}

export interface AppSettings {
  theme: ThemeMode;
  playerStyle: PlayerBarStyle;
  playerLayout: PlayerLayoutMode;
  blurEnabled: boolean;
  micaEnabled: boolean;
  meshGradientEnabled: boolean;
  sidebarCollapsed: boolean;
  volume: number;
  audioQuality: AudioQuality;
  loudnessNormalization: boolean;
  autoplayEnabled: boolean;
  outputDevice: string | null;
  language: string;
  region: string;
  lyricsTranslationEnabled: boolean;
  lyricsTranslationLang: string;
  lyricsRomanizationEnabled: boolean;
  lyricsFontScale: number;
  lyricsOffsetMs: number;
  discordRpcEnabled: boolean;
  musicVideoEnabled: boolean;
  preferredVideoHeight: number;
  artistMotionEnabled: boolean;
  animatedArtworkEnabled: boolean;
  equalizer: EqualizerSettings;
  automix: AutoMixSettings;
  crossControlEnabled: boolean;
  crossControlPort: number;
}

export interface AudioDeviceInfo {
  name: string;
  isDefault: boolean;
}

export interface WindowsCapabilities {
  isWindows: boolean;
  isWindows11: boolean;
  supportsMica: boolean;
  systemDarkMode: boolean;
  buildNumber: number;
}

export interface AccountProfile {
  signedIn: boolean;
  name: string | null;
  handle: string | null;
  avatarUrl: string | null;
  source: string | null;
}

export interface BrowserProfileInfo {
  id: string;
  browser: string;
  profile: string;
  family: string;
  label: string;
}

export interface LocalPlaylist {
  id: string;
  name: string;
  description: string | null;
  source: string;
  coverUrl: string | null;
  createdAt: number;
  tracks: Song[];
}

export interface DownloadEntry {
  song: Song;
  filePath: string;
  sizeBytes: number;
  codec: string;
  bitrateKbps: number;
  downloadedAt: number;
}

export interface DownloadProgress {
  videoId: string;
  title: string;
  artist: string;
  thumbnailUrl: string | null;
  downloadedBytes: number;
  totalBytes: number | null;
  status: string;
  error: string | null;
}

export interface LocalFolderInfo {
  path: string;
  trackCount: number;
  addedAt: number;
}

export interface LocalTrackEntry {
  song: Song;
  filePath: string;
  folderPath: string;
  format: string;
  sizeBytes: number;
}

export type ReplayPeriod = "week" | "month" | "allTime";

export interface ReplayTopSong {
  song: Song;
  playCount: number;
  totalMs: number;
}

export interface ReplayTopArtist {
  name: string;
  browseId: string | null;
  thumbnailUrl: string | null;
  playCount: number;
  totalMs: number;
}

export interface ReplayTopAlbum {
  name: string;
  artist: string;
  browseId: string | null;
  thumbnailUrl: string | null;
  playCount: number;
}

export interface ReplayStats {
  period: ReplayPeriod;
  totalPlays: number;
  totalListenMs: number;
  uniqueTracks: number;
  uniqueArtists: number;
  likedCount: number;
  topSongs: ReplayTopSong[];
  topArtists: ReplayTopArtist[];
  topAlbums: ReplayTopAlbum[];
}

export interface SpotifyImportResult {
  playlist: LocalPlaylist;
  totalSourceTracks: number;
  matchedTracks: number;
}

export type NavRoute =
  | { page: "home" }
  | { page: "explore" }
  | { page: "search"; initialQuery?: string }
  | { page: "radio" }
  | { page: "library" }
  | { page: "downloads" }
  | { page: "replay" }
  | { page: "studio" }
  | { page: "settings" }
  | { page: "collection"; browseId: string; params?: string | null; titleHint?: string }
  | { page: "artist"; browseId: string; nameHint?: string };

export interface VideoStreamData {
  videoId: string;
  url: string;
  width: number;
  height: number;
  mimeType: string;
  availableHeights: number[];
  clientName: string;
}

export interface AppleArtistMotion {
  artistName: string;
  heroUrl: string | null;
  wideVideoUrl: string | null;
  squareVideoUrl: string | null;
  logoUrl: string | null;
  backgroundHex: string | null;
  accentHex: string | null;
  bio: string | null;
}

export interface TrackMotionVisual {
  videoId: string;
  videoUrl: string;
  previewUrl: string | null;
  source: string;
  aspect: string;
}

// ---- Phase 5: Equalizer, AutoMix AI, JS Modules, Scrobbling, Cross Control, Listen Together

export interface EqualizerSettings {
  enabled: boolean;
  preset: string;
  preampDb: number;
  bands: number[];
  bassBoostDb: number;
  stereoWidth: number;
}

export interface EqualizerPreset {
  name: string;
  bands: number[];
  preampDb: number;
  bassBoostDb: number;
}

export interface AutoMixSettings {
  enabled: boolean;
  transitionSecs: number;
  beatmatchEnabled: boolean;
  bassSwapEnabled: boolean;
  harmonicPriority: boolean;
}

export interface TrackAudioAnalysis {
  videoId: string;
  bpm: number;
  keyName: string;
  camelot: string;
  energy: number;
  loudnessLufs: number;
  introCueMs: number;
  outroCueMs: number;
  beatGridMs: number[];
}

export interface TransitionPlan {
  fromVideoId: string;
  toVideoId: string;
  style: string;
  harmonicScore: number;
  bpmDelta: number;
  durationSecs: number;
  outroStartMs: number;
  introStartMs: number;
  tempoRatio: number;
}

export interface AutoMixStatus {
  enabled: boolean;
  activeTransition: boolean;
  currentAnalysis: TrackAudioAnalysis | null;
  nextAnalysis: TrackAudioAnalysis | null;
  plannedTransition: TransitionPlan | null;
}

export interface JsModuleInfo {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  enabled: boolean;
  hooks: string[];
  code: string;
  builtin: boolean;
}

export interface JsModuleRunResult {
  moduleId: string;
  ok: boolean;
  output: string;
  logs: string[];
  elapsedMs: number;
}

export interface ScrobbleConfig {
  lastfmEnabled: boolean;
  lastfmApiKey: string;
  lastfmApiSecret: string;
  lastfmSessionKey: string;
  lastfmUsername: string | null;
  listenbrainzEnabled: boolean;
  listenbrainzToken: string;
  listenbrainzUsername: string | null;
  scrobbleThresholdPct: number;
}

export interface ScrobbleStatus {
  lastfmEnabled: boolean;
  lastfmConnected: boolean;
  lastfmUsername: string | null;
  listenbrainzEnabled: boolean;
  listenbrainzConnected: boolean;
  listenbrainzUsername: string | null;
  scrobbleThresholdPct: number;
  scrobbledCount: number;
  lastScrobbleTitle: string | null;
  lastError: string | null;
}

export interface CrossControlStatus {
  running: boolean;
  port: number;
  bindUrl: string;
  pairingCode: string;
  connectedClients: number;
  lastCommand: string | null;
}

export type ListenTogetherRole = "idle" | "host" | "guest";

export interface RoomParticipant {
  id: string;
  name: string;
  role: string;
}

export interface ListenTogetherStatus {
  role: ListenTogetherRole;
  roomCode: string | null;
  wsUrl: string | null;
  displayName: string;
  participants: RoomParticipant[];
  syncedTrackTitle: string | null;
  driftMs: number;
  lastEvent: string | null;
}

