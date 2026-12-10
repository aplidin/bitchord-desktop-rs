use std::collections::HashMap;
use std::f32::consts::PI;

use parking_lot::RwLock;

use crate::audio::dsp::StereoBiquad;
use crate::models::{AutoMixSettings, AutoMixStatus, TrackAudioAnalysis, TransitionPlan};

/// Krumhansl-Schmuckler major & minor pitch-class templates (C..B).
const MAJOR_PROFILE: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR_PROFILE: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// Camelot wheel number (1..12) for Major (B) and Minor (A) keyed by pitch class 0..11 (C..B).
const CAMELOT_MAJOR: [u8; 12] = [8, 3, 10, 5, 12, 7, 2, 9, 4, 11, 6, 1];
const CAMELOT_MINOR: [u8; 12] = [5, 12, 7, 2, 9, 4, 11, 6, 1, 8, 3, 10];

/// AutoMix AI service: caches track analyses (BPM, Camelot Key, Energy, Cue Points)
/// and produces harmonic/beatmatch transition plans for the dual-deck audio engine.
pub struct AutoMixService {
    cache: RwLock<HashMap<String, TrackAudioAnalysis>>,
    status: RwLock<AutoMixStatus>,
}

impl AutoMixService {
    pub fn new(enabled: bool) -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
            status: RwLock::new(AutoMixStatus {
                enabled,
                ..Default::default()
            }),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.status.write().enabled = enabled;
    }

    pub fn status(&self) -> AutoMixStatus {
        self.status.read().clone()
    }

    pub fn set_active_transition(&self, active: bool) {
        self.status.write().active_transition = active;
    }

    pub fn cached_analysis(&self, video_id: &str) -> Option<TrackAudioAnalysis> {
        self.cache.read().get(video_id).cloned()
    }

    pub fn store_analysis(&self, analysis: TrackAudioAnalysis) {
        self.cache.write().insert(analysis.video_id.clone(), analysis);
    }

    /// Ensures a track analysis exists — using real PCM analysis when available, or deterministic
    /// musical metadata estimation when previewing / before full audio buffer decode completes.
    pub fn analyze_or_estimate(
        &self,
        video_id: &str,
        title: &str,
        duration_ms: u64,
        pcm_mono: Option<(&[f32], u32)>,
    ) -> TrackAudioAnalysis {
        if let Some(existing) = self.cached_analysis(video_id) {
            return existing;
        }
        let analysis = if let Some((samples, sr)) = pcm_mono {
            analyze_pcm_track(video_id, samples, sr, duration_ms)
        } else {
            estimate_track_analysis(video_id, title, duration_ms)
        };
        self.store_analysis(analysis.clone());
        analysis
    }

    pub fn update_deck_plan(
        &self,
        settings: &AutoMixSettings,
        current: Option<TrackAudioAnalysis>,
        next: Option<TrackAudioAnalysis>,
    ) -> AutoMixStatus {
        let plan = match (&current, &next) {
            (Some(a), Some(b)) => Some(plan_transition(a, b, settings)),
            _ => None,
        };
        let mut st = self.status.write();
        st.enabled = settings.enabled;
        st.current_analysis = current;
        st.next_analysis = next;
        st.planned_transition = plan;
        st.clone()
    }
}

