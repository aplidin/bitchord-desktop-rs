import { useEffect, useMemo, useRef, useState } from "react";
import { Globe, Languages, Loader2, Minus, Music2, Plus, Sparkles } from "lucide-react";
import { api } from "../api/tauri";
import type { AppSettings, LyricsData } from "../api/types";

const TARGET_LANGUAGES = [
  { code: "es", label: "Español" },
  { code: "en", label: "English" },
  { code: "pt", label: "Português" },
  { code: "fr", label: "Français" },
  { code: "de", label: "Deutsch" },
  { code: "ja", label: "日本語" },
  { code: "ko", label: "한국어" },
  { code: "zh-CN", label: "中文" },
];

interface LyricsViewProps {
  lyrics: LyricsData | null;
  loading: boolean;
  positionMs: number;
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings) => void;
  onSeek: (ms: number) => void;
}

export function LyricsView({
  lyrics,
  loading,
  positionMs,
  settings,
  onUpdateSettings,
  onSeek,
}: LyricsViewProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const lineRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const [userScrolling, setUserScrolling] = useState(false);
  const userScrollTimer = useRef<number | null>(null);

  const [translations, setTranslations] = useState<string[]>([]);
  const [romanizations, setRomanizations] = useState<string[]>([]);
  const [translating, setTranslating] = useState(false);

  const effectivePosMs = Math.max(0, positionMs + settings.lyricsOffsetMs);

  // Fetch translations when enabled
  useEffect(() => {
    if (!lyrics || !settings.lyricsTranslationEnabled) {
      setTranslations([]);
      return;
    }
    let active = true;
    setTranslating(true);
    api
      .translateLyrics(
        lyrics.videoId,
        lyrics.lines.map((l) => l.text),
        settings.lyricsTranslationLang,
      )
      .then((res) => {
        if (active) setTranslations(res.texts);
      })
      .catch(() => {
        if (active) setTranslations([]);
      })
      .finally(() => {
        if (active) setTranslating(false);
      });
    return () => {
      active = false;
    };
  }, [lyrics, settings.lyricsTranslationEnabled, settings.lyricsTranslationLang]);

  // Fetch romanizations when enabled
  useEffect(() => {
    if (!lyrics || !settings.lyricsRomanizationEnabled) {
      setRomanizations([]);
      return;
    }
    let active = true;
    api
      .romanizeLyrics(
        lyrics.videoId,
        lyrics.lines.map((l) => l.text),
      )
      .then((res) => {
        if (active) setRomanizations(res.texts);
      })
      .catch(() => {
        if (active) setRomanizations([]);
      });
    return () => {
      active = false;
    };
  }, [lyrics, settings.lyricsRomanizationEnabled]);

  const activeIndex = useMemo(() => {
    if (!lyrics || lyrics.syncKind === "plain") return -1;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      if (effectivePosMs >= lyrics.lines[i].startMs) {
        idx = i;
      } else {
        break;
      }
    }
    return idx;
  }, [lyrics, effectivePosMs]);

  // Auto-scroll active line cleanly to center
  useEffect(() => {
    if (userScrolling || activeIndex < 0) return;
    const el = lineRefs.current[activeIndex];
    if (el) {
      el.scrollIntoView({ behavior: "smooth", block: "center" });
    }
  }, [activeIndex, userScrolling]);

  const handleManualScroll = () => {
    setUserScrolling(true);
    if (userScrollTimer.current) window.clearTimeout(userScrollTimer.current);
    userScrollTimer.current = window.setTimeout(() => {
      setUserScrolling(false);
    }, 3600);
  };

  const patch = (partial: Partial<AppSettings>) => {
    onUpdateSettings({ ...settings, ...partial });
  };

  return (
    <div className="lyrics-panel">
      {/* Compact lyrics control strip */}
      <div className="lyrics-toolbar">
        <div className="lyrics-toolbar-left">
          {lyrics && (
            <span className="lyrics-provider-pill">
              <Sparkles size={12} />
              <span>
                {lyrics.provider}
                {lyrics.syncKind === "wordSynced"
                  ? " • Word Sync"
                  : lyrics.syncKind === "lineSynced"
                    ? " • Synced"
                    : " • Plain"}
              </span>
            </span>
          )}
        </div>

        <div className="lyrics-toolbar-right">
          {/* Sync offset adjuster */}
          <div className="lyrics-offset-group" title="Adjust lyric sync offset">
            <button
              className="lyrics-chip-btn"
              onClick={() => patch({ lyricsOffsetMs: settings.lyricsOffsetMs - 250 })}
              aria-label="Delay lyrics by 250ms"
            >
              <Minus size={12} />
            </button>
            <button
              className="lyrics-offset-val"
              onClick={() => patch({ lyricsOffsetMs: 0 })}
              title="Reset offset to 0ms"
            >
              {settings.lyricsOffsetMs >= 0 ? `+${settings.lyricsOffsetMs}` : settings.lyricsOffsetMs}ms
            </button>
            <button
              className="lyrics-chip-btn"
              onClick={() => patch({ lyricsOffsetMs: settings.lyricsOffsetMs + 250 })}
              aria-label="Advance lyrics by 250ms"
            >
              <Plus size={12} />
            </button>
          </div>

          <button
            className={`lyrics-chip-btn ${settings.lyricsRomanizationEnabled ? "active" : ""}`}
            onClick={() =>
              patch({ lyricsRomanizationEnabled: !settings.lyricsRomanizationEnabled })
            }
            title="Toggle romanization for non-Latin scripts"
          >
            <Globe size={13} />
            <span>Romaji</span>
          </button>

          <button
            className={`lyrics-chip-btn ${settings.lyricsTranslationEnabled ? "active" : ""}`}
            onClick={() =>
              patch({ lyricsTranslationEnabled: !settings.lyricsTranslationEnabled })
            }
            title="Toggle line translation"
          >
            {translating ? <Loader2 size={13} className="spin" /> : <Languages size={13} />}
            <span>Translate</span>
          </button>

          {settings.lyricsTranslationEnabled && (
            <select
              className="lyrics-lang-select"
              value={settings.lyricsTranslationLang}
              onChange={(e) => patch({ lyricsTranslationLang: e.target.value })}
              aria-label="Translation language"
            >
              {TARGET_LANGUAGES.map((l) => (
                <option key={l.code} value={l.code}>
                  {l.label}
                </option>
              ))}
            </select>
          )}
        </div>
      </div>

      {/* Lyrics viewport */}
      <div
        className="lyrics-scroll"
        ref={scrollRef}
        onWheel={handleManualScroll}
        onTouchMove={handleManualScroll}
        style={{ ["--lyrics-scale" as string]: settings.lyricsFontScale }}
      >
        {loading ? (
          <div className="lyrics-empty">
            <Loader2 size={28} className="spin" />
            <span>Finding synchronized lyrics…</span>
          </div>
        ) : !lyrics || lyrics.lines.length === 0 ? (
          <div className="lyrics-empty">
            <Music2 size={34} strokeWidth={1.5} />
            <strong>No lyrics available</strong>
            <span>Try another track or check your connection.</span>
          </div>
        ) : (
          <div className="lyrics-lines">
            {lyrics.lines.map((line, idx) => {
              const isActive = idx === activeIndex;
              const isPast = activeIndex >= 0 && idx < activeIndex;
              const distance = activeIndex >= 0 ? Math.abs(idx - activeIndex) : 0;
              const rom = romanizations[idx];
              const tr = translations[idx];

              return (
                <button
                  key={`${line.startMs}-${idx}`}
                  ref={(el) => {
                    lineRefs.current[idx] = el;
                  }}
                  className={`lyric-line ${isActive ? "active" : ""} ${isPast ? "past" : ""} ${
                    line.isBackground ? "bg-vocal" : ""
                  } ${distance >= 4 && !userScrolling ? "far" : ""}`}
                  onClick={() => {
                    if (lyrics.syncKind !== "plain") {
                      setUserScrolling(false);
                      onSeek(Math.max(0, line.startMs - settings.lyricsOffsetMs));
                    }
                  }}
                >
                  <span className="lyric-text">
                    {line.words.length > 0 && isActive
                      ? line.words.map((w, wi) => {
                          const dur = Math.max(1, w.endMs - w.startMs);
                          const progress = Math.max(
                            0,
                            Math.min(1, (effectivePosMs - w.startMs) / dur),
                          );
                          const pct = Math.round(progress * 100);
                          return (
                            <span
                              key={`${w.startMs}-${wi}`}
                              className={`lyric-word ${progress > 0 && progress < 1 ? "singing" : ""} ${
                                progress >= 1 ? "sung" : ""
                              }`}
                              style={{
                                ["--word-pct" as string]: `${pct}%`,
                              }}
                            >
                              {w.text}
                            </span>
                          );
                        })
                      : line.text}
                  </span>

                  {rom && <span className="lyric-rom">{rom}</span>}
                  {tr && <span className="lyric-tr">{tr}</span>}
                </button>
              );
            })}
          </div>
        )}
      </div>

      {userScrolling && activeIndex >= 0 && (
        <button
          className="lyrics-resync-pill"
          onClick={() => {
            setUserScrolling(false);
            lineRefs.current[activeIndex]?.scrollIntoView({ behavior: "smooth", block: "center" });
          }}
        >
          Sync to current line
        </button>
      )}
    </div>
  );
}
