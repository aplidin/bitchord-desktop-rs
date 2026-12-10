import { useEffect } from "react";

export interface ShortcutDefinition {
  id: string;
  category: "General" | "Playback" | "Navigation" | "Lyrics";
  label: string;
  keycaps: string[];
}

export const BITCHORD_SHORTCUTS: ShortcutDefinition[] = [
  { id: "quick_search", category: "General", label: "Open Quick Search", keycaps: ["Ctrl", "K"] },
  { id: "shortcuts", category: "General", label: "Toggle Keyboard Shortcuts", keycaps: ["Ctrl", "/"] },
  { id: "mini_player", category: "General", label: "Toggle Mini Player", keycaps: ["Ctrl", "M"] },
  { id: "pip", category: "General", label: "Toggle Picture-in-Picture", keycaps: ["Ctrl", "P"] },
  { id: "play_pause", category: "Playback", label: "Play / Pause", keycaps: ["Space"] },
  { id: "prev", category: "Playback", label: "Previous track", keycaps: ["Ctrl", "←"] },
  { id: "next", category: "Playback", label: "Next track", keycaps: ["Ctrl", "→"] },
  { id: "seek_back", category: "Playback", label: "Seek backward 10s", keycaps: ["Shift", "←"] },
  { id: "seek_fwd", category: "Playback", label: "Seek forward 10s", keycaps: ["Shift", "→"] },
  { id: "vol_up", category: "Playback", label: "Volume up", keycaps: ["Alt", "↑"] },
  { id: "vol_down", category: "Playback", label: "Volume down", keycaps: ["Alt", "↓"] },
  { id: "shuffle", category: "Playback", label: "Toggle Shuffle", keycaps: ["Alt", "S"] },
  { id: "repeat", category: "Playback", label: "Cycle Repeat", keycaps: ["Alt", "R"] },
  { id: "home", category: "Navigation", label: "Go to Home", keycaps: ["Alt", "Shift", "H"] },
  { id: "search_page", category: "Navigation", label: "Open Search page", keycaps: ["Ctrl", "Shift", "L"] },
  { id: "queue", category: "Navigation", label: "Toggle Up Next queue", keycaps: ["Ctrl", "Q"] },
  { id: "lyrics", category: "Lyrics", label: "Toggle Now Playing Lyrics", keycaps: ["Ctrl", "Alt", "L"] },
];

export interface ShortcutHandlers {
  onQuickSearch: () => void;
  onToggleShortcuts: () => void;
  onPlayPause: () => void;
  onNext: () => void;
  onPrevious: () => void;
  onSeekDelta: (deltaMs: number) => void;
  onVolumeDelta: (delta: number) => void;
  onToggleShuffle: () => void;
  onCycleRepeat: () => void;
  onGoHome: () => void;
  onGoSearch: () => void;
  onToggleQueue: () => void;
  onToggleLyrics: () => void;
  onToggleMiniPlayer: () => void;
  onTogglePip: () => void;
  onEscape: () => void;
  modalOpen: boolean;
}

function isEditableElement(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

export function useShortcuts(handlers: ShortcutHandlers) {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.repeat) return;
      const editable = isEditableElement(e.target);
      const key = e.key.toLowerCase();

      if (e.key === "Escape") {
        handlers.onEscape();
        return;
      }

      if (e.ctrlKey && !e.altKey && !e.shiftKey && key === "k") {
        e.preventDefault();
        handlers.onQuickSearch();
        return;
      }
      if (e.ctrlKey && !e.altKey && !e.shiftKey && (key === "/" || e.code === "Slash")) {
        e.preventDefault();
        handlers.onToggleShortcuts();
        return;
      }

      if (handlers.modalOpen || editable) return;

      if (!e.ctrlKey && !e.altKey && !e.shiftKey && e.code === "Space") {
        e.preventDefault();
        handlers.onPlayPause();
      } else if (e.ctrlKey && e.altKey && !e.shiftKey && key === "l") {
        e.preventDefault();
        handlers.onToggleLyrics();
      } else if (e.ctrlKey && !e.altKey && !e.shiftKey && key === "m") {
        e.preventDefault();
        handlers.onToggleMiniPlayer();
      } else if (e.ctrlKey && !e.altKey && !e.shiftKey && key === "p") {
        e.preventDefault();
        handlers.onTogglePip();
      } else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key === "ArrowLeft") {
        e.preventDefault();
        handlers.onPrevious();
      } else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key === "ArrowRight") {
        e.preventDefault();
        handlers.onNext();
      } else if (!e.ctrlKey && !e.altKey && e.shiftKey && e.key === "ArrowLeft") {
        e.preventDefault();
        handlers.onSeekDelta(-10_000);
      } else if (!e.ctrlKey && !e.altKey && e.shiftKey && e.key === "ArrowRight") {
        e.preventDefault();
        handlers.onSeekDelta(10_000);
      } else if (!e.ctrlKey && e.altKey && !e.shiftKey && e.key === "ArrowUp") {
        e.preventDefault();
        handlers.onVolumeDelta(0.05);
      } else if (!e.ctrlKey && e.altKey && !e.shiftKey && e.key === "ArrowDown") {
        e.preventDefault();
        handlers.onVolumeDelta(-0.05);
      } else if (!e.ctrlKey && e.altKey && !e.shiftKey && key === "s") {
        e.preventDefault();
        handlers.onToggleShuffle();
      } else if (!e.ctrlKey && e.altKey && !e.shiftKey && key === "r") {
        e.preventDefault();
        handlers.onCycleRepeat();
      } else if (!e.ctrlKey && e.altKey && e.shiftKey && key === "h") {
        e.preventDefault();
        handlers.onGoHome();
      } else if (e.ctrlKey && !e.altKey && e.shiftKey && key === "l") {
        e.preventDefault();
        handlers.onGoSearch();
      } else if (e.ctrlKey && !e.altKey && !e.shiftKey && key === "q") {
        e.preventDefault();
        handlers.onToggleQueue();
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handlers]);
}