/// Real PCM audio analyzer: computes BPM (onset energy flux + autocorrelation),
/// Camelot Key (Goertzel 12-tone chroma vs Krumhansl-Schmuckler templates),
/// integrated RMS energy/LUFS, beat grid, and intro/outro cue points.
pub fn analyze_pcm_track(
    video_id: &str,
    mono_samples: &[f32],
    sample_rate: u32,
    duration_ms: u64,
) -> TrackAudioAnalysis {
    let sr = sample_rate.max(8000) as usize;
    let total_ms = duration_ms.max((mono_samples.len() as u64 * 1000) / sr as u64);

    if mono_samples.len() < sr {
        return estimate_track_analysis(video_id, video_id, total_ms);
    }

    // 1. RMS energy & LUFS approximation
    let mean_sq = mono_samples.iter().map(|&s| s * s).sum::<f32>() / mono_samples.len() as f32;
    let rms = mean_sq.sqrt().max(1e-6);
    let loudness_lufs = (20.0 * rms.log10() - 0.691).clamp(-36.0, -4.0);
    let energy = ((rms * 3.2).clamp(0.08, 0.99) * 100.0).round() / 100.0;

    // 2. Frame-level energy onset envelope (hop = 512 samples)
    let hop = 512usize;
    let frame_rate = sr as f32 / hop as f32;
    let mut energies = Vec::with_capacity(mono_samples.len() / hop);
    for chunk in mono_samples.chunks_exact(hop) {
        let e = chunk.iter().map(|&s| s * s).sum::<f32>() / hop as f32;
        energies.push(e.sqrt());
    }

    let mut flux = vec![0.0_f32; energies.len()];
    for i in 1..energies.len() {
        flux[i] = (energies[i] - energies[i - 1]).max(0.0);
    }

    // 3. Autocorrelation over BPM range [68..178]
    let min_lag = ((frame_rate * 60.0) / 178.0).round().max(1.0) as usize;
    let max_lag = ((frame_rate * 60.0) / 68.0)
        .round()
        .min((flux.len() / 2).max(min_lag + 1) as f32) as usize;

    let mut best_lag = ((frame_rate * 60.0) / 120.0) as usize;
    let mut best_score = -1.0_f32;
    for lag in min_lag..=max_lag {
        let mut sum = 0.0_f32;
        let n = flux.len().saturating_sub(lag);
        if n == 0 {
            continue;
        }
        for i in 0..n {
            sum += flux[i] * flux[i + lag];
        }
        // Mild Gaussian perceptual prior centered at 122 BPM
        let cand_bpm = (frame_rate * 60.0) / lag as f32;
        let prior = (-0.5 * ((cand_bpm - 122.0) / 36.0).powi(2)).exp();
        let score = (sum / n as f32) * (0.75 + 0.25 * prior);
        if score > best_score {
            best_score = score;
            best_lag = lag;
        }
    }
    let bpm = ((frame_rate * 60.0) / best_lag.max(1) as f32).clamp(68.0, 178.0);
    let bpm = (bpm * 10.0).round() / 10.0;

    // 4. 12-tone Chroma vector via Goertzel bank across octaves 3..5
    let chroma = compute_chroma_goertzel(mono_samples, sr as f32);
    let (key_name, camelot) = detect_key_and_camelot(&chroma);

    // 5. Intro & outro cue points from energy thresholds
    let peak_e = energies.iter().copied().fold(0.001_f32, f32::max);
    let intro_frame = energies
        .iter()
        .position(|&e| e >= peak_e * 0.18)
        .unwrap_or(0);
    let outro_frame = energies
        .iter()
        .rposition(|&e| e >= peak_e * 0.22)
        .unwrap_or(energies.len().saturating_sub(1));

    let intro_cue_ms = ((intro_frame as f32 / frame_rate) * 1000.0) as u64;
    let mut outro_cue_ms = ((outro_frame as f32 / frame_rate) * 1000.0) as u64;
    if total_ms > 15_000 {
        outro_cue_ms = outro_cue_ms.clamp(total_ms.saturating_sub(18_000), total_ms.saturating_sub(4_000));
    }

    // 6. Beat grid (first 16 beats for visualization & alignment)
    let beat_ms = (60_000.0 / bpm).round() as u64;
    let beat_grid_ms = (0..16)
        .map(|i| intro_cue_ms + i * beat_ms)
        .filter(|&t| t < total_ms)
        .collect();

    TrackAudioAnalysis {
        video_id: video_id.to_string(),
        bpm,
        key_name,
        camelot,
        energy,
        loudness_lufs: (loudness_lufs * 10.0).round() / 10.0,
        intro_cue_ms,
        outro_cue_ms,
        beat_grid_ms,
    }
}

fn compute_chroma_goertzel(samples: &[f32], sr: f32) -> [f32; 12] {
    // Analyze up to 6 seconds from the middle of the excerpt for harmonic stability
    let max_len = (sr as usize * 6).min(samples.len());
    let start = (samples.len().saturating_sub(max_len)) / 2;
    let slice = &samples[start..start + max_len];
    let step = (slice.len() / 8192).max(1);
    let decimated: Vec<f32> = slice.iter().step_by(step).copied().collect();
    let eff_sr = sr / step as f32;

    let mut chroma = [0.0_f32; 12];
    for pc in 0..12 {
        let mut mag = 0.0_f32;
        for octave in 3..=5 {
            let midi = 12 * (octave + 1) + pc as i32;
            let freq = 440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0);
            if freq >= eff_sr * 0.45 {
                continue;
            }
            mag += goertzel_power(&decimated, eff_sr, freq);
        }
        chroma[pc] = mag.sqrt();
    }
    chroma
}

