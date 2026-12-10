import { useEffect, useState } from "react";
import {
  Activity,
  Code2,
  Copy,
  Disc3,
  Play,
  Plus,
  Radio,
  RotateCcw,
  SlidersHorizontal,
  Smartphone,
  Sparkles,
  Trash2,
  Users,
  Wifi,
  WifiOff,
} from "lucide-react";
import { api, formatTimeMs } from "../api/tauri";
import type {
  AppSettings,
  AutoMixSettings,
  AutoMixStatus,
  CrossControlStatus,
  EqualizerPreset,
  EqualizerSettings,
  JsModuleInfo,
  JsModuleRunResult,
  ListenTogetherStatus,
  PlaybackSnapshot,
} from "../api/types";

interface StudioPageProps {
  settings: AppSettings;
  playback: PlaybackSnapshot;
  onUpdateSettings: (next: AppSettings) => void;
  onToast: (msg: string) => void;
}

type StudioTab = "automix" | "equalizer" | "modules" | "connect";

const EQ_LABELS = ["31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K"];

export function StudioPage({
  settings,
  playback,
  onUpdateSettings,
  onToast,
}: StudioPageProps) {
  const [tab, setTab] = useState<StudioTab>("automix");

  // AutoMix AI state
  const [automixStatus, setAutomixStatus] = useState<AutoMixStatus | null>(null);

  // Equalizer state
  const [eqPresets, setEqPresets] = useState<EqualizerPreset[]>([]);

  // JS Modules (rquickjs) state
  const [modules, setModules] = useState<JsModuleInfo[]>([]);
  const [selectedModId, setSelectedModId] = useState<string | null>(null);
  const [editCode, setEditCode] = useState("");
  const [editName, setEditName] = useState("");
  const [editDesc, setEditDesc] = useState("");
  const [testInput, setTestInput] = useState(
    '{\n  "title": "Blinding Lights (Official Music Video) [4K]",\n  "artist": "The Weeknd - Topic",\n  "bpm": 171,\n  "camelot": "4A"\n}',
  );
  const [runResult, setRunResult] = useState<JsModuleRunResult | null>(null);
  const [runningMod, setRunningMod] = useState(false);

  // Cross Control & Listen Together state
  const [crossStatus, setCrossStatus] = useState<CrossControlStatus | null>(null);
  const [crossPort, setCrossPort] = useState(String(settings.crossControlPort || 47321));
  const [roomStatus, setRoomStatus] = useState<ListenTogetherStatus | null>(null);
  const [displayName, setDisplayName] = useState("BitChord User");
  const [joinUrl, setJoinUrl] = useState("ws://192.168.1.42:47322");
  const [joinCode, setJoinCode] = useState("");

  useEffect(() => {
    api.getAutoMixStatus().then(setAutomixStatus).catch(() => {});
    api.getEqPresets().then(setEqPresets).catch(() => {});
    api
      .listJsModules()
      .then((list) => {
        setModules(list);
        if (list.length > 0 && !selectedModId) {
          setSelectedModId(list[0].id);
          setEditName(list[0].name);
          setEditDesc(list[0].description);
          setEditCode(list[0].code);
        }
      })
      .catch(() => {});
    api.getCrossControlStatus().then(setCrossStatus).catch(() => {});
    api.getListenTogetherStatus().then(setRoomStatus).catch(() => {});
  }, [playback.currentSong?.videoId]);

  const eq = settings.equalizer;
  const am = settings.automix;

  const patchEq = (partial: Partial<EqualizerSettings>) => {
    const nextEq: EqualizerSettings = { ...eq, ...partial };
    onUpdateSettings({ ...settings, equalizer: nextEq });
    api.updateEqualizer(nextEq).catch(() => {});
  };

  const applyPreset = (preset: EqualizerPreset) => {
    patchEq({
      enabled: true,
      preset: preset.name,
      bands: [...preset.bands],
      preampDb: preset.preampDb,
      bassBoostDb: preset.bassBoostDb,
    });
    onToast(`Equalizer preset: ${preset.name}`);
  };

  const patchAutoMix = async (partial: Partial<AutoMixSettings>) => {
    const nextAm: AutoMixSettings = { ...am, ...partial };
    onUpdateSettings({ ...settings, automix: nextAm });
    try {
      const st = await api.updateAutoMix(nextAm);
      setAutomixStatus(st);
    } catch {
      // ignore
    }
  };

  const selectModule = (mod: JsModuleInfo) => {
    setSelectedModId(mod.id);
    setEditName(mod.name);
    setEditDesc(mod.description);
    setEditCode(mod.code);
    setRunResult(null);
  };

  const handleCreateCustomModule = async () => {
    const id = `custom.mod_${Date.now()}`;
    const created: JsModuleInfo = {
      id,
      name: "Custom Hook Module",
      version: "1.0.0",
      author: "You",
      description: "Runs inside BitChord's sandboxed QuickJS (rquickjs) runtime.",
      enabled: true,
      hooks: ["onTrackChange"],
      builtin: false,
      code: `BitChord.log("Running custom module on " + (input.title || "track"));\nreturn { ok: true, engine: BitChord.version, title: input.title || null };`,
    };
    try {
      const saved = await api.saveJsModule(created);
      const list = await api.listJsModules();
      setModules(list);
      selectModule(saved);
      onToast("Created custom QuickJS module");
    } catch (err) {
      onToast(`Module creation failed: ${err}`);
    }
  };

  const handleSaveSelectedModule = async () => {
    const cur = modules.find((m) => m.id === selectedModId);
    if (!cur) return;
    try {
      const saved = await api.saveJsModule({
        ...cur,
        name: editName.trim() || cur.name,
        description: editDesc.trim(),
        code: editCode,
      });
      setModules((prev) => prev.map((m) => (m.id === saved.id ? saved : m)));
      onToast(`Saved "${saved.name}" (syntax verified)`);
    } catch (err) {
      onToast(`Save failed: ${err}`);
    }
  };

  const handleRunSelectedModule = async () => {
    if (!selectedModId) return;
    setRunningMod(true);
    try {
      const res = await api.runJsModule(selectedModId, testInput);
      setRunResult(res);
    } catch (err) {
      onToast(`Execution failed: ${err}`);
    } finally {
      setRunningMod(false);
    }
  };

  const handleToggleModule = async (mod: JsModuleInfo) => {
    try {
      const updated = await api.toggleJsModule(mod.id, !mod.enabled);
      setModules((prev) => prev.map((m) => (m.id === updated.id ? updated : m)));
    } catch (err) {
      onToast(`Toggle failed: ${err}`);
    }
  };

  const handleDeleteModule = async (mod: JsModuleInfo) => {
    if (mod.builtin) return;
    await api.deleteJsModule(mod.id).catch(() => {});
    const list = await api.listJsModules();
    setModules(list);
    if (list.length > 0) selectModule(list[0]);
    onToast(`Removed "${mod.name}"`);
  };

  const handleStartCrossControl = async () => {
    const p = Number(crossPort) || 47321;
    try {
      const st = await api.startCrossControl(p);
      setCrossStatus(st);
      onToast(`Cross Control listening on port ${st.port}`);
    } catch (err) {
      onToast(`Cross Control failed: ${err}`);
    }
  };

  const handleStopCrossControl = async () => {
    const st = await api.stopCrossControl();
    setCrossStatus(st);
    onToast("Cross Control server stopped");
  };

  const handleHostRoom = async () => {
    try {
      const st = await api.hostListenTogether(displayName, 47322);
      setRoomStatus(st);
      onToast(`Hosting room ${st.roomCode}`);
    } catch (err) {
      onToast(`Host room failed: ${err}`);
    }
  };

  const handleJoinRoom = async () => {
    if (!joinUrl.trim() || !joinCode.trim()) {
      onToast("Enter both WebSocket URL and Room Code");
      return;
    }
    try {
      const st = await api.joinListenTogether(joinUrl.trim(), joinCode.trim(), displayName);
      setRoomStatus(st);
      onToast(`Joined room ${st.roomCode}`);
    } catch (err) {
      onToast(`Join failed: ${err}`);
    }
  };

  const handleLeaveRoom = async () => {
    const st = await api.leaveListenTogether();
    setRoomStatus(st);
    onToast("Left Listen Together room");
  };

  const selectedMod = modules.find((m) => m.id === selectedModId) ?? null;

  return (
    <div className="studio-frame">
      <div className="page-header">
        <div>
          <h1 className="page-title">Studio &amp; Mix</h1>
          <p className="page-subtitle">
            AutoMix AI harmonic transitions, 10-band RBJ Equalizer, QuickJS modules, Cross Control &amp; Listen Together
          </p>
        </div>

        <div className="segmented-control" role="tablist" aria-label="Studio tools">
          <button
            className={`segmented-option ${tab === "automix" ? "active" : ""}`}
            onClick={() => setTab("automix")}
          >
            AutoMix AI
          </button>
          <button
            className={`segmented-option ${tab === "equalizer" ? "active" : ""}`}
            onClick={() => setTab("equalizer")}
          >
            Equalizer
          </button>
          <button
            className={`segmented-option ${tab === "modules" ? "active" : ""}`}
            onClick={() => setTab("modules")}
          >
            JS Modules
          </button>
          <button
            className={`segmented-option ${tab === "connect" ? "active" : ""}`}
            onClick={() => setTab("connect")}
          >
            Connect &amp; Rooms
          </button>
        </div>
      </div>

      {/* TAB 1: AutoMix AI */}
      {tab === "automix" && (
        <div className="studio-section-stack">
          <div className="settings-card">
            <div className="settings-row">
              <div>
                <div className="settings-row-label" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <Sparkles size={16} color="var(--nav-accent)" />
                  <span>AutoMix AI Dual-Deck Engine</span>
                </div>
                <div className="settings-row-desc">
                  Beat-synced transitions with Camelot harmonic key detection, tempo matching, and DJ bass-swap biquads
                </div>
              </div>
              <button
                className={`toggle-switch ${am.enabled ? "on" : ""}`}
                onClick={() => patchAutoMix({ enabled: !am.enabled })}
                role="switch"
                aria-checked={am.enabled}
              >
                <span className="toggle-knob" />
              </button>
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-row-label">Transition Window</div>
                <div className="settings-row-desc">
                  Overlap duration between outgoing outro and incoming intro ({am.transitionSecs.toFixed(1)}s)
                </div>
              </div>
              <div style={{ width: 170, display: "flex", alignItems: "center", gap: 8 }}>
                <input
                  type="range"
                  className="thin-slider"
                  min={3}
                  max={12}
                  step={0.5}
                  value={am.transitionSecs}
                  onChange={(e) => patchAutoMix({ transitionSecs: Number(e.target.value) })}
                />
              </div>
            </div>

            <div className="settings-row">
              <div>
                <div className="settings-row-label">Beatmatch &amp; Bass-Swap Filters</div>
                <div className="settings-row-desc">
                  Applies RBJ low-shelf bass-swap and high-pass sweep during dual-deck transitions
                </div>
              </div>
              <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
                <button
                  className={`filter-chip ${am.beatmatchEnabled ? "active" : ""}`}
                  onClick={() => patchAutoMix({ beatmatchEnabled: !am.beatmatchEnabled })}
                >
                  Beatmatch
                </button>
                <button
                  className={`filter-chip ${am.bassSwapEnabled ? "active" : ""}`}
                  onClick={() => patchAutoMix({ bassSwapEnabled: !am.bassSwapEnabled })}
                >
                  Bass-Swap
                </button>
                <button
                  className={`filter-chip ${am.harmonicPriority ? "active" : ""}`}
                  onClick={() => patchAutoMix({ harmonicPriority: !am.harmonicPriority })}
                >
                  Harmonic Priority
                </button>
              </div>
            </div>
          </div>

          {/* Live Dual-Deck Harmonic Telemetry */}
          <div className="automix-deck-grid">
            <div className="automix-deck-card">
              <div className="automix-deck-head">
                <span className="status-pill">DECK A · PLAYING</span>
                {automixStatus?.currentAnalysis && (
                  <span className="camelot-pill">{automixStatus.currentAnalysis.camelot}</span>
                )}
              </div>
              <div className="automix-track-title">
                {playback.currentSong?.title ?? "No active track"}
              </div>
              <div className="automix-track-sub">
                {playback.currentSong?.artistText ?? "Start playback to analyze BPM & key"}
              </div>
              {automixStatus?.currentAnalysis && (
                <div className="automix-metrics">
                  <div>
                    <span>BPM</span>
                    <strong>{automixStatus.currentAnalysis.bpm.toFixed(1)}</strong>
                  </div>
                  <div>
                    <span>Key</span>
                    <strong>{automixStatus.currentAnalysis.keyName}</strong>
                  </div>
                  <div>
                    <span>Energy</span>
                    <strong>{Math.round(automixStatus.currentAnalysis.energy * 100)}%</strong>
                  </div>
                  <div>
                    <span>Outro Cue</span>
                    <strong>{formatTimeMs(automixStatus.currentAnalysis.outroCueMs)}</strong>
                  </div>
                </div>
              )}
            </div>

            <div className="automix-bridge-card">
              <Disc3 size={24} color="var(--nav-accent)" className={am.enabled ? "spin" : ""} />
              <div className="automix-score">
                {automixStatus?.plannedTransition
                  ? `${automixStatus.plannedTransition.harmonicScore}%`
                  : "—"}
              </div>
              <div className="automix-style-label">
                {automixStatus?.plannedTransition?.style ?? "Waiting for Up Next"}
              </div>
              <div className="automix-bridge-sub">
                {automixStatus?.plannedTransition
                  ? `${automixStatus.plannedTransition.durationSecs.toFixed(1)}s overlap · Δ${automixStatus.plannedTransition.bpmDelta > 0 ? "+" : ""}${automixStatus.plannedTransition.bpmDelta} BPM`
                  : "Queue 2+ songs to plan transition"}
              </div>
            </div>

            <div className="automix-deck-card">
              <div className="automix-deck-head">
                <span className="status-pill">DECK B · UP NEXT</span>
                {automixStatus?.nextAnalysis && (
                  <span className="camelot-pill">{automixStatus.nextAnalysis.camelot}</span>
                )}
              </div>
              <div className="automix-track-title">
                {playback.queue.currentIndex !== null
                  ? playback.queue.entries[playback.queue.currentIndex + 1]?.song.title ?? "Queue end"
                  : "No upcoming track"}
              </div>
              <div className="automix-track-sub">
                {playback.queue.currentIndex !== null
                  ? playback.queue.entries[playback.queue.currentIndex + 1]?.song.artistText ?? "Add songs to Up Next"
                  : "Prefetched automatically"}
              </div>
              {automixStatus?.nextAnalysis && (
                <div className="automix-metrics">
                  <div>
                    <span>BPM</span>
                    <strong>{automixStatus.nextAnalysis.bpm.toFixed(1)}</strong>
                  </div>
                  <div>
                    <span>Key</span>
                    <strong>{automixStatus.nextAnalysis.keyName}</strong>
                  </div>
                  <div>
                    <span>Energy</span>
                    <strong>{Math.round(automixStatus.nextAnalysis.energy * 100)}%</strong>
                  </div>
                  <div>
                    <span>Intro Cue</span>
                    <strong>{formatTimeMs(automixStatus.nextAnalysis.introCueMs)}</strong>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: 10-Band RBJ Equalizer */}
      {tab === "equalizer" && (
        <div className="studio-section-stack">
          <div className="settings-card">
            <div className="settings-row">
              <div>
                <div className="settings-row-label" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <SlidersHorizontal size={16} color="var(--nav-accent)" />
                  <span>10-Band Real-Time Equalizer (Rust WASAPI DSP)</span>
                </div>
                <div className="settings-row-desc">
                  Zero-latency RBJ biquad filters with soft-clip protection running directly in the audio thread
                </div>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                <button
                  className="icon-action-btn"
                  onClick={() =>
                    patchEq({
                      preset: "Flat",
                      bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                      preampDb: 0,
                      bassBoostDb: 0,
                      stereoWidth: 1.0,
                    })
                  }
                >
                  <RotateCcw size={13} />
                  <span>Reset Flat</span>
                </button>
                <button
                  className={`toggle-switch ${eq.enabled ? "on" : ""}`}
                  onClick={() => patchEq({ enabled: !eq.enabled })}
                  role="switch"
                  aria-checked={eq.enabled}
                >
                  <span className="toggle-knob" />
                </button>
              </div>
            </div>
          </div>

          <div className="filter-chips" style={{ marginBottom: 4 }}>
            {eqPresets.map((p) => (
              <button
                key={p.name}
                className={`filter-chip ${eq.preset === p.name ? "active" : ""}`}
                onClick={() => applyPreset(p)}
              >
                {p.name}
              </button>
            ))}
          </div>

          <div className={`eq-console-card ${eq.enabled ? "" : "disabled"}`}>
            <div className="eq-bands-grid">
              {EQ_LABELS.map((label, idx) => {
                const val = eq.bands[idx] ?? 0;
                return (
                  <div key={label} className="eq-band-col">
                    <span className="eq-db-readout">
                      {val > 0 ? `+${val.toFixed(1)}` : val.toFixed(1)}
                    </span>
                    <div className="eq-slider-slot">
                      <input
                        type="range"
                        className="eq-vertical-slider"
                        min={-12}
                        max={12}
                        step={0.5}
                        value={val}
                        aria-label={`${label} Hz gain`}
                        onChange={(e) => {
                          const nextBands = [...eq.bands];
                          nextBands[idx] = Number(e.target.value);
                          patchEq({ enabled: true, preset: "Custom", bands: nextBands });
                        }}
                      />
                    </div>
                    <span className="eq-freq-label">{label} Hz</span>
                  </div>
                );
              })}
            </div>

            <div className="eq-macro-grid">
              <div className="eq-macro-item">
                <div className="eq-macro-head">
                  <span>Preamp</span>
                  <strong>
                    {eq.preampDb > 0 ? `+${eq.preampDb.toFixed(1)}` : eq.preampDb.toFixed(1)} dB
                  </strong>
                </div>
                <input
                  type="range"
                  className="thin-slider"
                  min={-12}
                  max={12}
                  step={0.5}
                  value={eq.preampDb}
                  onChange={(e) => patchEq({ enabled: true, preampDb: Number(e.target.value) })}
                />
              </div>

              <div className="eq-macro-item">
                <div className="eq-macro-head">
                  <span>Bass Boost (85 Hz Shelf)</span>
                  <strong>+{eq.bassBoostDb.toFixed(1)} dB</strong>
                </div>
                <input
                  type="range"
                  className="thin-slider"
                  min={0}
                  max={10}
                  step={0.5}
                  value={eq.bassBoostDb}
                  onChange={(e) => patchEq({ enabled: true, bassBoostDb: Number(e.target.value) })}
                />
              </div>

              <div className="eq-macro-item">
                <div className="eq-macro-head">
                  <span>Stereo Width (M/S)</span>
                  <strong>{Math.round(eq.stereoWidth * 100)}%</strong>
                </div>
                <input
                  type="range"
                  className="thin-slider"
                  min={0}
                  max={1.6}
                  step={0.05}
                  value={eq.stereoWidth}
                  onChange={(e) => patchEq({ enabled: true, stereoWidth: Number(e.target.value) })}
                />
              </div>
            </div>
          </div>
        </div>
      )}

      {/* TAB 3: Sandboxed JS Modules (rquickjs) */}
      {tab === "modules" && (
        <div className="js-modules-grid">
          <div className="settings-card" style={{ padding: 12 }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 10 }}>
              <div className="settings-group-title" style={{ margin: 0 }}>
                QuickJS Modules ({modules.length})
              </div>
              <button className="icon-action-btn" onClick={handleCreateCustomModule}>
                <Plus size={13} />
                <span>New</span>
              </button>
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              {modules.map((mod) => (
                <div
                  key={mod.id}
                  className={`js-module-item ${mod.id === selectedModId ? "active" : ""}`}
                  onClick={() => selectModule(mod)}
                >
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div style={{ fontSize: 13.5, fontWeight: 600 }}>{mod.name}</div>
                    <div style={{ fontSize: 11.5, color: "var(--secondary)" }}>
                      {mod.hooks.join(" · ")}
                    </div>
                  </div>
                  <button
                    className={`toggle-switch ${mod.enabled ? "on" : ""}`}
                    style={{ transform: "scale(0.84)" }}
                    onClick={(e) => {
                      e.stopPropagation();
                      handleToggleModule(mod);
                    }}
                    aria-label={`Toggle ${mod.name}`}
                  >
                    <span className="toggle-knob" />
                  </button>
                </div>
              ))}
            </div>
          </div>

          <div className="settings-card" style={{ padding: 16 }}>
            {selectedMod ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <Code2 size={17} color="var(--nav-accent)" />
                    <input
                      className="inline-text-input"
                      style={{ fontWeight: 600, maxWidth: 260 }}
                      value={editName}
                      onChange={(e) => setEditName(e.target.value)}
                    />
                  </div>
                  <div style={{ display: "flex", gap: 8 }}>
                    <button className="icon-action-btn" onClick={handleSaveSelectedModule}>
                      <span>Save</span>
                    </button>
                    <button
                      className="primary-pill-btn"
                      style={{ height: 32, padding: "0 14px", fontSize: 12.5 }}
                      onClick={handleRunSelectedModule}
                      disabled={runningMod}
                    >
                      <Play size={13} fill="currentColor" />
                      <span>Run in QuickJS</span>
                    </button>
                    {!selectedMod.builtin && (
                      <button
                        className="icon-action-btn"
                        onClick={() => handleDeleteModule(selectedMod)}
                        aria-label="Delete module"
                      >
                        <Trash2 size={13} />
                      </button>
                    )}
                  </div>
                </div>

                <input
                  className="inline-text-input"
                  value={editDesc}
                  onChange={(e) => setEditDesc(e.target.value)}
                  placeholder="Module description"
                />

                <div>
                  <div className="settings-group-title">JavaScript Code (16 MB QuickJS Sandbox)</div>
                  <textarea
                    className="code-editor-box"
                    rows={8}
                    value={editCode}
                    onChange={(e) => setEditCode(e.target.value)}
                    spellCheck={false}
                  />
                </div>

                <div>
                  <div className="settings-group-title">Test Input JSON</div>
                  <textarea
                    className="code-editor-box"
                    rows={4}
                    value={testInput}
                    onChange={(e) => setTestInput(e.target.value)}
                    spellCheck={false}
                  />
                </div>

                {runResult && (
                  <div className={`js-console-output ${runResult.ok ? "ok" : "err"}`}>
                    <div style={{ display: "flex", justifyContent: "space-between", marginBottom: 6 }}>
                      <strong>{runResult.ok ? "Sandbox Result (OK)" : "Execution Error"}</strong>
                      <span>{runResult.elapsedMs} ms</span>
                    </div>
                    {runResult.logs.length > 0 && (
                      <div className="js-console-logs">
                        {runResult.logs.map((line, i) => (
                          <div key={i}>› {line}</div>
                        ))}
                      </div>
                    )}
                    <pre>{runResult.output}</pre>
                  </div>
                )}
              </div>
            ) : (
              <div className="empty-state">Select a QuickJS module to inspect or run.</div>
            )}
          </div>
        </div>
      )}

      {/* TAB 4: Cross Control (LAN) & Listen Together (WebSocket Sync Rooms) */}
      {tab === "connect" && (
        <div className="connect-dual-grid">
          {/* Cross Control */}
          <section className="settings-card" style={{ padding: 18 }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 14 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                <div className="replay-kpi-icon" style={{ marginBottom: 0 }}>
                  <Smartphone size={18} />
                </div>
                <div>
                  <div className="settings-row-label">Cross Control (LAN Remote)</div>
                  <div className="settings-row-desc">
                    Control BitChord from your phone or tablet over local Wi-Fi
                  </div>
                </div>
              </div>
              <span
                className="status-pill"
                style={{
                  color: crossStatus?.running ? "#30D158" : "var(--secondary)",
                  borderColor: crossStatus?.running ? "rgba(48,209,88,0.4)" : "var(--card-edge)",
                }}
              >
                {crossStatus?.running ? "Online" : "Stopped"}
              </span>
            </div>

            <div style={{ display: "flex", gap: 8, marginBottom: 14 }}>
              <input
                className="inline-text-input"
                style={{ maxWidth: 110 }}
                value={crossPort}
                onChange={(e) => setCrossPort(e.target.value)}
                placeholder="47321"
                aria-label="Cross Control port"
              />
              {crossStatus?.running ? (
                <button className="icon-action-btn" onClick={handleStopCrossControl}>
                  <WifiOff size={14} />
                  <span>Stop Server</span>
                </button>
              ) : (
                <button
                  className="primary-pill-btn"
                  style={{ height: 34, padding: "0 16px", fontSize: 13 }}
                  onClick={handleStartCrossControl}
                >
                  <Wifi size={14} />
                  <span>Start Cross Control</span>
                </button>
              )}
            </div>

            <div className="connect-info-box">
              <div>
                <span className="settings-row-desc">Remote Web UI URL</span>
                <div style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 2 }}>
                  <code className="connect-code-line">{crossStatus?.bindUrl ?? "—"}</code>
                  {crossStatus?.running && (
                    <button
                      className="micro-icon-btn"
                      onClick={() => {
                        navigator.clipboard?.writeText(crossStatus.bindUrl).catch(() => {});
                        onToast("Copied Cross Control URL");
                      }}
                      title="Copy URL"
                    >
                      <Copy size={13} />
                    </button>
                  )}
                </div>
              </div>

              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginTop: 12 }}>
                <div>
                  <span className="settings-row-desc">6-Digit Pairing PIN</span>
                  <div className="pairing-pin-display">{crossStatus?.pairingCode ?? "------"}</div>
                </div>
                <div style={{ textAlign: "right" }}>
                  <span className="settings-row-desc">Connected Devices</span>
                  <div style={{ fontSize: 20, fontWeight: 700 }}>{crossStatus?.connectedClients ?? 0}</div>
                </div>
              </div>
            </div>
          </section>

          {/* Listen Together */}
          <section className="settings-card" style={{ padding: 18 }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 14 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                <div className="replay-kpi-icon" style={{ marginBottom: 0 }}>
                  <Users size={18} />
                </div>
                <div>
                  <div className="settings-row-label">Listen Together</div>
                  <div className="settings-row-desc">
                    Synchronized WebSocket listening rooms with live drift correction
                  </div>
                </div>
              </div>
              <span className="status-pill">
                {roomStatus?.role === "host"
                  ? `Host · ${roomStatus.roomCode}`
                  : roomStatus?.role === "guest"
                    ? `Guest · ${roomStatus.roomCode}`
                    : "Not in room"}
              </span>
            </div>

            {roomStatus && roomStatus.role !== "idle" ? (
              <div className="connect-info-box">
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <div>
                    <span className="settings-row-desc">Room Code</span>
                    <div className="pairing-pin-display">{roomStatus.roomCode}</div>
                  </div>
                  <button className="icon-action-btn" onClick={handleLeaveRoom}>
                    <span>Leave Room</span>
                  </button>
                </div>

                {roomStatus.wsUrl && (
                  <div style={{ marginTop: 10 }}>
                    <span className="settings-row-desc">WebSocket Address</span>
                    <div style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 2 }}>
                      <code className="connect-code-line">{roomStatus.wsUrl}</code>
                      <button
                        className="micro-icon-btn"
                        onClick={() => {
                          navigator.clipboard?.writeText(roomStatus.wsUrl!).catch(() => {});
                          onToast("Copied room WebSocket URL");
                        }}
                      >
                        <Copy size={13} />
                      </button>
                    </div>
                  </div>
                )}

                <div style={{ marginTop: 12, display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
                  <Activity size={14} color="#30D158" />
                  <span>
                    Synced: <strong>{roomStatus.syncedTrackTitle ?? "Waiting for track"}</strong> · Drift{" "}
                    {roomStatus.driftMs} ms
                  </span>
                </div>

                <div style={{ marginTop: 10, display: "flex", flexWrap: "wrap", gap: 6 }}>
                  {roomStatus.participants.map((p) => (
                    <span key={p.id} className="status-pill">
                      {p.name} ({p.role})
                    </span>
                  ))}
                </div>
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                <input
                  className="inline-text-input"
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                  placeholder="Your display name"
                />
                <button
                  className="primary-pill-btn"
                  style={{ height: 36, justifyContent: "center" }}
                  onClick={handleHostRoom}
                >
                  <Radio size={15} />
                  <span>Host Listen Together Room</span>
                </button>

                <div className="settings-group-title" style={{ marginTop: 8, marginBottom: 0 }}>
                  Or Join Existing Room
                </div>
                <div style={{ display: "flex", gap: 8 }}>
                  <input
                    className="inline-text-input"
                    value={joinUrl}
                    onChange={(e) => setJoinUrl(e.target.value)}
                    placeholder="ws://192.168.1.x:47322"
                  />
                  <input
                    className="inline-text-input"
                    style={{ maxWidth: 112 }}
                    value={joinCode}
                    onChange={(e) => setJoinCode(e.target.value.toUpperCase())}
                    placeholder="BC-XXXX"
                  />
                  <button className="icon-action-btn" onClick={handleJoinRoom}>
                    <span>Join</span>
                  </button>
                </div>
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
