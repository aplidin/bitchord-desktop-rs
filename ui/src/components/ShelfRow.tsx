import { useRef } from "react";
import { ChevronLeft, ChevronRight, ListPlus, Play, Plus } from "lucide-react";
import { api, shelfItemToSong } from "../api/tauri";
import type { HomeShelf, NavRoute, ShelfItem, Song } from "../api/types";

interface ShelfRowProps {
  shelf: HomeShelf;
  currentVideoId: string | null;
  onNavigate: (route: NavRoute) => void;
  onPlaySong: (song: Song) => void;
  onToast: (message: string) => void;
}

export function ShelfRow({
  shelf,
  currentVideoId,
  onNavigate,
  onPlaySong,
  onToast,
}: ShelfRowProps) {
  const scrollRef = useRef<HTMLDivElement>(null);

  const scrollBy = (delta: number) => {
    scrollRef.current?.scrollBy({ left: delta, behavior: "smooth" });
  };

  const handleItemClick = (item: ShelfItem) => {
    if (item.kind === "song" || item.kind === "video") {
      const song = shelfItemToSong(item);
      if (song) onPlaySong(song);
      return;
    }
    if (item.kind === "artist" && item.browseId) {
      onNavigate({ page: "artist", browseId: item.browseId, nameHint: item.title });
      return;
    }
    if (item.browseId) {
      onNavigate({
        page: "collection",
        browseId: item.browseId,
        params: item.params,
        titleHint: item.title,
      });
      return;
    }
    if (item.playlistId) {
      api.playRadio(item.playlistId, item.videoId, item.title).catch((err) => {
        onToast(`Could not start radio: ${err}`);
      });
    }
  };

  const handlePlayBadge = (e: React.MouseEvent, item: ShelfItem) => {
    e.stopPropagation();
    if (item.videoId) {
      const song = shelfItemToSong(item);
      if (song) {
        onPlaySong(song);
        return;
      }
    }
    if (item.playlistId) {
      api.playRadio(item.playlistId, item.videoId, item.title).catch(() => {});
      return;
    }
    handleItemClick(item);
  };

  if (shelf.layout === "moodGrid") {
    return (
      <section className="shelf-section">
        <div className="shelf-header">
          <div>
            {shelf.strapline && <div className="shelf-strapline">{shelf.strapline}</div>}
            <h2 className="shelf-title">{shelf.title}</h2>
          </div>
        </div>
        <div className="mood-grid">
          {shelf.items.map((item, idx) => (
            <button
              key={`${item.title}-${idx}`}
              className="mood-pill"
              style={{ ["--mood-stripe" as string]: item.accentColor ?? "var(--nav-accent)" }}
              onClick={() => handleItemClick(item)}
            >
              {item.title}
            </button>
          ))}
        </div>
      </section>
    );
  }

  if (shelf.layout === "quickPicksList") {
    return (
      <section className="shelf-section">
        <div className="shelf-header">
          <div>
            {shelf.strapline && <div className="shelf-strapline">{shelf.strapline}</div>}
            <h2 className="shelf-title">{shelf.title}</h2>
          </div>
          <div className="shelf-nav-controls">
            <button className="shelf-scroll-btn" onClick={() => scrollBy(-420)} aria-label="Scroll left">
              <ChevronLeft size={16} />
            </button>
            <button className="shelf-scroll-btn" onClick={() => scrollBy(420)} aria-label="Scroll right">
              <ChevronRight size={16} />
            </button>
          </div>
        </div>

        <div className="quick-picks-grid" ref={scrollRef}>
          {shelf.items.map((item, idx) => {
            const isCurrent = Boolean(item.videoId && item.videoId === currentVideoId);
            const song = shelfItemToSong(item);
            return (
              <div
                key={`${item.videoId ?? item.browseId ?? item.title}-${idx}`}
                className={`quick-pick-cell ${isCurrent ? "playing" : ""}`}
                onClick={() => handleItemClick(item)}
              >
                {item.thumbnailUrl ? (
                  <img src={item.thumbnailUrl} alt="" className="track-thumb-sm" loading="lazy" />
                ) : (
                  <div className="track-thumb-sm" />
                )}
                <div className="track-meta" style={{ flex: 1 }}>
                  <div className="track-title-line">
                    <span className="track-title" style={isCurrent ? { color: "var(--nav-accent)" } : undefined}>
                      {item.title}
                    </span>
                    {item.isExplicit && <span className="explicit-tag">E</span>}
                  </div>
                  <div className="track-artist">{item.subtitle}</div>
                </div>
                {song && (
                  <div className="track-actions">
                    <button
                      className="micro-icon-btn"
                      title="Play Next"
                      onClick={(e) => {
                        e.stopPropagation();
                        api.queuePlayNext(song);
                        onToast(`Playing "${song.title}" next`);
                      }}
                    >
                      <ListPlus size={15} />
                    </button>
                    <button
                      className="micro-icon-btn"
                      title="Add to Queue"
                      onClick={(e) => {
                        e.stopPropagation();
                        api.queueAdd(song);
                        onToast(`Added "${song.title}" to queue`);
                      }}
                    >
                      <Plus size={15} />
                    </button>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </section>
    );
  }

  return (
    <section className="shelf-section">
      <div className="shelf-header">
        <div>
          {shelf.strapline && <div className="shelf-strapline">{shelf.strapline}</div>}
          <h2 className="shelf-title">{shelf.title}</h2>
        </div>
        <div className="shelf-nav-controls">
          <button className="shelf-scroll-btn" onClick={() => scrollBy(-540)} aria-label="Scroll left">
            <ChevronLeft size={16} />
          </button>
          <button className="shelf-scroll-btn" onClick={() => scrollBy(540)} aria-label="Scroll right">
            <ChevronRight size={16} />
          </button>
        </div>
      </div>

      <div className="shelf-carousel" ref={scrollRef}>
        {shelf.items.map((item, idx) => {
          const isVideo = shelf.layout === "videoCarousel" || item.kind === "video";
          const isArtist = item.kind === "artist";
          return (
            <article
              key={`${item.browseId ?? item.videoId ?? item.title}-${idx}`}
              className={`media-card ${isVideo ? "video-card" : ""} ${isArtist ? "artist-card" : ""}`}
              onClick={() => handleItemClick(item)}
            >
              <div className="media-card-art-wrap">
                {item.thumbnailUrl && (
                  <img
                    src={item.thumbnailUrl}
                    alt={item.title}
                    className="media-card-art"
                    loading="lazy"
                  />
                )}
                <div className="media-card-overlay">
                  <button
                    className="card-play-fab"
                    onClick={(e) => handlePlayBadge(e, item)}
                    aria-label={`Play ${item.title}`}
                  >
                    <Play size={16} fill="currentColor" style={{ marginLeft: 2 }} />
                  </button>
                </div>
              </div>
              <div className="media-card-title">{item.title}</div>
              <div className="media-card-sub">{item.subtitle}</div>
            </article>
          );
        })}
      </div>
    </section>
  );
}