fn goertzel_power(samples: &[f32], sr: f32, target_freq: f32) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let w = 2.0 * PI * target_freq / sr;
    let coeff = 2.0 * w.cos();
    let mut s1 = 0.0_f32;
    let mut s2 = 0.0_f32;
    for &x in samples {
        let s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0) / (samples.len() as f32)
}

fn detect_key_and_camelot(chroma: &[f32; 12]) -> (String, String) {
    let mut best_corr = f32::NEG_INFINITY;
    let mut best_pc = 0usize;
    let mut best_minor = false;

    for shift in 0..12 {
        let maj = pearson_shifted(chroma, &MAJOR_PROFILE, shift);
        if maj > best_corr {
            best_corr = maj;
            best_pc = shift;
            best_minor = false;
        }
        let min = pearson_shifted(chroma, &MINOR_PROFILE, shift);
        if min > best_corr {
            best_corr = min;
            best_pc = shift;
            best_minor = true;
        }
    }

    let key_name = if best_minor {
        format!("{} minor", NOTE_NAMES[best_pc])
    } else {
        format!("{} major", NOTE_NAMES[best_pc])
    };
    let camelot = if best_minor {
        format!("{}A", CAMELOT_MINOR[best_pc])
    } else {
        format!("{}B", CAMELOT_MAJOR[best_pc])
    };
    (key_name, camelot)
}

fn pearson_shifted(chroma: &[f32; 12], profile: &[f32; 12], shift: usize) -> f32 {
    let mean_c = chroma.iter().sum::<f32>() / 12.0;
    let mean_p = profile.iter().sum::<f32>() / 12.0;
    let mut num = 0.0_f32;
    let mut den_c = 0.0_f32;
    let mut den_p = 0.0_f32;
    for i in 0..12 {
        let c = chroma[(i + shift) % 12] - mean_c;
        let p = profile[i] - mean_p;
        num += c * p;
        den_c += c * c;
        den_p += p * p;
    }
    let den = (den_c * den_p).sqrt();
    if den < 1e-6 {
        0.0
    } else {
        num / den
    }
}

