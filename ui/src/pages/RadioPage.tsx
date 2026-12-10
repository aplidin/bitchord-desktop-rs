import { Play, Radio, Sparkles } from "lucide-react";
import { api } from "../api/tauri";

interface RadioPageProps {
  onToast: (msg: string) => void;
}

const STATIONS = [
  {
    title: "Supermix",
    subtitle: "Endless personalized blend powered by YouTube Music",
    seedVideoId: "fHI8X4OXluQ",
    accent: "#FA586A",
  },
  {
    title: "Late Night Synth & Electronic",
    subtitle: "Atmospheric beats, synthwave, and midnight grooves",
    seedVideoId: "dX3k_QDnzHE",
    accent: "#0A84FF",
  },
  {
    title: "Deep Focus Instrumental",
    subtitle: "Distraction-free electronic & ambient sessions for coding",
    seedVideoId: "5qap5aO4i9A",
    accent: "#30D158",
  },
  {
    title: "Indie & Alternative Mix",
    subtitle: "Modern indie classics and fresh discoveries",
    seedVideoId: "a5uQMwRMHcs",
    accent: "#FF9F0A",
  },
  {
    title: "High Energy Workout",
    subtitle: "Up-tempo rhythms and driving basslines",
    seedVideoId: "34Na4j8AVgA",
    accent: "#FF375F",
  },
  {
    title: "Lo-Fi & Chill Beats",
    subtitle: "Warm dusty loops for relaxed listening",
    seedVideoId: "jfKfPfyJRdk",
    accent: "#64D2FF",
  },
];

export function RadioPage({ onToast }: RadioPageProps) {
  const startStation = async (title: string, seedVideoId: string) => {
    onToast(`Starting ${title}…`);
    try {
      await api.playRadio(null, seedVideoId, title);
    } catch (err) {
      onToast(`Could not start station: ${err}`);
    }
  };

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Radio</h1>
          <p className="page-subtitle">Instant endless stations seeded via YouTube Music RDAMVM mixes</p>
        </div>
      </div>

      <div
        style={{
          display: "grid",
          gridTemplateColumns: "repeat(auto-fill, minmax(270px, 1fr))",
          gap: 16,
        }}
      >
        {STATIONS.map((station) => (
          <div
            key={station.title}
            className="settings-card"
            style={{
              padding: 20,
              cursor: "pointer",
              position: "relative",
              background: `linear-gradient(145deg, ${station.accent}22 0%, var(--card-inset) 65%)`,
            }}
            onClick={() => startStation(station.title, station.seedVideoId)}
          >
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 18 }}>
              <div
                style={{
                  width: 40,
                  height: 40,
                  borderRadius: 11,
                  background: `${station.accent}28`,
                  color: station.accent,
                  display: "grid",
                  placeItems: "center",
                }}
              >
                {station.title === "Supermix" ? <Sparkles size={20} /> : <Radio size={20} />}
              </div>
              <button
                className="card-play-fab"
                style={{ transform: "none", background: station.accent }}
                aria-label={`Play ${station.title}`}
              >
                <Play size={15} fill="currentColor" style={{ marginLeft: 2 }} />
              </button>
            </div>
            <div style={{ fontSize: 16, fontWeight: 700, letterSpacing: "-0.02em" }}>
              {station.title}
            </div>
            <div style={{ fontSize: 12.5, color: "var(--secondary)", marginTop: 4 }}>
              {station.subtitle}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
