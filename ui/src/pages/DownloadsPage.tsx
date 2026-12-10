import { useEffect, useState } from "react";
import { Download, FolderOpen, HardDrive, Play, Trash2 } from "lucide-react";
import { api } from "../api/tauri";
import type { DownloadEntry, DownloadProgress, NavRoute, Song } from "../api/types";

interface DownloadsPageProps {
  downloads: DownloadEntry[];
  activeDownloads: DownloadProgress[];
  currentVideoId: string | null;
  onRefresh: () => void;
  onPlaySong: (song: Song) => void;
  onNavigate: (route: NavRoute) => void;
  onToast: (msg: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function DownloadsPage({
  downloads,
  activeDownloads,
  currentVideoId,
  onRefresh,
  onPlaySong,
  onNavigate,
  onToast,
}: DownloadsPageProps) {
  const [downloadDir, setDownloadDir] = useState("");

  useEffect(() => {
    api.getDownloadDir().then(setDownloadDir).catch(() => {});
  }, []);

  const totalBytes = downloads.reduce((acc, d) => acc + d.sizeBytes, 0);

  const handleDelete = async (entry: DownloadEntry) => {
    try {
      await api.deleteDownload(entry.song.videoId);
      onRefresh();
      onToast(`Removed offline copy of "${entry.song.title}"`);
    } catch (err) {
      onToast(`Could not delete download: ${err}`);
    }
  };

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Downloads</h1>
          <p className="page-subtitle">
            {downloads.length} offline tracks • {formatBytes(totalBytes)} on disk
            {downloadDir ? ` • ${downloadDir}` : ""}
          </p>
        </div>
        {downloads.length > 0 && (
          <button
            className="primary-pill-btn"
            onClick={() =>
              api.playQueue(
                downloads.map((d) => d.song),
                0,
                "Offline Downloads",
                false,
              )
            }
          >
            <Play size={15} fill="currentColor" />
            <span>Play Offline</span>
          </button>
        )}
      </div>

      {/* Active Downloads Queue */}
      {activeDownloads.length > 0 && (
        <section className="shelf-section">
          <div className="shelf-header">
            <h2 className="shelf-title">Downloading ({activeDownloads.length})</h2>
          </div>
          <div className="settings-card">
            {activeDownloads.map((item) => {
              const pct =
                item.totalBytes && item.totalBytes > 0
                  ? Math.min(100, Math.round((item.downloadedBytes / item.totalBytes) * 100))
                  : 0;
              return (
                <div key={item.videoId} className="settings-row">
                  <div style={{ display: "flex", alignItems: "center", gap: 12, flex: 1, minWidth: 0 }}>
                    {item.thumbnailUrl ? (
                      <img src={item.thumbnailUrl} alt="" className="track-thumb-sm" />
                    ) : (
                      <div className="track-thumb-sm" />
                    )}
                    <div className="track-meta" style={{ flex: 1 }}>
                      <div className="track-title">{item.title}</div>
                      <div className="track-artist">
                        {item.artist} • {item.status} ({formatBytes(item.downloadedBytes)}
                        {item.totalBytes ? ` / ${formatBytes(item.totalBytes)}` : ""})
                      </div>
                      <div className="download-bar-track" style={{ marginTop: 6 }}>
                        <div className="download-bar-fill" style={{ width: `${pct}%` }} />
                      </div>
                    </div>
                  </div>
                  <span className="nav-badge">{pct}%</span>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Completed Offline Tracks */}
      {downloads.length === 0 ? (
        <div className="empty-state">
          <HardDrive size={40} strokeWidth={1.4} />
          <h2>No offline tracks yet</h2>
          <p style={{ maxWidth: 440 }}>
            Click the download icon on any track in Home, Search, or an Album to store an offline copy on your PC. Downloaded tracks play instantaneously with zero network usage.
          </p>
        </div>
      ) : (
        <section className="shelf-section">
          <div className="shelf-header">
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <Download size={18} color="var(--nav-accent)" />
              <h2 className="shelf-title">Saved on This PC</h2>
            </div>
            {downloadDir && (
              <span style={{ fontSize: 12, color: "var(--secondary)", display: "inline-flex", alignItems: "center", gap: 6 }}>
                <FolderOpen size={14} />
                <span>{downloadDir}</span>
              </span>
            )}
          </div>

          <div className="settings-card">
            {downloads.map((entry) => {
              const isCurrent = entry.song.videoId === currentVideoId;
              return (
                <div
                  key={entry.song.videoId}
                  className="settings-row"
                  style={{ cursor: "pointer" }}
                  onClick={() => onPlaySong(entry.song)}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 0, flex: 1 }}>
                    {entry.song.thumbnailUrl ? (
                      <img src={entry.song.thumbnailUrl} alt="" className="track-thumb" />
                    ) : (
                      <div className="track-thumb" />
                    )}
                    <div className="track-meta" style={{ flex: 1 }}>
                      <div
                        className="track-title"
                        style={isCurrent ? { color: "var(--nav-accent)" } : undefined}
                      >
                        {entry.song.title}
                      </div>
                      <div className="track-artist">
                        {entry.song.artists[0]?.browseId ? (
                          <button
                            className="track-artist-link"
                            onClick={(e) => {
                              e.stopPropagation();
                              onNavigate({
                                page: "artist",
                                browseId: entry.song.artists[0].browseId!,
                                nameHint: entry.song.artists[0].name,
                              });
                            }}
                          >
                            {entry.song.artistText}
                          </button>
                        ) : (
                          entry.song.artistText
                        )}{" "}
                        • {entry.codec} • {entry.bitrateKbps} kbps • {formatBytes(entry.sizeBytes)}
                      </div>
                    </div>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                    <button
                      className="micro-icon-btn"
                      title="Play offline"
                      onClick={(e) => {
                        e.stopPropagation();
                        onPlaySong(entry.song);
                      }}
                    >
                      <Play size={14} fill="currentColor" />
                    </button>
                    <button
                      className="micro-icon-btn"
                      title="Delete offline file"
                      onClick={(e) => {
                        e.stopPropagation();
                        handleDelete(entry);
                      }}
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}
