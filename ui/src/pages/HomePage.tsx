import { useCallback, useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import { api } from "../api/tauri";
import type { HomePageData, NavRoute, Song } from "../api/types";
import { ShelfRow } from "../components/ShelfRow";

interface HomePageProps {
  currentVideoId: string | null;
  onNavigate: (route: NavRoute) => void;
  onPlaySong: (song: Song) => void;
  onToast: (msg: string) => void;
}

export function HomePage({
  currentVideoId,
  onNavigate,
  onPlaySong,
  onToast,
}: HomePageProps) {
  const [data, setData] = useState<HomePageData | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.browseHome();
      setData(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Home</h1>
          <p className="page-subtitle">YouTube Music picks, albums, and quick stations</p>
        </div>
        <button className="icon-action-btn" onClick={load} disabled={loading}>
          <RefreshCw size={14} className={loading ? "spin" : ""} />
          <span>Refresh</span>
        </button>
      </div>

      {error && (
        <div className="error-banner">
          <span>Could not load YouTube Music home: {error}</span>
          <button className="icon-action-btn" onClick={load}>
            Retry
          </button>
        </div>
      )}

      {loading && !data ? (
        <div className="skeleton-grid">
          {Array.from({ length: 10 }).map((_, i) => (
            <div key={i} className="skeleton-card" />
          ))}
        </div>
      ) : (
        data?.shelves.map((shelf, idx) => (
          <ShelfRow
            key={`${shelf.title}-${idx}`}
            shelf={shelf}
            currentVideoId={currentVideoId}
            onNavigate={onNavigate}
            onPlaySong={onPlaySong}
            onToast={onToast}
          />
        ))
      )}
    </div>
  );
}
