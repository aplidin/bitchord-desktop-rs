import { useEffect, useRef, useState } from "react";
import {
  Download,
  Globe,
  KeyRound,
  Keyboard,
  Loader2,
  LogOut,
  RefreshCw,
  Upload,
  UserCheck,
} from "lucide-react";
import { api } from "../api/tauri";
import type {
  AccountProfile,
  AppSettings,
  AudioDeviceInfo,
  AudioQuality,
  BrowserProfileInfo,
  DiscordStatus,
  PlayerBarStyle,
  PlayerLayoutMode,
  ThemeMode,
  WindowsCapabilities,
} from "../api/types";

interface SettingsPageProps {
  settings: AppSettings;
  winCaps: WindowsCapabilities;
  account: AccountProfile;
  onAccountChanged: (next: AccountProfile) => void;
  onLibraryChanged: () => void;
  onUpdateSettings: (next: AppSettings) => void;
  onOpenShortcuts: () => void;
  onToast: (msg: string) => void;
}

const THEMES: Array<{ id: ThemeMode; label: string }> = [
  { id: "system", label: "System" },
  { id: "dark", label: "Dark" },
  { id: "pitchBlack", label: "Pitch Black" },
  { id: "light", label: "Light" },
];

const PLAYER_STYLES: Array<{ id: PlayerBarStyle; label: string }> = [
  { id: "floating", label: "Floating Pill" },
  { id: "topBar", label: "Top Bar" },
];

const PLAYER_LAYOUTS: Array<{ id: PlayerLayoutMode; label: string }> = [
  { id: "classic", label: "Classic Split" },
  { id: "centered", label: "Centered-to-Split" },
];

const QUALITIES: Array<{ id: AudioQuality; label: string }> = [
  { id: "low", label: "Low (96 kbps)" },
  { id: "medium", label: "Medium (160 kbps)" },
  { id: "high", label: "High (256 kbps)" },
  { id: "best", label: "Best Available" },
];

const TRANSLATION_LANGS = [
  { code: "es", label: "Español" },
  { code: "en", label: "English" },
  { code: "pt", label: "Português" },
  { code: "fr", label: "Français" },
  { code: "de", label: "Deutsch" },
  { code: "ja", label: "日本語" },
  { code: "ko", label: "한국어" },
  { code: "zh-CN", label: "中文 (Simplified)" },
];