/// Deterministic fallback analysis before full PCM decode finishes.
pub fn estimate_track_analysis(video_id: &str, title: &str, duration_ms: u64) -> TrackAudioAnalysis {
    let mut h: u64 = 14695981039346656037;
    for b in video_id.bytes().chain(title.bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    let bpm = 92.0 + ((h % 56) as f32);
    let pc = ((h >> 8) % 12) as usize;
    let is_minor = ((h >> 16) & 1) == 1;
    let key_name = if is_minor {
        format!("{} minor", NOTE_NAMES[pc])
    } else {
        format!("{} major", NOTE_NAMES[pc])
    };
    let camelot = if is_minor {
        format!("{}A", CAMELOT_MINOR[pc])
    } else {
        format!("{}B", CAMELOT_MAJOR[pc])
    };
    let energy = 0.45 + (((h >> 20) % 48) as f32 / 100.0);
    let total_ms = duration_ms.max(180_000);
    let beat_ms = (60_000.0 / bpm).round() as u64;

    TrackAudioAnalysis {
        video_id: video_id.to_string(),
        bpm,
        key_name,
        camelot,
        energy: (energy * 100.0).round() / 100.0,
        loudness_lufs: -11.4,
        intro_cue_ms: (beat_ms * 4).min(total_ms / 8),
        outro_cue_ms: total_ms.saturating_sub(beat_ms * 16),
        beat_grid_ms: (0..16).map(|i| i * beat_ms).collect(),
    }
}

/// Computes Camelot wheel compatibility (0..100) between two keys (e.g., "8A" and "9A").
pub fn camelot_compatibility(a: &str, b: &str) -> u8 {
    let parse = |s: &str| -> Option<(i32, char)> {
        let mode = s.chars().last()?;
        let num: i32 = s[..s.len() - 1].parse().ok()?;
        Some((num, mode))
    };
    let (Some((na, ma)), Some((nb, mb))) = (parse(a), parse(b)) else {
        return 60;
    };
    let diff = (na - nb).abs();
    let wheel_dist = diff.min(12 - diff);

    match (wheel_dist, ma == mb) {
        (0, true) => 100, // Exact key match
        (0, false) => 94, // Relative major/minor (8A <-> 8B)
        (1, true) => 92,  // Adjacent Camelot energy step (8A <-> 9A / 7A)
        (1, false) => 78, // Diagonal step
        (2, true) => 72,  // Energy boost (+2 semitones)
        (7, true) => 74,  // Dominant shift
        _ => (58 - (wheel_dist * 5)).clamp(35, 65) as u8,
    }
}

/// Plans a DJ-grade AutoMix transition between outgoing track `from` and incoming track `to`.
pub fn plan_transition(
    from: &TrackAudioAnalysis,
    to: &TrackAudioAnalysis,
    settings: &AutoMixSettings,
) -> TransitionPlan {
    let harmonic_score = camelot_compatibility(&from.camelot, &to.camelot);

    // Handle half/double-time BPM matching
    let mut target_bpm = to.bpm;
    if (to.bpm * 2.0 - from.bpm).abs() < (to.bpm - from.bpm).abs() {
        target_bpm = to.bpm * 2.0;
    } else if (to.bpm * 0.5 - from.bpm).abs() < (to.bpm - from.bpm).abs() {
        target_bpm = to.bpm * 0.5;
    }

    let bpm_delta = ((target_bpm - from.bpm) * 10.0).round() / 10.0;
    let bpm_ratio = if from.bpm > 1.0 {
        (target_bpm / from.bpm).clamp(0.88, 1.12)
    } else {
        1.0
    };

    let duration_secs = settings.transition_secs.clamp(3.0, 12.0);
    let style = if settings.beatmatch_enabled
        && settings.bass_swap_enabled
        && bpm_delta.abs() <= 10.0
        && harmonic_score >= 78
    {
        "Beatmatch Bass-Swap"
    } else if settings.harmonic_priority && harmonic_score >= 70 {
        "Harmonic Filter Sweep"
    } else {
        "Smooth Crossfade"
    };

    TransitionPlan {
        from_video_id: from.video_id.clone(),
        to_video_id: to.video_id.clone(),
        style: style.to_string(),
        harmonic_score,
        bpm_delta,
        duration_secs,
        outro_start_ms: from.outro_cue_ms,
        intro_start_ms: to.intro_cue_ms,
        tempo_ratio: (bpm_ratio * 1000.0).round() / 1000.0,
    }
}

/// Real-time dual-deck transition mixer with equal-power crossfade and DJ Bass-Swap RBJ biquads.
pub struct TransitionMixer {
    total_frames: usize,
    rendered_frames: usize,
    sample_rate: f32,
    bass_swap: bool,
    out_low_shelf: StereoBiquad,
    in_low_shelf: StereoBiquad,
    out_high_pass: StereoBiquad,
}

impl TransitionMixer {
    pub fn new(sample_rate: u32, duration_secs: f32, bass_swap: bool) -> Self {
        let sr = sample_rate.max(8000) as f32;
        Self {
            total_frames: (sr * duration_secs.clamp(1.0, 14.0)) as usize,
            rendered_frames: 0,
            sample_rate: sr,
            bass_swap,
            out_low_shelf: StereoBiquad::bypass(),
            in_low_shelf: StereoBiquad::bypass(),
            out_high_pass: StereoBiquad::bypass(),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.rendered_frames >= self.total_frames
    }

    /// Blends outgoing and incoming interleaved stereo slices of equal length into `out_mix`.
    pub fn mix_block(&mut self, outgoing: &[f32], incoming: &[f32], out_mix: &mut Vec<f32>) {
        let frames = (outgoing.len().min(incoming.len())) / 2;
        out_mix.clear();
        out_mix.reserve(frames * 2);

        let progress = (self.rendered_frames as f32 / self.total_frames.max(1) as f32).clamp(0.0, 1.0);
        if self.bass_swap {
            // Classic DJ bass-swap at 50% progress: incoming bass starts cut (-14 dB) and swaps cleanly
            let out_bass_db = if progress < 0.45 {
                0.0
            } else {
                -((progress - 0.45) / 0.55) * 14.0
            };
            let in_bass_db = if progress < 0.45 {
                -14.0
            } else {
                -14.0 * (1.0 - (progress - 0.45) / 0.55)
            };
            let hp_freq = if progress > 0.65 {
                25.0 + ((progress - 0.65) / 0.35) * 260.0
            } else {
                0.0
            };
            self.out_low_shelf.set_low_shelf(self.sample_rate, 160.0, out_bass_db);
            self.in_low_shelf.set_low_shelf(self.sample_rate, 160.0, in_bass_db);
            self.out_high_pass.set_high_pass(self.sample_rate, hp_freq, 0.707);
        }

        for f in 0..frames {
            let t = ((self.rendered_frames + f) as f32 / self.total_frames.max(1) as f32)
                .clamp(0.0, 1.0);
            // Equal-power cosine/sine curve
            let g_out = (t * PI * 0.5).cos();
            let g_in = (t * PI * 0.5).sin();

            let mut ol = outgoing[f * 2];
            let mut or = outgoing[f * 2 + 1];
            let mut il = incoming[f * 2];
            let mut ir = incoming[f * 2 + 1];

            if self.bass_swap {
                ol = self.out_high_pass.process_sample(0, self.out_low_shelf.process_sample(0, ol));
                or = self.out_high_pass.process_sample(1, self.out_low_shelf.process_sample(1, or));
                il = self.in_low_shelf.process_sample(0, il);
                ir = self.in_low_shelf.process_sample(1, ir);
            }

            out_mix.push((ol * g_out + il * g_in).clamp(-1.0, 1.0));
            out_mix.push((or * g_out + ir * g_in).clamp(-1.0, 1.0));
        }

        self.rendered_frames += frames;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_synthetic_120_bpm_a_minor_signal() {
        let sr = 22_050u32;
        let secs = 6usize;
        let total = sr as usize * secs;
        let mut mono = vec![0.0_f32; total];
        // Pulse every 0.5s (120 BPM) with A minor triad (A4=440, C5=523.25, E5=659.25)
        for i in 0..total {
            let t = i as f32 / sr as f32;
            let beat_phase = (t * 2.0).fract();
            let env = (-beat_phase * 8.0).exp();
            let chord = (2.0 * PI * 440.0 * t).sin() * 0.45
                + (2.0 * PI * 523.25 * t).sin() * 0.3
                + (2.0 * PI * 659.25 * t).sin() * 0.25;
            mono[i] = env * chord;
        }
        let analysis = analyze_pcm_track("test_120", &mono, sr, 6000);
        assert!((analysis.bpm - 120.0).abs() <= 4.0, "got bpm={}", analysis.bpm);
        assert_eq!(analysis.camelot, "8A", "got key={} {}", analysis.key_name, analysis.camelot);
    }

    #[test]
    fn camelot_wheel_and_transition_planner_select_bass_swap() {
        assert_eq!(camelot_compatibility("8A", "8A"), 100);
        assert_eq!(camelot_compatibility("8A", "9A"), 92);
        assert_eq!(camelot_compatibility("12A", "1A"), 92);
        assert_eq!(camelot_compatibility("8A", "8B"), 94);

        let a = TrackAudioAnalysis {
            video_id: "a".into(),
            bpm: 122.0,
            key_name: "A minor".into(),
            camelot: "8A".into(),
            energy: 0.78,
            loudness_lufs: -9.5,
            intro_cue_ms: 4000,
            outro_cue_ms: 195_000,
            beat_grid_ms: vec![],
        };
        let b = TrackAudioAnalysis {
            video_id: "b".into(),
            bpm: 124.0,
            key_name: "E minor".into(),
            camelot: "9A".into(),
            energy: 0.82,
            loudness_lufs: -9.2,
            intro_cue_ms: 3500,
            outro_cue_ms: 205_000,
            beat_grid_ms: vec![],
        };
        let plan = plan_transition(&a, &b, &AutoMixSettings { enabled: true, ..Default::default() });
        assert_eq!(plan.style, "Beatmatch Bass-Swap");
        assert_eq!(plan.harmonic_score, 92);
    }
}
