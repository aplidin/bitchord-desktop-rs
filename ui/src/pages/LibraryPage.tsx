import { useCallback, useEffect, useState } from "react";
import {
  Clock,
  Disc3,
  FolderPlus,
  HardDrive,
  Heart,
  ListMusic,
  Loader2,
  Play,
  Plus,
  RefreshCw,
  Shuffle,
  Sparkles,
  Trash2,
} from "lucide-react";
import { api } from "../api/tauri";
import type {
  LocalFolderInfo,
  LocalPlaylist,
  LocalTrackEntry,
  NavRoute,
  Song,
} from "../api/types";
import { TrackRow } from "../components/TrackRow";

type LibraryTab = "liked" | "playlists" | "local" | "recent";

interface LibraryPageProps {
  recentSongs: Song[];
  likedSongs: Song[];
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  currentVideoId: string | null;
  isPlaying: boolean;
  onToggleLike: (song: Song) => void;
  onDownload: (song: Song) => void;
  onNavigate: (route: NavRoute) => void;
  onPlaySong: (song: Song) => void;
  onToast: (msg: string) => void;
}

export function LibraryPage({
  recentSongs,
  likedSongs,
  likedIds,
  downloadedIds,
  currentVideoId,
  isPlaying,
  onToggleLike,
  onDownload,
  onNavigate,
  onPlaySong,
  onToast,
}: LibraryPageProps) {
  const [tab, setTab] = useState<LibraryTab>("liked");
  const [playlists, setPlaylists] = useState<LocalPlaylist[]>([]);
  const [selectedPlaylist, setSelectedPlaylist] = useState<LocalPlaylist | null>(null);
  const [newPlaylistName, setNewPlaylistName] = useState("");
  const [spotifyUrl, setSpotifyUrl] = useState("");
  const [importingSpotify, setImportingSpotify] = useState(false);

  const [localFolders, setLocalFolders] = useState<LocalFolderInfo[]>([]);
  const [localTracks, setLocalTracks] = useState<LocalTrackEntry[]>([]);
  const [folderInput, setFolderInput] = useState("");
  const [scanningLocal, setScanningLocal] = useState(false);

  const loadPlaylists = useCallback(async () => {
    const list = await api.listLocalPlaylists().catch(() => []);
    setPlaylists(list);
    setSelectedPlaylist((cur) => (cur ? list.find((p) => p.id === cur.id) ?? null : null));
  }, []);

  const loadLocal = useCallback(async () => {
    const [folders, tracks] = await Promise.all([
      api.listLocalMusicFolders().catch(() => []),
      api.listLocalMusicTracks().catch(() => []),
    ]);
    setLocalFolders(folders);
    setLocalTracks(tracks);
  }, []);

  useEffect(() => {
    loadPlaylists();
    loadLocal();
  }, [loadPlaylists, loadLocal]);

  const handleCreatePlaylist = async () => {
    const name = newPlaylistName.trim();
    if (!name) return;
    try {
      await api.createLocalPlaylist(name, null);
      setNewPlaylistName("");
      await loadPlaylists();
      onToast(`Created playlist "${name}"`);
    } catch (err) {
      onToast(`Could not create playlist: ${err}`);
    }
  };

  const handleImportSpotify = async () => {
    const url = spotifyUrl.trim();
    if (!url) return;
    setImportingSpotify(true);
    try {
      const res = await api.importSpotifyPlaylist(url);
      setSpotifyUrl("");
      await loadPlaylists();
      setSelectedPlaylist(res.playlist);
      onToast(
        `Imported "${res.playlist.name}" (${res.matchedTracks}/${res.totalSourceTracks} matched)`,
      );
    } catch (err) {
      onToast(`Spotify import failed: ${err}`);
    } finally {
      setImportingSpotify(false);
    }
  };

  const handleAddFolder = async () => {
    const path = folderInput.trim();
    if (!path) return;
    setScanningLocal(true);
    try {
      const found = await api.addLocalMusicFolder(path);
      setFolderInput("");
      await loadLocal();
      onToast(`Added folder — ${found} audio tracks indexed`);
    } catch (err) {
      onToast(`Could not scan folder: ${err}`);
    } finally {
      setScanningLocal(false);
    }
  };

  const handleRescanLocal = async () => {
    setScanningLocal(true);
    try {
      const total = await api.rescanLocalMusic();
      await loadLocal();
      onToast(`Rescanned local library (${total} tracks)`);
    } catch (err) {
      onToast(`Rescan error: ${err}`);
    } finally {
      setScanningLocal(false);
    }
  };

  return (
    <div>
      <div className="page-header" style={{ marginBottom: 18 }}>
        <div>
          <h1 className="page-title">Library</h1>
          <p className="page-subtitle">
            SQLite-backed likes, local &amp; Spotify-imported playlists, local music folders, and history
          </p>
        </div>
      </div>

      {/* Library Tabs */}
      <div className="filter-chips" style={{ marginBottom: 24 }}>
        <button
          className={`filter-chip ${tab === "liked" ? "active" : ""}`}
          onClick={() => setTab("liked")}
        >
          Liked Songs ({likedSongs.length})
        </button>
        <button
          className={`filter-chip ${tab === "playlists" ? "active" : ""}`}
          onClick={() => setTab("playlists")}
        >
          Playlists ({playlists.length})
        </button>
        <button
          className={`filter-chip ${tab === "local" ? "active" : ""}`}
          onClick={() => setTab("local")}
        >
          Local Music ({localTracks.length})
        </button>
        <button
          className={`filter-chip ${tab === "recent" ? "active" : ""}`}
          onClick={() => setTab("recent")}
        >
          Recently Played ({recentSongs.length})
        </button>
      </div>

      {/* TAB 1: LIKED SONGS */}
      {tab === "liked" && (
        <div>
          {likedSongs.length === 0 ? (
            <div className="empty-state">
              <Heart size={38} strokeWidth={1.4} />
              <h2>No liked songs yet</h2>
              <p>Click the heart icon on any track to save it permanently in your SQLite library.</p>
            </div>
          ) : (
            <section className="shelf-section">
              <div className="shelf-header">
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <Heart size={18} color="var(--nav-accent)" fill="var(--nav-accent)" />
                  <h2 className="shelf-title">Liked Songs</h2>
                </div>
                <div style={{ display: "flex", gap: 8 }}>
                  <button
                    className="primary-pill-btn"
                    onClick={() => api.playQueue(likedSongs, 0, "Liked Songs", false)}
                  >
                    <Play size={14} fill="currentColor" />
                    <span>Play All</span>
                  </button>
                  <button
                    className="secondary-pill-btn"
                    onClick={() => api.playQueue(likedSongs, 0, "Liked Songs", true)}
                  >
                    <Shuffle size={14} />
                    <span>Shuffle</span>
                  </button>
                </div>
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                {likedSongs.map((song, idx) => (
                  <TrackRow
                    key={`${song.videoId}-${idx}`}
                    song={song}
                    index={idx}
                    isCurrent={song.videoId === currentVideoId}
                    isPlaying={isPlaying}
                    isLiked={likedIds.has(song.videoId)}
                    isDownloaded={downloadedIds.has(song.videoId)}
                    onToggleLike={onToggleLike}
                    onDownload={onDownload}
                    onPlay={() => api.playQueue(likedSongs, idx, "Liked Songs", false)}
                    onNavigate={onNavigate}
                    onToast={onToast}
                  />
                ))}
              </div>
            </section>
          )}
        </div>
      )}

      {/* TAB 2: PLAYLISTS + SPOTIFY IMPORTER */}
      {tab === "playlists" && (
        <div>
          <div className="library-tool-grid">
            <div className="settings-card" style={{ padding: 16 }}>
              <div className="settings-row-label" style={{ marginBottom: 8, display: "flex", alignItems: "center", gap: 7 }}>
                <Plus size={15} color="var(--nav-accent)" />
                <span>Create Local Playlist</span>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <input
                  className="inline-text-input"
                  placeholder="Playlist name…"
                  value={newPlaylistName}
                  onChange={(e) => setNewPlaylistName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleCreatePlaylist();
                  }}
                />
                <button
                  className="icon-action-btn"
                  onClick={handleCreatePlaylist}
                  disabled={!newPlaylistName.trim()}
                >
                  Create
                </button>
              </div>
            </div>

            <div className="settings-card" style={{ padding: 16 }}>
              <div className="settings-row-label" style={{ marginBottom: 8, display: "flex", alignItems: "center", gap: 7 }}>
                <Sparkles size={15} color="#1DB954" />
                <span>Import Public Spotify Playlist</span>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <input
                  className="inline-text-input"
                  placeholder="https://open.spotify.com/playlist/..."
                  value={spotifyUrl}
                  onChange={(e) => setSpotifyUrl(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleImportSpotify();
                  }}
                />
                <button
                  className="primary-pill-btn"
                  style={{ height: 34, padding: "0 14px", background: "#1DB954", color: "#000" }}
                  onClick={handleImportSpotify}
                  disabled={importingSpotify || !spotifyUrl.trim()}
                >
                  {importingSpotify ? <Loader2 size={14} className="spin" /> : <span>Import</span>}
                </button>
              </div>
            </div>
          </div>

          {selectedPlaylist ? (
            <section className="shelf-section" style={{ marginTop: 22 }}>
              <div className="shelf-header">
                <div>
                  <button
                    className="track-artist-link"
                    style={{ fontSize: 12.5, marginBottom: 4 }}
                    onClick={() => setSelectedPlaylist(null)}
                  >
                    ← All Playlists
                  </button>
                  <h2 className="shelf-title">{selectedPlaylist.name}</h2>
                  {selectedPlaylist.description && (
                    <div style={{ fontSize: 12.5, color: "var(--secondary)" }}>
                      {selectedPlaylist.description}
                    </div>
                  )}
                </div>
                <div style={{ display: "flex", gap: 8 }}>
                  {selectedPlaylist.tracks.length > 0 && (
                    <button
                      className="primary-pill-btn"
                      onClick={() =>
                        api.playQueue(selectedPlaylist.tracks, 0, selectedPlaylist.name, false)
                      }
                    >
                      <Play size={14} fill="currentColor" />
                      <span>Play</span>
                    </button>
                  )}
                  <button
                    className="icon-action-btn"
                    onClick={async () => {
                      await api.deleteLocalPlaylist(selectedPlaylist.id);
                      setSelectedPlaylist(null);
                      await loadPlaylists();
                      onToast("Deleted playlist");
                    }}
                  >
                    <Trash2 size={14} />
                    <span>Delete</span>
                  </button>
                </div>
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                {selectedPlaylist.tracks.map((song, idx) => (
                  <TrackRow
                    key={`${song.videoId}-${idx}`}
                    song={song}
                    index={idx}
                    isCurrent={song.videoId === currentVideoId}
                    isPlaying={isPlaying}
                    isLiked={likedIds.has(song.videoId)}
                    isDownloaded={downloadedIds.has(song.videoId)}
                    onToggleLike={onToggleLike}
                    onDownload={onDownload}
                    onPlay={() =>
                      api.playQueue(selectedPlaylist.tracks, idx, selectedPlaylist.name, false)
                    }
                    onNavigate={onNavigate}
                    onToast={onToast}
                  />
                ))}
              </div>
            </section>
          ) : playlists.length === 0 ? (
            <div className="empty-state">
              <ListMusic size={38} strokeWidth={1.4} />
              <h2>No playlists yet</h2>
              <p>Create a local playlist or paste any public Spotify playlist link above to import it.</p>
            </div>
          ) : (
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fill, minmax(210px, 1fr))",
                gap: 16,
                marginTop: 22,
              }}
            >
              {playlists.map((pl) => (
                <article
                  key={pl.id}
                  className="media-card"
                  style={{ flex: "none" }}
                  onClick={() => setSelectedPlaylist(pl)}
                >
                  <div className="media-card-art-wrap">
                    {pl.coverUrl ? (
                      <img src={pl.coverUrl} alt={pl.name} className="media-card-art" />
                    ) : (
                      <div style={{ width: "100%", height: "100%", display: "grid", placeItems: "center" }}>
                        <ListMusic size={36} color="var(--secondary)" />
                      </div>
                    )}
                    <div className="media-card-overlay">
                      <button
                        className="card-play-fab"
                        onClick={(e) => {
                          e.stopPropagation();
                          if (pl.tracks.length > 0) {
                            api.playQueue(pl.tracks, 0, pl.name, false);
                          }
                        }}
                      >
                        <Play size={15} fill="currentColor" style={{ marginLeft: 2 }} />
                      </button>
                    </div>
                  </div>
                  <div className="media-card-title">{pl.name}</div>
                  <div className="media-card-sub">
                    {pl.tracks.length} tracks • {pl.source === "spotify" ? "Spotify Import" : "Local"}
                  </div>
                </article>
              ))}
            </div>
          )}
        </div>
      )}

      {/* TAB 3: LOCAL MUSIC LIBRARY */}
      {tab === "local" && (
        <div>
          <div className="settings-card" style={{ padding: 16, marginBottom: 20 }}>
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                marginBottom: 10,
                gap: 10,
              }}
            >
              <div className="settings-row-label" style={{ display: "flex", alignItems: "center", gap: 7 }}>
                <FolderPlus size={15} color="var(--nav-accent)" />
                <span>Watched Music Folders (MP3, FLAC, M4A, OGG, WAV)</span>
              </div>
              <button
                className="icon-action-btn"
                onClick={handleRescanLocal}
                disabled={scanningLocal || localFolders.length === 0}
              >
                <RefreshCw size={13} className={scanningLocal ? "spin" : ""} />
                <span>Rescan</span>
              </button>
            </div>

            <div style={{ display: "flex", gap: 8 }}>
              <input
                className="inline-text-input"
                placeholder="Folder path (e.g. C:\Users\You\Music)…"
                value={folderInput}
                onChange={(e) => setFolderInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleAddFolder();
                }}
              />
              <button
                className="primary-pill-btn"
                style={{ height: 34, padding: "0 16px" }}
                onClick={handleAddFolder}
                disabled={scanningLocal || !folderInput.trim()}
              >
                Add Folder
              </button>
            </div>

            {localFolders.length > 0 && (
              <div style={{ marginTop: 12, display: "flex", flexDirection: "column", gap: 6 }}>
                {localFolders.map((f) => (
                  <div
                    key={f.path}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      padding: "6px 10px",
                      borderRadius: 8,
                      background: "var(--surface-raised)",
                      fontSize: 12.5,
                    }}
                  >
                    <span>
                      {f.path} <span style={{ color: "var(--secondary)" }}>({f.trackCount} tracks)</span>
                    </span>
                    <button
                      className="micro-icon-btn"
                      onClick={async () => {
                        await api.removeLocalMusicFolder(f.path);
                        await loadLocal();
                      }}
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>

          {localTracks.length === 0 ? (
            <div className="empty-state">
              <HardDrive size={38} strokeWidth={1.4} />
              <h2>No local audio files indexed</h2>
              <p style={{ maxWidth: 420 }}>
                Add a folder above to scan FLAC, MP3, M4A, OGG, and WAV files with automatic tag reading and live folder watching.
              </p>
            </div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
              {localTracks.map((entry, idx) => (
                <TrackRow
                  key={entry.song.videoId}
                  song={entry.song}
                  index={idx}
                  isCurrent={entry.song.videoId === currentVideoId}
                  isPlaying={isPlaying}
                  isLiked={likedIds.has(entry.song.videoId)}
                  isDownloaded={true}
                  onToggleLike={onToggleLike}
                  onPlay={() =>
                    api.playQueue(
                      localTracks.map((t) => t.song),
                      idx,
                      "Local Music",
                      false,
                    )
                  }
                  onNavigate={onNavigate}
                  onToast={onToast}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {/* TAB 4: RECENTLY PLAYED */}
      {tab === "recent" && (
        <div>
          {recentSongs.length === 0 ? (
            <div className="empty-state">
              <Disc3 size={38} strokeWidth={1.4} />
              <h2>No listening history yet</h2>
              <p>Tracks you play are recorded automatically in SQLite.</p>
            </div>
          ) : (
            <section className="shelf-section">
              <div className="shelf-header">
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <Clock size={18} color="var(--nav-accent)" />
                  <h2 className="shelf-title">Recently Played</h2>
                </div>
                <button
                  className="primary-pill-btn"
                  onClick={() => api.playQueue(recentSongs, 0, "Recently Played", false)}
                >
                  <Play size={14} fill="currentColor" />
                  <span>Play All</span>
                </button>
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                {recentSongs.map((song, idx) => (
                  <TrackRow
                    key={`${song.videoId}-${idx}`}
                    song={song}
                    index={idx}
                    isCurrent={song.videoId === currentVideoId}
                    isPlaying={isPlaying}
                    isLiked={likedIds.has(song.videoId)}
                    isDownloaded={downloadedIds.has(song.videoId)}
                    onToggleLike={onToggleLike}
                    onDownload={onDownload}
                    onPlay={() => onPlaySong(song)}
                    onNavigate={onNavigate}
                    onToast={onToast}
                  />
                ))}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
