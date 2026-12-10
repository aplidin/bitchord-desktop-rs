import { useEffect, useState } from "react";
import { api } from "../api/tauri";
import type { PlaybackSnapshot } from "../api/types";

const EMPTY_PLAYBACK: PlaybackSnapshot = {
  status: "idle",
  currentSong: null,
  positionMs: 0,
  durationMs: 0,
  volume: 0.85,
  muted: false,
  shuffle: false,
  repeat: "off",
  hasNext: false,
  hasPrevious: false,
  streamInfo: null,
  errorMessage: null,
  queue: {
    entries: [],
    currentIndex: null,
    shuffle: false,
    repeat: "off",
    sourceTitle: null,
  },
};

export function usePlayback() {
  const [playback, setPlayback] = useState<PlaybackSnapshot>(EMPTY_PLAYBACK);
  const [displayPosMs, setDisplayPosMs] = useState(0);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    api
      .getPlaybackState()
      .then((snap) => {
        if (active) {
          setPlayback(snap);
          setDisplayPosMs(snap.positionMs);
        }
      })
      .catch(() => {});

    api
      .subscribePlayback((snap) => {
        if (active) {
          setPlayback(snap);
          setDisplayPosMs(snap.positionMs);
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

  // Smooth local playhead interpolation between 250ms Rust ticks
  useEffect(() => {
    if (playback.status !== "playing") return;
    const startedAt = performance.now();
    const basePos = playback.positionMs;
    const duration = playback.durationMs;

    let raf = 0;
    const tick = () => {
      const elapsed = performance.now() - startedAt;
      const next = duration > 0 ? Math.min(duration, basePos + elapsed) : basePos + elapsed;
      setDisplayPosMs(next);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playback.status, playback.positionMs, playback.durationMs]);

  return { playback, displayPosMs, setPlayback };
}
