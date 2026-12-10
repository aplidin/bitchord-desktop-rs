use std::f32::consts::PI;

use crate::models::{EqualizerPreset, EqualizerSettings};

pub const EQ_FREQUENCIES: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Transposed Direct Form II RBJ biquad filter for stereo streams.
#[derive(Debug, Clone)]
pub struct StereoBiquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: [f32; 2],
    z2: [f32; 2],
}

impl Default for StereoBiquad {
    fn default() -> Self {
        Self::bypass()
    }
}

impl StereoBiquad {
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: [0.0; 2],
            z2: [0.0; 2],
        }
    }

    pub fn reset_state(&mut self) {
        self.z1 = [0.0; 2];
        self.z2 = [0.0; 2];
    }

    pub fn set_peaking(&mut self, sample_rate: f32, freq: f32, q: f32, gain_db: f32) {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            self.set_bypass_coeffs();
            return;
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * (freq / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        self.apply_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_low_shelf(&mut self, sample_rate: f32, freq: f32, gain_db: f32) {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            self.set_bypass_coeffs();
            return;
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * (freq / sample_rate);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let sqrt_a = a.sqrt();
        let alpha = sin_w0 / 2.0 * 2.0_f32.sqrt();

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha;
        self.apply_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_shelf(&mut self, sample_rate: f32, freq: f32, gain_db: f32) {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            self.set_bypass_coeffs();
            return;
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * (freq / sample_rate);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let sqrt_a = a.sqrt();
        let alpha = sin_w0 / 2.0 * 2.0_f32.sqrt();

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha;
        self.apply_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_pass(&mut self, sample_rate: f32, freq: f32, q: f32) {
        if freq <= 22.0 || freq >= sample_rate * 0.45 {
            self.set_bypass_coeffs();
            return;
        }
        let w0 = 2.0 * PI * (freq / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));

        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.apply_normalized(b0, b1, b2, a0, a1, a2);
    }

    fn set_bypass_coeffs(&mut self) {
        self.b0 = 1.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.a1 = 0.0;
        self.a2 = 0.0;
    }

    fn apply_normalized(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        let inv = 1.0 / a0;
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    #[inline]
    pub fn process_sample(&mut self, ch: usize, x: f32) -> f32 {
        let y = self.b0 * x + self.z1[ch];
        self.z1[ch] = self.b1 * x - self.a1 * y + self.z2[ch];
        self.z2[ch] = self.b2 * x - self.a2 * y;
        y
    }
}

/// Real-time 10-band Equalizer + Preamp + Bass Boost + Stereo Width + Soft Limiter.
pub struct EqualizerProcessor {
    settings: EqualizerSettings,
    sample_rate: f32,
    preamp_linear: f32,
    bands: [StereoBiquad; 10],
    bass_shelf: StereoBiquad,
}

impl EqualizerProcessor {
    pub fn new(settings: EqualizerSettings, sample_rate: u32) -> Self {
        let mut proc = Self {
            settings,
            sample_rate: sample_rate.max(8000) as f32,
            preamp_linear: 1.0,
            bands: std::array::from_fn(|_| StereoBiquad::bypass()),
            bass_shelf: StereoBiquad::bypass(),
        };
        proc.recompute_filters();
        proc
    }

    pub fn update(&mut self, settings: EqualizerSettings, sample_rate: u32) {
        let sr_changed = (self.sample_rate - sample_rate as f32).abs() > 1.0;
        self.settings = settings;
        self.sample_rate = sample_rate.max(8000) as f32;
        if sr_changed {
            self.reset_state();
        }
        self.recompute_filters();
    }

    pub fn reset_state(&mut self) {
        for b in &mut self.bands {
            b.reset_state();
        }
        self.bass_shelf.reset_state();
    }

    fn recompute_filters(&mut self) {
        let preamp_db = self.settings.preamp_db.clamp(-12.0, 12.0);
        self.preamp_linear = 10.0_f32.powf(preamp_db / 20.0);

        for (i, &freq) in EQ_FREQUENCIES.iter().enumerate() {
            let gain = self.settings.bands[i].clamp(-12.0, 12.0);
            if i == 0 {
                self.bands[i].set_low_shelf(self.sample_rate, freq, gain);
            } else if i == 9 {
                self.bands[i].set_high_shelf(self.sample_rate, freq, gain);
            } else {
                self.bands[i].set_peaking(self.sample_rate, freq, 1.414, gain);
            }
        }

        let bass_db = self.settings.bass_boost_db.clamp(0.0, 10.0);
        self.bass_shelf.set_low_shelf(self.sample_rate, 85.0, bass_db);
    }

    /// Processes interleaved stereo samples (`[L, R, L, R, ...]`) in place.
    pub fn process_interleaved(&mut self, stereo: &mut [f32]) {
        if !self.settings.enabled {
            return;
        }
        let width = self.settings.stereo_width.clamp(0.0, 1.6);
        let preamp = self.preamp_linear;

        for frame in stereo.chunks_exact_mut(2) {
            let mut l = frame[0] * preamp;
            let mut r = frame[1] * preamp;

            for b in &mut self.bands {
                l = b.process_sample(0, l);
                r = b.process_sample(1, r);
            }
            l = self.bass_shelf.process_sample(0, l);
            r = self.bass_shelf.process_sample(1, r);

            if (width - 1.0).abs() > 0.01 {
                let mid = (l + r) * 0.5;
                let side = (l - r) * 0.5 * width;
                l = mid + side;
                r = mid - side;
            }

            frame[0] = soft_limit(l);
            frame[1] = soft_limit(r);
        }
    }
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    if x.abs() <= 0.94 {
        x
    } else {
        let sign = x.signum();
        let excess = x.abs() - 0.94;
        sign * (0.94 + 0.06 * (excess / 0.06).tanh())
    }
}

pub fn builtin_eq_presets() -> Vec<EqualizerPreset> {
    vec![
        EqualizerPreset {
            name: "Flat".into(),
            bands: [0.0; 10],
            preamp_db: 0.0,
            bass_boost_db: 0.0,
        },
        EqualizerPreset {
            name: "Apple Music Boost".into(),
            bands: [2.5, 2.0, 1.2, 0.4, 0.0, 0.5, 1.4, 2.2, 2.5, 1.8],
            preamp_db: -1.0,
            bass_boost_db: 1.5,
        },
        EqualizerPreset {
            name: "Bass Booster".into(),
            bands: [6.0, 5.2, 3.8, 1.8, 0.0, 0.0, 0.4, 0.8, 1.0, 1.0],
            preamp_db: -2.5,
            bass_boost_db: 4.0,
        },
        EqualizerPreset {
            name: "Vocal Clarity".into(),
            bands: [-1.5, -1.0, -0.5, 0.8, 2.4, 3.6, 3.2, 1.8, 0.6, 0.0],
            preamp_db: -1.0,
            bass_boost_db: 0.0,
        },
        EqualizerPreset {
            name: "Electronic / Club".into(),
            bands: [4.8, 4.0, 2.0, 0.0, -1.2, 0.6, 2.2, 3.4, 4.2, 3.6],
            preamp_db: -2.0,
            bass_boost_db: 3.0,
        },
        EqualizerPreset {
            name: "Rock".into(),
            bands: [3.8, 2.6, 1.2, -0.8, -1.4, 0.4, 2.0, 3.2, 3.6, 2.8],
            preamp_db: -1.5,
            bass_boost_db: 1.0,
        },
        EqualizerPreset {
            name: "Acoustic".into(),
            bands: [1.8, 1.2, 0.8, 0.5, 1.0, 1.4, 2.2, 2.6, 2.0, 1.2],
            preamp_db: -0.8,
            bass_boost_db: 0.5,
        },
        EqualizerPreset {
            name: "Classical".into(),
            bands: [2.0, 1.4, 0.6, 0.0, -0.4, 0.0, 0.8, 1.8, 2.6, 3.0],
            preamp_db: -0.5,
            bass_boost_db: 0.0,
        },
        EqualizerPreset {
            name: "Late Night".into(),
            bands: [2.2, 1.8, 1.0, 0.5, 1.2, 1.8, 1.6, 0.4, -1.2, -2.0],
            preamp_db: -1.0,
            bass_boost_db: 1.0,
        },
        EqualizerPreset {
            name: "Hip-Hop".into(),
            bands: [5.4, 4.5, 2.8, 0.6, -0.6, 0.8, 1.8, 2.4, 2.8, 2.0],
            preamp_db: -2.0,
            bass_boost_db: 3.5,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eq_boosts_low_frequency_and_keeps_samples_bounded() {
        let mut settings = EqualizerSettings::default();
        settings.enabled = true;
        settings.bands[0] = 6.0;
        settings.bass_boost_db = 3.0;

        let mut proc = EqualizerProcessor::new(settings, 48_000);
        // Generate a 60 Hz sine wave (interleaved stereo)
        let mut buf = Vec::with_capacity(4800 * 2);
        for n in 0..4800 {
            let s = 0.25 * (2.0 * PI * 60.0 * n as f32 / 48_000.0).sin();
            buf.push(s);
            buf.push(s);
        }
        let rms_before: f32 =
            (buf.iter().map(|v| v * v).sum::<f32>() / buf.len() as f32).sqrt();
        proc.process_interleaved(&mut buf);
        let rms_after: f32 =
            (buf.iter().map(|v| v * v).sum::<f32>() / buf.len() as f32).sqrt();

        assert!(rms_after > rms_before * 1.25);
        assert!(buf.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
    }

    #[test]
    fn eq_bypass_leaves_signal_untouched() {
        let settings = EqualizerSettings::default();
        let mut proc = EqualizerProcessor::new(settings, 44_100);
        let orig = vec![0.25_f32, -0.5, 0.75, -0.1];
        let mut buf = orig.clone();
        proc.process_interleaved(&mut buf);
        assert_eq!(buf, orig);
    }
}
