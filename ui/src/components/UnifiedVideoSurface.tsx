import { useEffect, useRef, useState } from "react";
import Hls from "hls.js";

interface UnifiedVideoSurfaceProps {
  src: string | null;
  posterUrl?: string | null;
  /** When true, loops continuously as an ambient visual (Artist Motion / Animated Artwork). */
  loop?: boolean;
  /** Playback state synced from Rust AudioEngine when used for Music Videos. */
  isPlaying?: boolean;
  /** Master audio clock in ms for frame-accurate Music Video sync. */
  syncPositionMs?: number;
  className?: string;
  objectFit?: "cover" | "contain";
  onReady?: () => void;
  onError?: () => void;
}

/**
 * Unified Video Engine shared across Music Videos, Apple Artist Motion,
 * Animated Album Artwork, and Picture-in-Picture.
 * Handles both HLS (.m3u8 via hls.js) and direct MP4/WebM streams while keeping
 * audio exclusively owned by the Rust WASAPI engine (video element stays muted).
 */
export function UnifiedVideoSurface({
  src,
  posterUrl,
  loop = false,
  isPlaying = true,
  syncPositionMs,
  className = "unified-video",
  objectFit = "cover",
  onReady,
  onError,
}: UnifiedVideoSurfaceProps) {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
    const video = videoRef.current;
    if (!video || !src) return;

    let hls: Hls | null = null;
    const isHls = src.toLowerCase().includes(".m3u8");

    if (isHls && Hls.isSupported()) {
      hls = new Hls({
        enableWorker: true,
        lowLatencyMode: false,
        backBufferLength: 10,
      });
      hls.loadSource(src);
      hls.attachMedia(video);
      hls.on(Hls.Events.MANIFEST_PARSED, () => {
        onReady?.();
        if (isPlaying) {
          video.play().catch(() => {});
        }
      });
      hls.on(Hls.Events.ERROR, (_ev, data) => {
        if (data.fatal) {
          setFailed(true);
          onError?.();
        }
      });
    } else {
      video.src = src;
      video.load();
    }

    return () => {
      if (hls) {
        hls.destroy();
      } else {
        video.removeAttribute("src");
        video.load();
      }
    };
  }, [src]);

  // Keep play/pause synced with master audio engine
  useEffect(() => {
    const video = videoRef.current;
    if (!video || !src || failed) return;
    if (isPlaying) {
      video.play().catch(() => {});
    } else {
      video.pause();
    }
  }, [isPlaying, src, failed]);

  // Keep Music Video timeline synced within ±350ms of Rust WASAPI audio playhead
  useEffect(() => {
    if (loop || syncPositionMs === undefined) return;
    const video = videoRef.current;
    if (!video || !src || failed || video.readyState < 1) return;
    const targetSec = syncPositionMs / 1000;
    const drift = Math.abs(video.currentTime - targetSec);
    if (drift > 0.35) {
      try {
        video.currentTime = targetSec;
      } catch {
        // Ignore seek while buffering
      }
    }
  }, [syncPositionMs, loop, src, failed]);

  if (!src || failed) {
    return posterUrl ? (
      <img
        src={posterUrl}
        alt=""
        className={className}
        style={{ objectFit }}
      />
    ) : null;
  }

  return (
    <video
      ref={videoRef}
      className={className}
      style={{ objectFit }}
      poster={posterUrl ?? undefined}
      muted
      playsInline
      autoPlay={isPlaying}
      loop={loop}
      onCanPlay={() => onReady?.()}
      onError={() => {
        setFailed(true);
        onError?.();
      }}
    />
  );
}