export function SettingsPage({
  settings,
  winCaps,
  account,
  onAccountChanged,
  onLibraryChanged,
  onUpdateSettings,
  onOpenShortcuts,
  onToast,
}: SettingsPageProps) {
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [discord, setDiscord] = useState<DiscordStatus>({
    enabled: settings.discordRpcEnabled,
    connected: false,
    statusText: settings.discordRpcEnabled ? "Checking…" : "Disabled",
  });
  const [refreshingDiscord, setRefreshingDiscord] = useState(false);

  // Phase 3: Account & Browser Cookie Importer + Backup
  const [browserProfiles, setBrowserProfiles] = useState<BrowserProfileInfo[]>([]);
  const [selectedProfile, setSelectedProfile] = useState("");
  const [importingAuth, setImportingAuth] = useState(false);
  const [manualCookie, setManualCookie] = useState("");
  const [showManualCookie, setShowManualCookie] = useState(false);
  const backupInputRef = useRef<HTMLInputElement>(null);

  // Phase 5: Last.fm & ListenBrainz Scrobbling
  const [scrobbleStatus, setScrobbleStatus] = useState<{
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
  }>({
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
  });
  const [lbToken, setLbToken] = useState("");
  const [showLastfmForm, setShowLastfmForm] = useState(false);
  const [lfmKey, setLfmKey] = useState("");
  const [lfmSecret, setLfmSecret] = useState("");
  const [lfmUser, setLfmUser] = useState("");
  const [lfmPassOrSk, setLfmPassOrSk] = useState("");

  useEffect(() => {
    api.listAudioDevices().then(setDevices).catch(() => {});
    api.getDiscordStatus().then(setDiscord).catch(() => {});
    api.getScrobbleStatus().then(setScrobbleStatus).catch(() => {});
    api
      .listBrowserProfiles()
      .then((list) => {
        setBrowserProfiles(list);
        if (list.length > 0 && !selectedProfile) {
          setSelectedProfile(list[0].id);
        }
      })
      .catch(() => {});
  }, [settings.discordRpcEnabled]);

  const handleConnectListenBrainz = async () => {
    if (!lbToken.trim()) return;
    try {
      const st = await api.connectListenBrainz(lbToken.trim());
      setScrobbleStatus(st);
      setLbToken("");
      onToast(`Connected ListenBrainz (${st.listenbrainzUsername ?? "OK"})`);
    } catch (err) {
      onToast(`ListenBrainz error: ${err}`);
    }
  };

  const handleConnectLastFm = async () => {
    if (!lfmKey.trim() || !lfmSecret.trim() || !lfmPassOrSk.trim()) return;
    try {
      const st = await api.connectLastFm(
        lfmKey.trim(),
        lfmSecret.trim(),
        lfmUser.trim(),
        lfmPassOrSk.trim(),
        false,
      );
      setScrobbleStatus(st);
      setShowLastfmForm(false);
      setLfmPassOrSk("");
      onToast(`Connected Last.fm (${st.lastfmUsername ?? "OK"})`);
    } catch (err) {
      onToast(`Last.fm error: ${err}`);
    }
  };

  const patch = (partial: Partial<AppSettings>) => {
    onUpdateSettings({ ...settings, ...partial });
  };

  const handleRefreshDiscord = async () => {
    setRefreshingDiscord(true);
    try {
      const st = await api.refreshDiscord();
      setDiscord(st);
    } finally {
      setRefreshingDiscord(false);
    }
  };

  const handleImportBrowser = async () => {
    if (!selectedProfile) return;
    setImportingAuth(true);
    try {
      const prof = await api.importBrowserSession(selectedProfile);
      onAccountChanged(prof);
      onToast(`Signed in via ${prof.source ?? "browser"}`);
    } catch (err) {
      onToast(`Browser import failed: ${err}`);
    } finally {
      setImportingAuth(false);
    }
  };

  const handleManualCookie = async () => {
    if (!manualCookie.trim()) return;
    setImportingAuth(true);
    try {
      const prof = await api.signInWithCookie(manualCookie.trim());
      setManualCookie("");
      setShowManualCookie(false);
      onAccountChanged(prof);
      onToast("YouTube Music session saved (DPAPI protected)");
    } catch (err) {
      onToast(`Invalid session cookie: ${err}`);
    } finally {
      setImportingAuth(false);
    }
  };

  const handleSignOut = async () => {
    await api.signOutAccount().catch(() => {});
    onAccountChanged({ signedIn: false, name: null, handle: null, avatarUrl: null, source: null });
    onToast("Signed out of YouTube Music");
  };

  const handleExportBackup = async () => {
    try {
      const json = await api.exportBackupJson();
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `bitchord-backup-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
      onToast("Exported portable JSON backup");
    } catch (err) {
      onToast(`Export failed: ${err}`);
    }
  };

  const handleImportBackupFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const count = await api.importBackupJson(text);
      onLibraryChanged();
      onToast(`Restored ${count} items from backup`);
    } catch (err) {
      onToast(`Restore failed: ${err}`);
    } finally {
      e.target.value = "";
    }
  };

  return (
    <div className="settings-frame">
      <div className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-subtitle">
            Account, appearance, Now Playing, Video &amp; Motion, lyrics, Discord RPC, backup, and Rust audio engine
          </p>
        </div>
      </div>

      {/* Phase 3: YouTube Music Account & DPAPI Browser Cookie Import */}
      <section className="settings-group">
        <div className="settings-group-title">YouTube Music Account</div>
        <div className="settings-card">
          {account.signedIn ? (
            <div className="settings-row">
              <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                {account.avatarUrl ? (
                  <img src={account.avatarUrl} alt="" className="sidebar-avatar" style={{ width: 38, height: 38 }} />
                ) : (
                  <div className="sidebar-avatar-fallback" style={{ width: 38, height: 38 }}>
                    <UserCheck size={18} />
                  </div>
                )}
                <div>
                  <div className="settings-row-label">{account.name ?? "YouTube Music Account"}</div>
                  <div className="settings-row-desc">
                    {account.handle ? `${account.handle} • ` : ""}
                    Signed in via {account.source ?? "Cookie"} (sealed with Windows DPAPI)
                  </div>
                </div>
              </div>
              <button className="icon-action-btn" onClick={handleSignOut}>
                <LogOut size={14} />
                <span>Sign Out</span>
              </button>
            </div>
          ) : (
            <>
              <div className="settings-row">
                <div>
                  <div className="settings-row-label">Import Browser Session (Windows DPAPI)</div>
                  <div className="settings-row-desc">
                    Securely read your existing YouTube Music login from Edge, Chrome, Brave, or Firefox
                  </div>
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  {browserProfiles.length > 0 ? (
                    <>
                      <select
                        className="settings-select"
                        value={selectedProfile}
                        onChange={(e) => setSelectedProfile(e.target.value)}
                        aria-label="Browser profile"
                      >
                        {browserProfiles.map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.label}
                          </option>
                        ))}
                      </select>
                      <button
                        className="primary-pill-btn"
                        style={{ height: 32, padding: "0 14px", fontSize: 12.5 }}
                        onClick={handleImportBrowser}
                        disabled={importingAuth}
                      >
                        {importingAuth ? (
                          <Loader2 size={14} className="spin" />
                        ) : (
                          <>
                            <Globe size={14} />
                            <span>Import</span>
                          </>
                        )}
                      </button>
                    </>
                  ) : (
                    <span className="status-pill">No local browser profiles found</span>
                  )}
                </div>
              </div>

              <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch" }}>
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                  <div>
                    <div className="settings-row-label">Manual Cookie Sign-In</div>
                    <div className="settings-row-desc">
                      Paste a `music.youtube.com` Cookie header containing `SAPISID` (encrypted via DPAPI at rest)
                    </div>
                  </div>
                  <button
                    className="icon-action-btn"
                    onClick={() => setShowManualCookie((v) => !v)}
                  >
                    <KeyRound size={14} />
                    <span>{showManualCookie ? "Hide" : "Paste Cookie"}</span>
                  </button>
                </div>

                {showManualCookie && (
                  <div style={{ display: "flex", gap: 8, marginTop: 10 }}>
                    <input
                      type="password"
                      className="inline-text-input"
                      placeholder="SAPISID=...; SID=...; HSID=..."
                      value={manualCookie}
                      onChange={(e) => setManualCookie(e.target.value)}
                    />
                    <button
                      className="primary-pill-btn"
                      style={{ height: 34, padding: "0 14px" }}
                      onClick={handleManualCookie}
                      disabled={importingAuth || !manualCookie.trim()}
                    >
                      Save Session
                    </button>
                  </div>
                )}
              </div>
            </>
          )}
        </div>
      </section>

      {/* Appearance */}
      <section className="settings-group">
        <div className="settings-group-title">Appearance</div>
        <div className="settings-card">
          <div className="settings-row">
            <div>
              <div className="settings-row-label">Theme</div>
              <div className="settings-row-desc">
                BitChord palettes with live Windows DWM Dark Mode sync
              </div>
            </div>
            <div className="segmented-control">
              {THEMES.map((t) => (
                <button
                  key={t.id}
                  className={`segmented-option ${settings.theme === t.id ? "active" : ""}`}
                  onClick={() => patch({ theme: t.id })}
                >
                  {t.label}
                </button>
              ))}
            </div>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Player Bar Style</div>
              <div className="settings-row-desc">
                Choose between BitChord’s floating glass pill or integrated macOS-style top bar
              </div>
            </div>
            <div className="segmented-control">
              {PLAYER_STYLES.map((s) => (
                <button
                  key={s.id}
                  className={`segmented-option ${settings.playerStyle === s.id ? "active" : ""}`}
                  onClick={() => patch({ playerStyle: s.id })}
                >
                  {s.label}
                </button>
              ))}
            </div>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Backdrop Blur</div>
              <div className="settings-row-desc">
                Frosted translucent surfaces on floating player, sidebar, and modals
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.blurEnabled ? "on" : ""}`}
              onClick={() => patch({ blurEnabled: !settings.blurEnabled })}
              role="switch"
              aria-checked={settings.blurEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Windows 11 Mica Backdrop</div>
              <div className="settings-row-desc">
                {winCaps.supportsMica
                  ? `Supported on Windows 11 (Build ${winCaps.buildNumber}). Disabled automatically in Pitch Black.`
                  : "Requires Windows 11 22H2+ (Build 22621+) for native DWM Mica."}
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.micaEnabled ? "on" : ""}`}
              onClick={() => patch({ micaEnabled: !settings.micaEnabled })}
              role="switch"
              aria-checked={settings.micaEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>
        </div>
      </section>

      {/* Now Playing & Synchronized Lyrics */}
      <section className="settings-group">
        <div className="settings-group-title">Now Playing &amp; Lyrics</div>
        <div className="settings-card">
          <div className="settings-row">
            <div>
              <div className="settings-row-label">Fullscreen Player Layout</div>
              <div className="settings-row-desc">
                Classic 2-column split or Centered artwork that splits when Lyrics/Queue opens
              </div>
            </div>
            <div className="segmented-control">
              {PLAYER_LAYOUTS.map((l) => (
                <button
                  key={l.id}
                  className={`segmented-option ${settings.playerLayout === l.id ? "active" : ""}`}
                  onClick={() => patch({ playerLayout: l.id })}
                >
                  {l.label}
                </button>
              ))}
            </div>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Dynamic Mesh Gradients</div>
              <div className="settings-row-desc">
                Animated fluid background generated live from each track’s artwork palette
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.meshGradientEnabled ? "on" : ""}`}
              onClick={() => patch({ meshGradientEnabled: !settings.meshGradientEnabled })}
              role="switch"
              aria-checked={settings.meshGradientEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Lyrics Translation</div>
              <div className="settings-row-desc">
                Display inline translated lyrics beneath each synchronized line
              </div>
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <select
                className="settings-select"
                value={settings.lyricsTranslationLang}
                onChange={(e) => patch({ lyricsTranslationLang: e.target.value })}
                aria-label="Lyrics translation target language"
              >
                {TRANSLATION_LANGS.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.label}
                  </option>
                ))}
              </select>
              <button
                className={`toggle-switch ${settings.lyricsTranslationEnabled ? "on" : ""}`}
                onClick={() =>
                  patch({ lyricsTranslationEnabled: !settings.lyricsTranslationEnabled })
                }
                role="switch"
                aria-checked={settings.lyricsTranslationEnabled}
              >
                <span className="toggle-knob" />
              </button>
            </div>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Lyrics Romanization</div>
              <div className="settings-row-desc">
                Show phonetic Latin transliteration for Japanese, Korean, Chinese, and Cyrillic tracks
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.lyricsRomanizationEnabled ? "on" : ""}`}
              onClick={() =>
                patch({ lyricsRomanizationEnabled: !settings.lyricsRomanizationEnabled })
              }
              role="switch"
              aria-checked={settings.lyricsRomanizationEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Lyrics Typography Scale</div>
              <div className="settings-row-desc">
                Adjust lyric font size ({Math.round(settings.lyricsFontScale * 100)}%)
              </div>
            </div>
            <div style={{ width: 150, display: "flex", alignItems: "center" }}>
              <input
                type="range"
                className="thin-slider"
                min={0.8}
                max={1.35}
                step={0.05}
                value={settings.lyricsFontScale}
                onChange={(e) => patch({ lyricsFontScale: Number(e.target.value) })}
              />
            </div>
          </div>
        </div>
      </section>

      {/* Phase 4: Unified Video Engine & Motion Artwork */}
      <section className="settings-group">
        <div className="settings-group-title">Video &amp; Motion</div>
        <div className="settings-card">
          <div className="settings-row">
            <div>
              <div className="settings-row-label">Music Videos (Synced to WASAPI Audio)</div>
              <div className="settings-row-desc">
                Enable Song / Video toggle in Now Playing and Picture-in-Picture (Ctrl+P)
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.musicVideoEnabled ? "on" : ""}`}
              onClick={() => patch({ musicVideoEnabled: !settings.musicVideoEnabled })}
              role="switch"
              aria-checked={settings.musicVideoEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Preferred Video Quality</div>
              <div className="settings-row-desc">
                Maximum vertical resolution requested from YouTube’s adaptive video streams
              </div>
            </div>
            <select
              className="settings-select"
              value={settings.preferredVideoHeight}
              onChange={(e) => patch({ preferredVideoHeight: Number(e.target.value) })}
              aria-label="Preferred video resolution"
            >
              <option value={360}>360p (Data Saver)</option>
              <option value={480}>480p (SD)</option>
              <option value={720}>720p (HD)</option>
              <option value={1080}>1080p (Full HD)</option>
            </select>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Apple Artist Motion &amp; Wordmarks</div>
              <div className="settings-row-desc">
                Loop cinematic HLS artist banners and transparent stylized wordmarks on Artist pages
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.artistMotionEnabled ? "on" : ""}`}
              onClick={() => patch({ artistMotionEnabled: !settings.artistMotionEnabled })}
              role="switch"
              aria-checked={settings.artistMotionEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Animated Album Artwork</div>
              <div className="settings-row-desc">
                Replace static square artwork with Apple Music’s looping motion cover when available
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.animatedArtworkEnabled ? "on" : ""}`}
              onClick={() => patch({ animatedArtworkEnabled: !settings.animatedArtworkEnabled })}
              role="switch"
              aria-checked={settings.animatedArtworkEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>
        </div>
      </section>

      {/* Phase 5: Scrobbling (Last.fm & ListenBrainz) */}
      <section className="settings-group">
        <div className="settings-group-title">Scrobbling (Last.fm &amp; ListenBrainz)</div>
        <div className="settings-card">
          <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch" }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
              <div>
                <div className="settings-row-label">ListenBrainz</div>
                <div className="settings-row-desc">
                  {scrobbleStatus.listenbrainzConnected
                    ? `Connected as ${scrobbleStatus.listenbrainzUsername ?? "Listener"} • ${scrobbleStatus.scrobbledCount} scrobbles`
                    : "Paste your ListenBrainz user token (encrypted at rest with Windows DPAPI)"}
                </div>
              </div>
              <span
                className="status-pill"
                style={{
                  color: scrobbleStatus.listenbrainzConnected ? "#30D158" : "var(--secondary)",
                  borderColor: scrobbleStatus.listenbrainzConnected
                    ? "rgba(48,209,88,0.4)"
                    : "var(--card-edge)",
                }}
              >
                {scrobbleStatus.listenbrainzConnected ? "Connected" : "Not Connected"}
              </span>
            </div>
            <div style={{ display: "flex", gap: 8, marginTop: 10 }}>
              <input
                type="password"
                className="inline-text-input"
                placeholder="ListenBrainz User Token"
                value={lbToken}
                onChange={(e) => setLbToken(e.target.value)}
              />
              <button
                className="primary-pill-btn"
                style={{ height: 34, padding: "0 14px", fontSize: 12.5 }}
                onClick={handleConnectListenBrainz}
                disabled={!lbToken.trim()}
              >
                Connect
              </button>
            </div>
          </div>

          <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch" }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
              <div>
                <div className="settings-row-label">Last.fm (MD5 Signed API)</div>
                <div className="settings-row-desc">
                  {scrobbleStatus.lastfmConnected
                    ? `Connected as ${scrobbleStatus.lastfmUsername ?? "User"} • Auto-scrobbles at ${scrobbleStatus.scrobbleThresholdPct}%`
                    : "Connect using your Last.fm API key & secret (sealed via Windows DPAPI)"}
                </div>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <span
                  className="status-pill"
                  style={{
                    color: scrobbleStatus.lastfmConnected ? "#30D158" : "var(--secondary)",
                    borderColor: scrobbleStatus.lastfmConnected
                      ? "rgba(48,209,88,0.4)"
                      : "var(--card-edge)",
                  }}
                >
                  {scrobbleStatus.lastfmConnected ? "Connected" : "Not Connected"}
                </span>
                <button
                  className="icon-action-btn"
                  onClick={() => setShowLastfmForm((v) => !v)}
                >
                  <span>{showLastfmForm ? "Hide" : "Configure"}</span>
                </button>
              </div>
            </div>

            {showLastfmForm && (
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8, marginTop: 10 }}>
                <input
                  className="inline-text-input"
                  placeholder="Last.fm API Key"
                  value={lfmKey}
                  onChange={(e) => setLfmKey(e.target.value)}
                />
                <input
                  type="password"
                  className="inline-text-input"
                  placeholder="Last.fm API Secret"
                  value={lfmSecret}
                  onChange={(e) => setLfmSecret(e.target.value)}
                />
                <input
                  className="inline-text-input"
                  placeholder="Username"
                  value={lfmUser}
                  onChange={(e) => setLfmUser(e.target.value)}
                />
                <div style={{ display: "flex", gap: 8 }}>
                  <input
                    type="password"
                    className="inline-text-input"
                    placeholder="Password"
                    value={lfmPassOrSk}
                    onChange={(e) => setLfmPassOrSk(e.target.value)}
                  />
                  <button
                    className="primary-pill-btn"
                    style={{ height: 34, padding: "0 14px", fontSize: 12.5 }}
                    onClick={handleConnectLastFm}
                  >
                    Sign In
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      </section>

      {/* Integrations & Backup */}
      <section className="settings-group">
        <div className="settings-group-title">Integrations &amp; Backup</div>
        <div className="settings-card">
          <div className="settings-row">
            <div>
              <div className="settings-row-label">Discord Rich Presence (Local IPC)</div>
              <div className="settings-row-desc">
                Share your live track, artwork, and progress via Windows named pipe—no account token needed
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.discordRpcEnabled ? "on" : ""}`}
              onClick={() => patch({ discordRpcEnabled: !settings.discordRpcEnabled })}
              role="switch"
              aria-checked={settings.discordRpcEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Discord Client Status</div>
              <div className="settings-row-desc">{discord.statusText}</div>
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <span
                className="status-pill"
                style={{
                  color: discord.connected ? "#30D158" : "var(--secondary)",
                  borderColor: discord.connected ? "rgba(48,209,88,0.4)" : "var(--card-edge)",
                }}
              >
                {discord.connected ? "Connected" : "Idle"}
              </span>
              <button
                className="icon-action-btn"
                onClick={handleRefreshDiscord}
                disabled={refreshingDiscord || !settings.discordRpcEnabled}
              >
                <RefreshCw size={13} className={refreshingDiscord ? "spin" : ""} />
                <span>Reconnect</span>
              </button>
            </div>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Portable JSON Backup &amp; Restore</div>
              <div className="settings-row-desc">
                Export or restore liked songs, playlists, and Replay listening history
              </div>
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              <button className="icon-action-btn" onClick={handleExportBackup}>
                <Download size={14} />
                <span>Export JSON</span>
              </button>
              <button
                className="icon-action-btn"
                onClick={() => backupInputRef.current?.click()}
              >
                <Upload size={14} />
                <span>Restore JSON</span>
              </button>
              <input
                ref={backupInputRef}
                type="file"
                accept="application/json"
                style={{ display: "none" }}
                onChange={handleImportBackupFile}
              />
            </div>
          </div>
        </div>
      </section>

      {/* Audio & Playback */}
      <section className="settings-group">
        <div className="settings-group-title">Audio &amp; Playback</div>
        <div className="settings-card">
          <div className="settings-row">
            <div>
              <div className="settings-row-label">Audio Output Device</div>
              <div className="settings-row-desc">
                Native WASAPI output on Windows via Rust CPAL audio thread
              </div>
            </div>
            <select
              className="settings-select"
              value={settings.outputDevice ?? ""}
              onChange={(e) =>
                patch({ outputDevice: e.target.value === "" ? null : e.target.value })
              }
            >
              <option value="">System Default</option>
              {devices.map((d) => (
                <option key={d.name} value={d.name}>
                  {d.name} {d.isDefault ? "(Default)" : ""}
                </option>
              ))}
            </select>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Streaming Quality</div>
              <div className="settings-row-desc">
                Maximum bitrate ceiling for YouTube Music audio stream selection
              </div>
            </div>
            <select
              className="settings-select"
              value={settings.audioQuality}
              onChange={(e) => patch({ audioQuality: e.target.value as AudioQuality })}
            >
              {QUALITIES.map((q) => (
                <option key={q.id} value={q.id}>
                  {q.label}
                </option>
              ))}
            </select>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">Loudness Normalization</div>
              <div className="settings-row-desc">
                Uses YouTube’s per-track loudnessDb metadata to balance playback volume
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.loudnessNormalization ? "on" : ""}`}
              onClick={() => patch({ loudnessNormalization: !settings.loudnessNormalization })}
              role="switch"
              aria-checked={settings.loudnessNormalization}
            >
              <span className="toggle-knob" />
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">AutoPlay Radio</div>
              <div className="settings-row-desc">
                Automatically queue similar tracks via RDAMVM mix after a single song
              </div>
            </div>
            <button
              className={`toggle-switch ${settings.autoplayEnabled ? "on" : ""}`}
              onClick={() => patch({ autoplayEnabled: !settings.autoplayEnabled })}
              role="switch"
              aria-checked={settings.autoplayEnabled}
            >
              <span className="toggle-knob" />
            </button>
          </div>
        </div>
      </section>

      {/* Shortcuts & About */}
      <section className="settings-group">
        <div className="settings-group-title">Shortcuts &amp; About</div>
        <div className="settings-card">
          <div className="settings-row">
            <div>
              <div className="settings-row-label">Keyboard Shortcuts</div>
              <div className="settings-row-desc">
                Matches BitChord Desktop shortcuts (Ctrl+K, Ctrl+Alt+L, Ctrl+M, Ctrl+P, Space)
              </div>
            </div>
            <button className="icon-action-btn" onClick={onOpenShortcuts}>
              <Keyboard size={14} />
              <span>View Shortcuts (Ctrl+/)</span>
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-row-label">BitChord Desktop (Rust + Tauri 2)</div>
              <div className="settings-row-desc">
                v0.5.0 • Phase 5 Complete (AutoMix AI, 10-Band EQ, QuickJS Modules, Scrobbling, Cross Control, Listen Together) • GPL-3.0
              </div>
            </div>
            <span className="nav-badge" style={{ marginLeft: 0 }}>
              {winCaps.isWindows ? `Windows Build ${winCaps.buildNumber}` : "Preview Runtime"}
            </span>
          </div>
        </div>
      </section>
    </div>
  );
}
