// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Planar stereo (`Left / Right`) and orthonormal (`1/sqrt(2)`) `Mid / Side` visualization helpers,
//! per-plane spectrogram tile routing, and multi-band Pearson stereo correlation summaries.

use crate::visualization::{
    compute_spectrogram_tile, measure_peaks, Peaks, SpectrogramTile, SpectrogramTileKey,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Exact orthonormal Mid/Side scale factor `1 / sqrt(2)` preserving total stereo energy (`L^2 + R^2 = M^2 + S^2`).
pub const ORTHONORMAL_MS_SCALE: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Selectable planar channel projection encoded inside `SpectrogramTileKey.channel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelPlane {
    #[default]
    MonoOrLeft,
    Right,
    MidOrthonormal,
    SideOrthonormal,
}

impl ChannelPlane {
    pub const fn to_tile_channel(self) -> u16 {
        match self {
            Self::MonoOrLeft => 0,
            Self::Right => 1,
            Self::MidOrthonormal => 2,
            Self::SideOrthonormal => 3,
        }
    }

    pub const fn from_tile_channel(code: u16) -> Self {
        match code {
            1 => Self::Right,
            2 => Self::MidOrthonormal,
            3 => Self::SideOrthonormal,
            _ => Self::MonoOrLeft,
        }
    }

    pub const fn short_badge(self, is_stereo: bool) -> &'static str {
        match (self, is_stereo) {
            (Self::MonoOrLeft, false) => "MONO",
            (Self::MonoOrLeft, true) => "L",
            (Self::Right, _) => "R",
            (Self::MidOrthonormal, _) => "MID",
            (Self::SideOrthonormal, _) => "SIDE",
        }
    }
}

/// Extract a zero-copy slice for `L` / `R` or compute an orthonormal `1/sqrt(2)` `Mid` / `Side` vector.
pub fn extract_plane_samples<'a>(
    left: &'a [f32],
    right: Option<&'a [f32]>,
    plane: ChannelPlane,
) -> Cow<'a, [f32]> {
    let Some(r_slice) = right else {
        return match plane {
            ChannelPlane::SideOrthonormal => Cow::Owned(vec![0.0_f32; left.len()]),
            _ => Cow::Borrowed(left),
        };
    };
    let n = left.len().min(r_slice.len());
    match plane {
        ChannelPlane::MonoOrLeft => Cow::Borrowed(&left[..n]),
        ChannelPlane::Right => Cow::Borrowed(&r_slice[..n]),
        ChannelPlane::MidOrthonormal => {
            let mut mid = Vec::with_capacity(n);
            for i in 0..n {
                let l = sanitize_sample_f64(left[i]);
                let r = sanitize_sample_f64(r_slice[i]);
                mid.push(((l + r) * ORTHONORMAL_MS_SCALE) as f32);
            }
            Cow::Owned(mid)
        }
        ChannelPlane::SideOrthonormal => {
            let mut side = Vec::with_capacity(n);
            for i in 0..n {
                let l = sanitize_sample_f64(left[i]);
                let r = sanitize_sample_f64(r_slice[i]);
                side.push(((l - r) * ORTHONORMAL_MS_SCALE) as f32);
            }
            Cow::Owned(side)
        }
    }
}

/// Inverse orthonormal `Mid / Side -> Left / Right` transform (`L = (M + S)/sqrt(2)`, `R = (M - S)/sqrt(2)`).
pub fn orthonormal_ms_to_lr(mid: &[f32], side: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let n = mid.len().min(side.len());
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let m = sanitize_sample_f64(mid[i]);
        let s = sanitize_sample_f64(side[i]);
        left.push(((m + s) * ORTHONORMAL_MS_SCALE) as f32);
        right.push(((m - s) * ORTHONORMAL_MS_SCALE) as f32);
    }
    (left, right)
}

/// Compute a `SpectrogramTile` for the requested `key.channel` plane (`0=L/Mono, 1=R, 2=Mid, 3=Side`).
pub fn compute_planar_spectrogram_tile(
    left: &[f32],
    right: Option<&[f32]>,
    key: SpectrogramTileKey,
) -> SpectrogramTile {
    let plane = ChannelPlane::from_tile_channel(key.channel);
    let signal = extract_plane_samples(left, right, plane);
    compute_spectrogram_tile(&signal, key)
}

/// Broadband and 3-band (`Low < 250 Hz`, `Mid 250..4000 Hz`, `High > 4000 Hz`) Pearson stereo phase summary.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StereoBandCorrelationSummary {
    pub is_true_stereo: bool,
    pub overall_r: f64,
    pub low_band_r: f64,
    pub mid_band_r: f64,
    pub high_band_r: f64,
    pub left_peak_dbfs: f64,
    pub right_peak_dbfs: f64,
    pub side_to_total_energy_ratio: f64,
}

impl Default for StereoBandCorrelationSummary {
    fn default() -> Self {
        Self {
            is_true_stereo: false,
            overall_r: 1.0,
            low_band_r: 1.0,
            mid_band_r: 1.0,
            high_band_r: 1.0,
            left_peak_dbfs: -140.0,
            right_peak_dbfs: -140.0,
            side_to_total_energy_ratio: 0.0,
        }
    }
}

#[inline]
fn sanitize_sample_f64(x: f32) -> f64 {
    if x.is_finite() && f64::from(x).abs() >= 1.0e-15 {
        f64::from(x).clamp(-8.0, 8.0)
    } else {
        0.0
    }
}

fn linear_to_dbfs(peak: f64) -> f64 {
    if peak > 1.0e-12 {
        (20.0 * peak.log10()).max(-140.0)
    } else {
        -140.0
    }
}

/// Compute broadband and Low/Mid/High Pearson correlation `r` in `[-1.0, 1.0]` plus dual-channel peaks.
pub fn measure_stereo_peaks_and_correlation(
    left: &[f32],
    right: Option<&[f32]>,
    sample_rate: u32,
) -> (Peaks, Option<Peaks>, StereoBandCorrelationSummary) {
    let left_peaks = measure_peaks(left);
    let mut l_pk = 0.0_f64;
    for &s in left {
        l_pk = l_pk.max(sanitize_sample_f64(s).abs());
    }
    let Some(r_slice) = right else {
        let pk_db = linear_to_dbfs(l_pk);
        return (
            left_peaks,
            None,
            StereoBandCorrelationSummary {
                is_true_stereo: false,
                overall_r: 1.0,
                low_band_r: 1.0,
                mid_band_r: 1.0,
                high_band_r: 1.0,
                left_peak_dbfs: pk_db,
                right_peak_dbfs: pk_db,
                side_to_total_energy_ratio: 0.0,
            },
        );
    };

    let right_peaks = measure_peaks(r_slice);
    let n = left.len().min(r_slice.len());
    if n == 0 {
        return (
            left_peaks,
            Some(right_peaks),
            StereoBandCorrelationSummary {
                is_true_stereo: true,
                ..StereoBandCorrelationSummary::default()
            },
        );
    }

    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    let a_low = (-std::f64::consts::TAU * 250.0 / sr).exp();
    let a_high = (-std::f64::consts::TAU * 4_000.0 / sr).exp();

    let mut r_pk = 0.0_f64;
    let (mut ll, mut rr, mut lr) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut low_ll, mut low_rr, mut low_lr) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut mid_ll, mut mid_rr, mut mid_lr) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut hi_ll, mut hi_rr, mut hi_lr) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut mid_e, mut side_e) = (0.0_f64, 0.0_f64);
    let (mut lp250_l, mut lp250_r, mut lp4k_l, mut lp4k_r) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);

    let step = (n / 96_000).max(1);
    let mut idx = 0_usize;
    while idx < n {
        let l = sanitize_sample_f64(left[idx]);
        let r = sanitize_sample_f64(r_slice[idx]);
        r_pk = r_pk.max(r.abs());
        ll += l * l;
        rr += r * r;
        lr += l * r;

        let m = (l + r) * ORTHONORMAL_MS_SCALE;
        let s = (l - r) * ORTHONORMAL_MS_SCALE;
        mid_e += m * m;
        side_e += s * s;

        lp250_l = (1.0 - a_low) * l + a_low * lp250_l;
        lp250_r = (1.0 - a_low) * r + a_low * lp250_r;
        lp4k_l = (1.0 - a_high) * l + a_high * lp4k_l;
        lp4k_r = (1.0 - a_high) * r + a_high * lp4k_r;

        let band_mid_l = lp4k_l - lp250_l;
        let band_mid_r = lp4k_r - lp250_r;
        let band_hi_l = l - lp4k_l;
        let band_hi_r = r - lp4k_r;

        low_ll += lp250_l * lp250_l;
        low_rr += lp250_r * lp250_r;
        low_lr += lp250_l * lp250_r;
        mid_ll += band_mid_l * band_mid_l;
        mid_rr += band_mid_r * band_mid_r;
        mid_lr += band_mid_l * band_mid_r;
        hi_ll += band_hi_l * band_hi_l;
        hi_rr += band_hi_r * band_hi_r;
        hi_lr += band_hi_l * band_hi_r;
        idx += step;
    }

    let safe_corr = |ab: f64, aa: f64, bb: f64| -> f64 {
        let denom = (aa * bb).sqrt();
        if denom > 1.0e-18 {
            (ab / denom).clamp(-1.0, 1.0)
        } else {
            1.0
        }
    };
    let tot_e = mid_e + side_e;
    let side_ratio = if tot_e > 1.0e-18 {
        (side_e / tot_e).clamp(0.0, 1.0)
    } else {
        0.0
    };

    (
        left_peaks,
        Some(right_peaks),
        StereoBandCorrelationSummary {
            is_true_stereo: true,
            overall_r: safe_corr(lr, ll, rr),
            low_band_r: safe_corr(low_lr, low_ll, low_rr),
            mid_band_r: safe_corr(mid_lr, mid_ll, mid_rr),
            high_band_r: safe_corr(hi_lr, hi_ll, hi_rr),
            left_peak_dbfs: linear_to_dbfs(l_pk),
            right_peak_dbfs: linear_to_dbfs(r_pk),
            side_to_total_energy_ratio: side_ratio,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualization::{FrequencyScale, SpectrogramColorMap, SpectrogramResolution};

    #[test]
    fn orthonormal_ms_preserves_parseval_energy_and_roundtrips_within_ulp_floor() {
        let n = 4096_usize;
        let left: Vec<f32> = (0..n)
            .map(|i| 0.65 * (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let right: Vec<f32> = (0..n)
            .map(|i| 0.35 * (std::f32::consts::TAU * 660.0 * i as f32 / 48_000.0).cos())
            .collect();

        let mid = extract_plane_samples(&left, Some(&right), ChannelPlane::MidOrthonormal);
        let side = extract_plane_samples(&left, Some(&right), ChannelPlane::SideOrthonormal);

        let e_lr: f64 = left
            .iter()
            .zip(right.iter())
            .map(|(&l, &r)| f64::from(l).powi(2) + f64::from(r).powi(2))
            .sum();
        let e_ms: f64 = mid
            .iter()
            .zip(side.iter())
            .map(|(&m, &s)| f64::from(m).powi(2) + f64::from(s).powi(2))
            .sum();
        assert!((e_lr - e_ms).abs() / e_lr.max(1.0) < 1.0e-6);

        let (rec_l, rec_r) = orthonormal_ms_to_lr(&mid, &side);
        let max_err = left
            .iter()
            .zip(rec_l.iter())
            .chain(right.iter().zip(rec_r.iter()))
            .map(|(&a, &b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_err < 1.0e-6);
    }

    #[test]
    fn planar_tile_and_correlation_distinguish_antiphase_stereo_channels() {
        let n = 4800_usize;
        let left: Vec<f32> = (0..n)
            .map(|i| 0.5 * (std::f32::consts::TAU * 1000.0 * i as f32 / 48_000.0).sin())
            .collect();
        let right: Vec<f32> = left.iter().map(|&v| -v).collect();
        let (_, r_peaks, corr) = measure_stereo_peaks_and_correlation(&left, Some(&right), 48_000);
        assert!(r_peaks.is_some());
        assert!(corr.overall_r < -0.99);

        let base_key = SpectrogramTileKey {
            artifact_id: 11,
            sample_rate: 48_000,
            channel: ChannelPlane::MidOrthonormal.to_tile_channel(),
            frame_start: 0,
            frame_end: n,
            fft_size: 1024,
            width: 32,
            height: 32,
            max_hz_milli: 12_000_000,
            floor_db_deci: -900,
            scale: FrequencyScale::Linear,
            color_map: SpectrogramColorMap::SpectraDark,
            resolution: SpectrogramResolution::Balanced,
        };
        let mid_tile = compute_planar_spectrogram_tile(&left, Some(&right), base_key);
        let side_tile = compute_planar_spectrogram_tile(
            &left,
            Some(&right),
            SpectrogramTileKey {
                channel: ChannelPlane::SideOrthonormal.to_tile_channel(),
                ..base_key
            },
        );
        let mid_max = mid_tile
            .dbfs
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        let side_max = side_tile
            .dbfs
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(side_max > mid_max + 40.0);
    }
}
