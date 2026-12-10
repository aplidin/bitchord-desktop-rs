use std::collections::HashMap;
use std::time::Duration;

use image::GenericImageView;
use parking_lot::Mutex;
use reqwest::Client;
use tracing::debug;

use crate::models::ArtworkPalette;

const MESH_VIBRANCE: f32 = 1.16;
const MESH_FLOOR: f32 = 0.055;

pub struct ArtworkPaletteExtractor {
    http: Client,
    cache: Mutex<HashMap<String, ArtworkPalette>>,
}

impl ArtworkPaletteExtractor {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(8))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .expect("Failed to construct ArtworkPaletteExtractor HTTP client");
        Self {
            http,
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub async fn extract(&self, url: &str) -> ArtworkPalette {
        if let Some(hit) = self.cache.lock().get(url).cloned() {
            return hit;
        }

        let palette = match self.fetch_and_sample(url).await {
            Some(p) => p,
            None => default_palette(),
        };

        let mut cache = self.cache.lock();
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(url.to_string(), palette.clone());
        palette
    }

    async fn fetch_and_sample(&self, url: &str) -> Option<ArtworkPalette> {
        let resp = self.http.get(url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let bytes = resp.bytes().await.ok()?;
        let img = image::load_from_memory(&bytes).ok()?;
        let palette = extract_from_image(&img);
        debug!(url, accent = %palette.accent, "Extracted dynamic artwork mesh palette");
        Some(palette)
    }
}

impl Default for ArtworkPaletteExtractor {
    fn default() -> Self {
        Self::new()
    }
}

/// Samples the artwork into a 3x2 regional grid (mirroring BitChord DesktopArtworkMesh's
/// vertical flip + vibrance lift) and picks the most saturated mid-tone as the accent.
pub fn extract_from_image(img: &image::DynamicImage) -> ArtworkPalette {
    let small = img.thumbnail(64, 64);
    let (w, h) = small.dimensions();
    if w == 0 || h == 0 {
        return default_palette();
    }

    let cols = 3usize;
    let rows = 2usize;
    let mut sum_r = [0u64; 6];
    let mut sum_g = [0u64; 6];
    let mut sum_b = [0u64; 6];
    let mut counts = [0u64; 6];
    let mut total_luma = 0.0f64;
    let mut total_px = 0u64;

    for y in 0..h {
        // Vertical flip matching DesktopArtworkMesh.kt so bottom artwork anchors top mesh
        let flipped_y = h - 1 - y;
        let row = ((flipped_y as usize) * rows / (h as usize)).min(rows - 1);
        for x in 0..w {
            let col = ((x as usize) * cols / (w as usize)).min(cols - 1);
            let idx = row * cols + col;
            let px = small.get_pixel(x, y);
            let r = px[0] as u64;
            let g = px[1] as u64;
            let b = px[2] as u64;
            sum_r[idx] += r;
            sum_g[idx] += g;
            sum_b[idx] += b;
            counts[idx] += 1;
            total_luma += 0.2126 * (r as f64) + 0.7152 * (g as f64) + 0.0722 * (b as f64);
            total_px += 1;
        }
    }

    let mut lifted_rgb = Vec::with_capacity(6);
    for i in 0..6 {
        let n = counts[i].max(1);
        let r = (sum_r[i] / n) as f32 / 255.0;
        let g = (sum_g[i] / n) as f32 / 255.0;
        let b = (sum_b[i] / n) as f32 / 255.0;
        lifted_rgb.push(lift_color(r, g, b));
    }

    // Choose the most vibrant color for accent highlight
    let best_accent = lifted_rgb
        .iter()
        .copied()
        .max_by(|a, b| {
            saturation_score(*a)
                .partial_cmp(&saturation_score(*b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or((250, 88, 106));

    let colors = lifted_rgb
        .into_iter()
        .map(|(r, g, b)| format!("#{r:02X}{g:02X}{b:02X}"))
        .collect();

    let avg_luma = if total_px > 0 {
        total_luma / (total_px as f64)
    } else {
        60.0
    };

    ArtworkPalette {
        colors,
        accent: format!(
            "#{:02X}{:02X}{:02X}",
            best_accent.0, best_accent.1, best_accent.2
        ),
        is_dark_art: avg_luma < 145.0,
    }
}

fn lift_color(r: f32, g: f32, b: f32) -> (u8, u8, u8) {
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let boost = |c: f32| -> u8 {
        let sat = luma + (c - luma) * MESH_VIBRANCE;
        let lifted = (sat * 0.92 + MESH_FLOOR).clamp(0.04, 0.88);
        (lifted * 255.0).round() as u8
    };
    (boost(r), boost(g), boost(b))
}

fn saturation_score((r, g, b): (u8, u8, u8)) -> f32 {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max_c = rf.max(gf).max(bf);
    let min_c = rf.min(gf).min(bf);
    let chroma = max_c - min_c;
    // Prefer colors with strong chroma and pleasant readability
    chroma * (0.5 + max_c * 0.5)
}

pub fn default_palette() -> ArtworkPalette {
    ArtworkPalette {
        colors: vec![
            "#2B1925".into(),
            "#5B2435".into(),
            "#1B253A".into(),
            "#3C1E2E".into(),
            "#1E1B2E".into(),
            "#4C2232".into(),
        ],
        accent: "#FA586A".into(),
        is_dark_art: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgb, RgbImage};

    #[test]
    fn extracts_six_mesh_colors_from_image() {
        let mut img = RgbImage::new(16, 16);
        for y in 0..16 {
            for x in 0..16 {
                img.put_pixel(x, y, Rgb([210, 60, 90]));
            }
        }
        let palette = extract_from_image(&DynamicImage::ImageRgb8(img));
        assert_eq!(palette.colors.len(), 6);
        assert!(palette.accent.starts_with('#'));
        assert_eq!(palette.accent.len(), 7);
    }
}
