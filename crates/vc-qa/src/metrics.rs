// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Frozen numerical acceptance measurements; these are not listening verdicts.

use crate::{dsp, valid_rate, Result};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};

pub fn welch(x: &[f32], rate: u32, segment: usize) -> Result<(Vec<f64>, Vec<f64>)> {
    if rate == 0 || x.len() < 2 || x.iter().any(|v| !v.is_finite()) || segment < 2 {
        return Err("Invalid Welch input".into());
    }
    let n = segment.min(x.len());
    let window: Vec<_> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .collect();
    let sum: f64 = window.iter().sum();
    let fft = FftPlanner::new().plan_fft_forward(n);
    let mut power = vec![0.; n / 2 + 1];
    let mut count = 0;
    for start in (0..=x.len() - n).step_by((n / 2).max(1)) {
        let mean = x[start..start + n].iter().map(|v| *v as f64).sum::<f64>() / n as f64;
        let mut z: Vec<_> = x[start..start + n]
            .iter()
            .zip(&window)
            .map(|(v, w)| Complex::new((*v as f64 - mean) * w, 0.))
            .collect();
        fft.process(&mut z);
        for (k, p) in power.iter_mut().enumerate() {
            *p += z[k].norm_sqr() / sum.powi(2)
                * if k == 0 || n.is_multiple_of(2) && k == n / 2 {
                    1.
                } else {
                    2.
                };
        }
        count += 1;
    }
    for p in &mut power {
        *p /= count as f64;
    }
    Ok((
        (0..power.len())
            .map(|k| k as f64 * rate as f64 / n as f64)
            .collect(),
        power,
    ))
}

pub fn envelope(x: &[f32], h: usize) -> Vec<f64> {
    if h == 0 {
        return Vec::new();
    }
    x.chunks_exact(h)
        .map(|w| {
            let sum_sq: f64 = w
                .iter()
                .map(|&v| {
                    let s = if v.is_finite() { f64::from(v) } else { 0.0 };
                    s * s
                })
                .sum();
            (sum_sq / h as f64).sqrt()
        })
        .collect()
}

fn onset(e: &[f64], threshold: f64) -> Option<usize> {
    let max = e.iter().copied().fold(0., f64::max);
    if max == 0. {
        None
    } else {
        e.iter().position(|v| *v >= threshold * max)
    }
}

fn db(a: f64, b: f64) -> f64 {
    10. * (a.max(1e-20) / b.max(1e-20)).log10()
}

#[derive(Debug, Serialize)]
pub struct FrozenScore {
    pub metrics: std::collections::BTreeMap<String, f64>,
    pub failed: Vec<String>,
}

pub fn frozen_score(x: &[f32], y: &[f32], rate: u32, tonal: bool) -> Result<FrozenScore> {
    if x.len() != y.len()
        || !(16000..=96000).contains(&rate)
        || x.iter().chain(y).any(|v| !v.is_finite())
    {
        return Err("Invalid comparison signals".into());
    }
    let h = (0.001 * rate as f64).round_ties_even() as usize;
    let (e, r) = (envelope(x, h), envelope(y, h));
    let mut metrics = std::collections::BTreeMap::new();
    let mut failed = Vec::new();
    let Some(on) = onset(&e, 0.05) else {
        return Ok(FrozenScore {
            metrics,
            failed: if onset(&r, 0.05).is_none() {
                vec![]
            } else {
                vec!["silent_reference".into()]
            },
        });
    };
    let Some(on_y) = onset(&r, 0.05) else {
        return Ok(FrozenScore {
            metrics,
            failed: vec!["missing_render".into()],
        });
    };
    metrics.insert("attack_ms".into(), on_y as f64 - on as f64);
    let a = on + 30;
    let b = e.len();
    if a + 2 > b {
        return Err("Too little post-attack data for frozen tail score".into());
    }
    let mid = (a + b) / 2;
    let ratio = |z: &[f64]| {
        db(
            z[mid..b].iter().map(|v| v * v).sum::<f64>() / (b - mid) as f64,
            z[a..mid].iter().map(|v| v * v).sum::<f64>() / (mid - a) as f64,
        )
    };
    metrics.insert("tail_shape_db".into(), ratio(&r) - ratio(&e));
    if tonal {
        let n = 8192.min(x.len() - on * h);
        let (f, a) = welch(&x[on * h..], rate, n)?;
        let (_, b) = welch(&y[on * h..], rate, n)?;
        let k = (0..f.len())
            .filter(|&i| f[i] >= 40. && f[i] < 5000.)
            .max_by(|&i, &j| a[i].total_cmp(&a[j]))
            .ok_or("No peak-score bins")?;
        let width = 9_f64.max(1.5 * f[1]);
        let sum_a: f64 = a.iter().sum();
        let sum_b: f64 = b.iter().sum();
        let band_a: f64 = (0..f.len())
            .filter(|&i| (f[i] - f[k]).abs() <= width)
            .map(|i| a[i])
            .sum();
        let band_b: f64 = (0..f.len())
            .filter(|&i| (f[i] - f[k]).abs() <= width)
            .map(|i| b[i])
            .sum();
        metrics.insert(
            "peak_share_db".into(),
            db(band_b / sum_b.max(1e-20), band_a / sum_a.max(1e-20)),
        );
    }
    for (name, value) in &metrics {
        let limit = if name == "attack_ms" { 5. } else { 3. };
        if !value.is_finite() || value.abs() > limit {
            failed.push(name.clone());
        }
    }
    Ok(FrozenScore { metrics, failed })
}

pub fn peaks(x: &[f32], rate: u32) -> Result<serde_json::Value> {
    let (f, p) = welch(x, rate, 8192.min(x.len()))?;
    let mut indices = dsp::peaks(&p);
    indices.sort_by(|&i, &j| p[j].total_cmp(&p[i]));
    indices.truncate(5);
    Ok(
        serde_json::json!({"rms":(x.iter().map(|v|(*v as f64).powi(2)).sum::<f64>()/x.len() as f64).sqrt(),"peaks_hz_dbfs":indices.into_iter().map(|i|[f[i],10.*p[i].max(1e-24).log10()]).collect::<Vec<_>>()}),
    )
}

pub fn landmarks(x: &[f32], rate: u32) -> std::collections::BTreeMap<String, Option<f64>> {
    let h = (0.002 * rate as f64).round_ties_even() as usize;
    if rate == 0 || h == 0 {
        return std::collections::BTreeMap::new();
    }
    let e = envelope(x, h);
    let mut out = std::collections::BTreeMap::new();
    for (note, (a, b)) in [(0.40, 2.62), (3.23, 5.65)].into_iter().enumerate() {
        let ids: Vec<_> = (0..e.len())
            .filter(|&i| {
                let t = (i as f64 + 0.5) * h as f64 / rate as f64;
                t >= a && t <= b
            })
            .collect();
        if ids.is_empty() {
            continue;
        }
        let smooth: Vec<_> = (0..ids.len())
            .map(|j| {
                (-2..=2)
                    .filter_map(|d| {
                        (j as isize + d)
                            .try_into()
                            .ok()
                            .and_then(|k: usize| ids.get(k))
                            .map(|&i| e[i])
                    })
                    .sum::<f64>()
                    / 5.
            })
            .collect();
        let peak = smooth.iter().copied().fold(0., f64::max);
        for pct in [10, 50] {
            let active: Vec<_> = (0..ids.len())
                .filter(|&j| peak > 0. && smooth[j] >= peak * pct as f64 / 100.)
                .collect();
            let time = |j: usize| 1000. * (ids[j] as f64 + 0.5) * h as f64 / rate as f64;
            out.insert(
                format!("note_{}_entry_{}pct_ms", note + 1, pct),
                active.first().map(|&j| time(j)),
            );
            if pct == 10 {
                out.insert(
                    format!("note_{}_release_10pct_ms", note + 1),
                    active.last().map(|&j| time(j)),
                );
            }
        }
    }
    out
}

pub fn stft(x: &[f32], rate: u32, n: usize, hop: usize) -> (Vec<f64>, Vec<f64>, Vec<Vec<f64>>) {
    if !(2..=1_048_576).contains(&n) || hop == 0 || rate == 0 {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let window: Vec<_> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .collect();
    let sum: f64 = window.iter().sum();
    if !sum.is_finite() || sum <= 0.0 {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let fft = FftPlanner::new().plan_fft_forward(n);
    let starts: Vec<_> = (0..=x.len().div_ceil(hop))
        .map(|i| i.saturating_mul(hop))
        .collect();
    let frames = starts
        .iter()
        .map(|&s| {
            let mut z: Vec<_> = dsp::centered(x, s, n)
                .iter()
                .zip(&window)
                .map(|(&v, w)| {
                    let clean = if v.is_finite() { v } else { 0.0 };
                    Complex::new(clean * w, 0.)
                })
                .collect();
            fft.process(&mut z);
            z[..n / 2 + 1].iter().map(|v| v.norm() / sum).collect()
        })
        .collect();
    (
        (0..n / 2 + 1)
            .map(|k| k as f64 * rate as f64 / n as f64)
            .collect(),
        starts.iter().map(|&s| s as f64 / rate as f64).collect(),
        frames,
    )
}

/// Evaluate frozen portion-level criteria from reference and fitted harmonic pitch tracks
/// without coupling `vc-qa` to `vectracraft-mono::harmonic::Packet`.
#[allow(clippy::too_many_arguments)]
pub fn criteria_from_pitch_tracks(
    x: &[f32],
    y: &[f32],
    rate: u32,
    samples: usize,
    ref_pitch: &[f64],
    ref_voiced: &[bool],
    fitted_pitch: &[f64],
    fitted_voiced: &[bool],
) -> Result<serde_json::Value> {
    if rate == 0
        || x.len() != y.len()
        || x.len() != samples
        || ref_voiced.is_empty()
        || ref_pitch.len() != ref_voiced.len()
        || fitted_pitch.len() < ref_pitch.len()
        || fitted_voiced.len() < ref_voiced.len()
    {
        return Err("Criteria length or sample-rate mismatch".into());
    }
    if x.iter().any(|v| !v.is_finite()) || y.iter().any(|v| !v.is_finite()) {
        return Err("Criteria audio buffers contain non-finite samples".into());
    }
    let cents: Vec<_> = (0..ref_pitch.len())
        .filter(|&i| {
            ref_voiced[i]
                && fitted_voiced[i]
                && ref_pitch[i].is_finite()
                && ref_pitch[i] > 0.0
                && fitted_pitch[i].is_finite()
                && fitted_pitch[i] > 0.0
        })
        .map(|i| (1200. * (fitted_pitch[i] / ref_pitch[i]).log2()).abs())
        .filter(|c| c.is_finite())
        .collect();
    let mut sorted = cents.clone();
    sorted.sort_by(f64::total_cmp);
    let p95 = if sorted.is_empty() {
        None
    } else {
        Some(dsp::interp(&sorted, (sorted.len() - 1) as f64 * 0.95))
    };
    let voiced = ref_voiced.iter().filter(|v| **v).count();
    let (f, t, a) = stft(x, rate, 1024, 128);
    let (_, _, b) = stft(y, rate, 1024, 128);
    let mut portions = serde_json::Map::new();
    for (name, start, end) in [
        ("first held note", 0.8, 2.45),
        ("second held note", 3.7, 5.35),
        ("breath and first entry", 0.39, 0.75),
        ("gap and second entry", 2.7, 3.55),
        ("tail", 5.48, 5.8),
    ] {
        let mut source = 0.;
        let mut render = 0.;
        let mut error = 0.;
        let mut texture_source = 0.;
        let mut texture_render = 0.;
        let mut ea = Vec::new();
        let mut eb = Vec::new();
        for (i, &time) in t.iter().enumerate() {
            if time < start || time >= end {
                continue;
            }
            let pitch = dsp::interp(ref_pitch, time * rate as f64 / 128.);
            let v = ref_voiced[i.min(ref_voiced.len() - 1)];
            let (mut sa, mut sb) = (0., 0.);
            for (k, &hz) in f.iter().enumerate() {
                let (x_val, y_val) = (a[i][k], b[i][k]);
                sa += x_val * x_val;
                sb += y_val * y_val;
                error += (y_val - x_val).powi(2);
                if (3000. ..16000.).contains(&hz)
                    && (!v
                        || !pitch.is_finite()
                        || pitch <= 0.0
                        || (1..10).all(|h| (hz - h as f64 * pitch).abs() > 180.))
                {
                    texture_source += x_val * x_val;
                    texture_render += y_val * y_val;
                }
            }
            source += sa;
            render += sb;
            ea.push(sa.sqrt());
            eb.push(sb.sqrt());
        }
        let correlation = if ea.len() > 1 {
            let ma = ea.iter().sum::<f64>() / ea.len() as f64;
            let mb = eb.iter().sum::<f64>() / eb.len() as f64;
            let num = ea
                .iter()
                .zip(&eb)
                .map(|(a_v, b_v)| (a_v - ma) * (b_v - mb))
                .sum::<f64>();
            let den = (ea.iter().map(|v| (v - ma).powi(2)).sum::<f64>()
                * eb.iter().map(|v| (v - mb).powi(2)).sum::<f64>())
            .sqrt();
            if den > 0. {
                Some(num / den)
            } else {
                None
            }
        } else {
            None
        };
        portions.insert(name.into(),serde_json::json!({"level_db":db(render,source),"off_harmonic_3_16_khz_level_db":db(texture_render,texture_source),"magnitude_error_db_relative_to_reference":db(error,source),"envelope_correlation":correlation}));
    }
    let source = landmarks(x, rate);
    let rendered = landmarks(y, rate);
    let delta: std::collections::BTreeMap<_, _> = source
        .iter()
        .map(|(key, value)| {
            (
                key.clone(),
                value
                    .zip(rendered.get(key).copied().flatten())
                    .map(|(a_v, b_v)| b_v - a_v),
            )
        })
        .collect();
    let voiced_cov = if voiced > 0 {
        Some(100. * cents.len() as f64 / voiced as f64)
    } else {
        None
    };
    Ok(
        serde_json::json!({"timing_marker_error_ms":delta,"pitch_cents_median_abs":(!cents.is_empty()).then(||dsp::median(&cents)),"pitch_cents_p95_abs":p95,"voiced_coverage_pct":voiced_cov,"portions":portions,"peak":y.iter().map(|v|v.abs()).fold(0.,f32::max)}),
    )
}

pub fn verify_corpus_reports(
    prior: &serde_json::Value,
    independent: &serde_json::Value,
    six: &serde_json::Value,
) -> Result<serde_json::Value> {
    let mut checked = 0;
    let mut failures = Vec::new();
    let mut check_seeds = |label: &str, row: &serde_json::Value| -> Result<()> {
        let seeds = row["seeds"].as_object().ok_or("Missing seed metrics")?;
        if seeds.len() != 3 {
            return Err("Expected exactly three render seeds".into());
        }
        for seed in ["734", "927", "1229"] {
            let r = seeds.get(seed).ok_or("Missing frozen seed")?;
            let m = r["metrics"].as_object().ok_or("Missing metric map")?;
            for key in ["attack_ms", "tail_shape_db"] {
                if !m.contains_key(key) {
                    return Err("Missing frozen acceptance metric".into());
                }
            }
            if !label.contains("example-002") && !m.contains_key("peak_share_db") {
                return Err("Missing tonal peak-share metric".into());
            }
            for (key, value) in m {
                let v = value.as_f64().ok_or("Invalid metric number")?;
                let limit = match key.as_str() {
                    "attack_ms" => 5.,
                    "tail_shape_db" | "peak_share_db" => 3.,
                    _ => return Err("Unexpected frozen metric".into()),
                };
                if !v.is_finite() || v.abs() > limit {
                    failures.push(format!("{label}/{seed}/{key}: {v}"));
                }
            }
            let recorded = r["failed"].as_array().ok_or("Missing failed-gate list")?;
            if !recorded.is_empty() {
                failures.push(format!("{label}/{seed}: recorded failure {recorded:?}"));
            }
            checked += 1;
        }
        Ok(())
    };
    for group in ["prior", "holdout"] {
        let rows = prior[group].as_object().ok_or("Missing benchmark group")?;
        if rows.len() != 8 {
            return Err("Expected eight clips per prior/holdout group".into());
        }
        for (label, row) in rows {
            check_seeds(label, row)?;
        }
    }
    let rows = independent
        .as_object()
        .ok_or("Missing independent report")?;
    if rows.len() != 4 {
        return Err("Expected four independent clips".into());
    }
    for label in ["Bass A1", "Cello C3", "Brass C4", "Piano C4"] {
        check_seeds(label, rows.get(label).ok_or("Missing independent voice")?)?;
    }
    let mut regressions = 0;
    for group in ["bottles", "hurdy", "glass"] {
        let rows = six[group]
            .as_array()
            .ok_or("Missing native regression group")?;
        if rows.len() != 2 {
            return Err("Expected two samples per native regression group".into());
        }
        for row in rows {
            let rate = row["native_rate"]
                .as_u64()
                .ok_or("Missing native rate")?
                .to_string();
            let checks = row["checks"].as_object().ok_or("Missing native checks")?;
            for key in [rate.as_str(), "44100"] {
                let q = checks.get(key).ok_or("Missing native/44.1 kHz check")?;
                for (field, limit) in [
                    ("attack_10pct_error_ms", 5.),
                    (
                        "rebuilt_power_change_at_reference_peak_db_relative_to_total",
                        2.,
                    ),
                ] {
                    let v = q[field].as_f64().ok_or("Missing regression metric")?;
                    if !v.is_finite() || v.abs() > limit {
                        failures.push(format!("{group}/{key}/{field}: {v}"));
                    }
                }
                if q["passed"] != true {
                    failures.push(format!("{group}/{key}: recorded regression"));
                }
            }
            regressions += 1;
        }
    }
    Ok(
        serde_json::json!({"renders":checked,"clips":20,"native_regressions":regressions,"failures":failures,"passed":failures.is_empty()}),
    )
}

pub fn verify_flute_report(report: &serde_json::Value) -> Result<serde_json::Value> {
    let mut failures = Vec::new();
    let metric = |row: &serde_json::Value, part: &str| -> Result<f64> {
        row["portions"][part]["magnitude_error_db_relative_to_reference"]
            .as_f64()
            .ok_or("Missing flute magnitude score".into())
    };
    let before = &report["before"];
    for seed in ["734", "927", "1229"] {
        let row = &report["seeds"][seed];
        let tail_now = metric(row, "tail")?;
        let tail_before = metric(before, "tail")?;
        if !tail_now.is_finite() || !tail_before.is_finite() || tail_now >= tail_before - 3. {
            failures.push(format!("{seed}: tail improvement below 3 dB"));
        }
        for part in ["first held note", "second held note"] {
            let p_now = metric(row, part)?;
            let p_before = metric(before, part)?;
            if !p_now.is_finite() || !p_before.is_finite() || (p_now - p_before).abs() >= 0.1 {
                failures.push(format!("{seed}: held-note drift {part}"));
            }
        }
        for (key, value) in row["timing_marker_error_ms"]
            .as_object()
            .ok_or("Missing timing markers")?
        {
            let tv = value.as_f64().ok_or("Missing flute timing value")?;
            if !tv.is_finite() || tv.abs() > 4.1 {
                failures.push(format!("{seed}: timing {key}"));
            }
        }
    }
    if report["breath_onsets"]
        .as_array()
        .ok_or("Missing breath evidence")?
        .len()
        != 2
    {
        failures.push("Expected two breath gestures".into());
    }
    if report["accent_unchanged_outside_gesture"] != true {
        failures.push("Accent changed samples outside gesture".into());
    }
    let accent_drift = report["accent_full_excerpt_rms_delta_db"]
        .as_f64()
        .ok_or("Missing accent level")?;
    if !accent_drift.is_finite() || accent_drift.abs() >= 0.15 {
        failures.push("Accent whole-clip level drift".into());
    }
    if report["source_unchanged"] != true {
        failures.push("Source preservation not verified".into());
    }
    Ok(serde_json::json!({"passed":failures.is_empty(),"failures":failures}))
}

/// Schema version for [`ArtifactMeasurement`].
pub const ARTIFACT_MEASUREMENT_VERSION: u32 = 1;

/// Honest validity status for observational native audio measurements (`SC-LIB-012`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementValidity {
    Valid,
    Silent,
    InsufficientDuration,
    UnsupportedConfig,
}

/// Hann-windowed spectral energy distribution across standard mixing/review bands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpectralDistribution {
    /// Percentage of total spectral power below 250 Hz.
    pub low_pct: f64,
    /// Percentage of total spectral power in `[250 Hz, 4000 Hz)`.
    pub mid_pct: f64,
    /// Percentage of total spectral power at or above 4000 Hz.
    pub high_pct: f64,
    /// Power-weighted spectral centroid in Hz (`None` when silent).
    pub centroid_hz: Option<f64>,
    pub fft_size: usize,
    pub window: String,
    /// Optional mono-sum vs per-channel energy change in dB (`<= 0 dB` when out-of-phase stereo cancels on mono fold; `None` for mono).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mono_fold_cancellation_db: Option<f64>,
}

/// Observational ITU-R BS.1770-4 / EBU R128 loudness and true-peak report (`SC-LIB-012`).
/// Populated via the narrow optional `loudness` (`craft-audio-dsp = 0.1.0`) feature when enabled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoudnessMeasurement {
    pub available: bool,
    pub validity: MeasurementValidity,
    pub integrated_lufs: Option<f64>,
    pub short_term_max_lufs: Option<f64>,
    pub loudness_range_lu: Option<f64>,
    pub true_peak_dbfs: Option<f64>,
    pub backend: String,
    pub note: Option<String>,
}

/// Observational 40 ms time-resolved YIN pitch frame measured directly from rendered PCM audio (`Priority 11`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeasuredPitchFrame {
    pub time_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub f0_hz: Option<f64>,
    pub rms_linear: f64,
    pub yin_cmndf: f64,
    #[serde(default)]
    pub ambiguous_polyphonic: bool,
}

/// Revision-bound rendered-audio pitch observation for a Stage 1 note span (`Priority 11`).
/// Distinguishes actual waveform measurement from requested synthesis targets, polyphonic ambiguity,
/// muted/silent spans, and not-yet-measured takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RenderedPitchObservation {
    NotMeasured,
    Muted,
    Silent,
    AmbiguousPolyphonic,
    Unresolved,
    MeasuredHz(f64),
}

impl RenderedPitchObservation {
    pub fn display_text(self) -> String {
        match self {
            Self::NotMeasured => "NOT MEASURED".to_owned(),
            Self::Muted => "MUTED".to_owned(),
            Self::Silent => "SILENT".to_owned(),
            Self::AmbiguousPolyphonic => "AMBIGUOUS (poly)".to_owned(),
            Self::Unresolved => "UNRESOLVED".to_owned(),
            Self::MeasuredHz(hz) => format!("{hz:.1} Hz"),
        }
    }
}

/// Revision-bound observational measurement for an immutable audio buffer (`SC-LIB-012`, P2).
/// Strictly observational: never alters audio buffers, settings, or transport clocks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtifactMeasurement {
    pub schema_version: u32,
    pub artifact_id: u64,
    pub artifact_sha256: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: usize,
    pub duration_s: f64,
    pub validity: MeasurementValidity,
    pub sample_peak_linear: f64,
    pub sample_peak_dbfs: Option<f64>,
    pub rms_linear: f64,
    pub rms_dbfs: Option<f64>,
    pub crest_factor_db: Option<f64>,
    pub dc_offset: f64,
    pub spectral: Option<SpectralDistribution>,
    pub loudness: LoudnessMeasurement,
    /// Time-resolved YIN pitch observations measured directly from this artifact's PCM waveform.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitch_frames: Vec<MeasuredPitchFrame>,
}

impl ArtifactMeasurement {
    /// Resolve the actual rendered waveform pitch over `[start_s, end_s]` for a Stage 1 note cue.
    pub fn resolve_rendered_note_pitch(
        &self,
        start_s: f64,
        end_s: f64,
        is_polyphonic_group: bool,
        is_muted: bool,
    ) -> RenderedPitchObservation {
        if is_muted {
            return RenderedPitchObservation::Muted;
        }
        if self.validity == MeasurementValidity::Silent {
            return RenderedPitchObservation::Silent;
        }
        if is_polyphonic_group {
            return RenderedPitchObservation::AmbiguousPolyphonic;
        }
        if self.pitch_frames.is_empty()
            || !start_s.is_finite()
            || !end_s.is_finite()
            || end_s <= start_s
        {
            return RenderedPitchObservation::NotMeasured;
        }
        let span = end_s - start_s;
        let trim = (span * 0.12).min(0.035);
        let lo = start_s + trim;
        let hi = (end_s - trim).max(lo + 0.005);
        let mut in_span: Vec<&MeasuredPitchFrame> = self
            .pitch_frames
            .iter()
            .filter(|pf| pf.time_s >= lo - 0.020 && pf.time_s <= hi + 0.020)
            .collect();
        if in_span.is_empty() {
            let mid = 0.5 * (start_s + end_s);
            if let Some(nearest) = self
                .pitch_frames
                .iter()
                .min_by(|a, b| (a.time_s - mid).abs().total_cmp(&(b.time_s - mid).abs()))
            {
                if (nearest.time_s - mid).abs() <= 0.050 {
                    in_span.push(nearest);
                }
            }
        }
        if in_span.is_empty() {
            return RenderedPitchObservation::Unresolved;
        }
        let active: Vec<&MeasuredPitchFrame> = in_span
            .into_iter()
            .filter(|pf| pf.rms_linear > 1e-4)
            .collect();
        if active.is_empty() {
            return RenderedPitchObservation::Silent;
        }
        let ambig_count = active.iter().filter(|pf| pf.ambiguous_polyphonic).count();
        if ambig_count * 2 >= active.len() {
            return RenderedPitchObservation::AmbiguousPolyphonic;
        }
        let mut voiced_hz: Vec<f64> = active
            .iter()
            .filter_map(|pf| pf.f0_hz.filter(|hz| hz.is_finite() && *hz > 0.0))
            .collect();
        if voiced_hz.is_empty() {
            return RenderedPitchObservation::Unresolved;
        }
        voiced_hz.sort_by(f64::total_cmp);
        let med = voiced_hz[voiced_hz.len() / 2];
        // Flag severe bimodal instability (>120 cents IQR across supposed single note) as ambiguous.
        if voiced_hz.len() >= 4 {
            let q1 = voiced_hz[voiced_hz.len() / 4];
            let q3 = voiced_hz[(voiced_hz.len() * 3) / 4];
            if q1 > 0.0 && 1200.0 * (q3 / q1).log2() > 120.0 {
                return RenderedPitchObservation::AmbiguousPolyphonic;
            }
        }
        RenderedPitchObservation::MeasuredHz(med)
    }
}

fn compute_rendered_pitch_frames(
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
    is_silent: bool,
) -> Vec<MeasuredPitchFrame> {
    if is_silent || sample_rate < 8_000 {
        return Vec::new();
    }
    let ch = usize::from(channels.max(1));
    let frames = samples.len() / ch;
    let decim = (sample_rate / 8_000).clamp(1, 48) as usize;
    let ds_rate = f64::from(sample_rate) / decim as f64;
    let ds_len = frames / decim;
    let win = ((0.080 * ds_rate).round() as usize).clamp(64, 1024);
    if ds_len < win {
        return Vec::new();
    }
    let mut mono_ds = Vec::with_capacity(ds_len);
    for d_idx in 0..ds_len {
        let base_f = d_idx * decim;
        let mut acc = 0.0_f64;
        for sub in 0..decim {
            let idx = (base_f + sub) * ch;
            let s = if ch == 1 {
                f64::from(samples[idx])
            } else {
                0.5 * (f64::from(samples[idx]) + f64::from(samples[idx + 1]))
            };
            acc += s;
        }
        mono_ds.push(acc / decim as f64);
    }
    let hop = ((0.040 * ds_rate).round() as usize).max(1);
    let half_w = win / 2;
    let min_tau = ((ds_rate / 2200.0).floor() as usize).max(2);
    let max_tau = ((ds_rate / 32.0).ceil() as usize).min(half_w.saturating_sub(2));
    if min_tau >= max_tau {
        return Vec::new();
    }
    let mut d_buf = vec![0.0_f64; max_tau + 2];
    let mut cmndf = vec![1.0_f64; max_tau + 2];
    let mut out = Vec::with_capacity((ds_len - win) / hop + 1);
    let mut start = 0usize;
    while start + win <= ds_len {
        let seg = &mono_ds[start..start + win];
        let time_s = (start + half_w) as f64 / ds_rate;
        let rms = (seg.iter().map(|&v| v * v).sum::<f64>() / win as f64).sqrt();
        if rms <= 1e-4 {
            out.push(MeasuredPitchFrame {
                time_s,
                f0_hz: None,
                rms_linear: rms,
                yin_cmndf: 1.0,
                ambiguous_polyphonic: false,
            });
            start += hop;
            continue;
        }
        let mut running = 0.0_f64;
        for tau in 1..=max_tau + 1 {
            let mut sum = 0.0_f64;
            for j in 0..half_w {
                let diff = seg[j] - seg[j + tau];
                sum += diff * diff;
            }
            d_buf[tau] = sum;
            running += sum;
            cmndf[tau] = if running > 1e-24 {
                sum * (tau as f64) / running
            } else {
                1.0
            };
        }
        let mut chosen_tau: Option<usize> = None;
        let mut tau = min_tau;
        while tau <= max_tau {
            if cmndf[tau] < 0.16 {
                while tau < max_tau && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                chosen_tau = Some(tau);
                break;
            }
            tau += 1;
        }
        if chosen_tau.is_none() {
            let mut best_t = min_tau;
            let mut best_v = cmndf[min_tau];
            for (t, &v) in cmndf.iter().enumerate().take(max_tau + 1).skip(min_tau + 1) {
                if v < best_v {
                    best_v = v;
                    best_t = t;
                }
            }
            if best_v <= 0.32 {
                chosen_tau = Some(best_t);
            }
        }
        if let Some(t0) = chosen_tau {
            let min_d = cmndf[t0];
            let interp_tau = if t0 > 1 && t0 <= max_tau {
                let s0 = cmndf[t0 - 1];
                let s1 = cmndf[t0];
                let s2 = cmndf[t0 + 1];
                let denom = 2.0 * (2.0 * s1 - s2 - s0);
                if denom.abs() > 1e-12 {
                    (t0 as f64 + (s2 - s0) / denom).clamp(t0 as f64 - 0.5, t0 as f64 + 0.5)
                } else {
                    t0 as f64
                }
            } else {
                t0 as f64
            };
            let f0 = ds_rate / interp_tau;
            // Detect polyphonic ambiguity: either mediocre CMNDF (>0.22) alongside an incommensurate
            // competing period dip (<0.34), or a 3:4 / 4:5:6 chord virtual subharmonic where YIN finds
            // a clean common period (`f0 = root / 4`) whose lower harmonics H1..H3 are spectrally absent.
            let mut incommensurate_dip = false;
            if min_d > 0.14 {
                for t in min_tau..=max_tau {
                    if cmndf[t] <= (min_d * 1.35).max(0.28)
                        && cmndf[t] <= cmndf[t - 1]
                        && cmndf[t] <= cmndf[t + 1]
                    {
                        let ratio = (t as f64) / interp_tau;
                        let near_int = (ratio - ratio.round().max(1.0)).abs() <= 0.08
                            || ((1.0 / ratio) - (1.0 / ratio).round().max(1.0)).abs() <= 0.08;
                        if !near_int {
                            incommensurate_dip = true;
                            break;
                        }
                    }
                }
            }
            let n_w = win.max(1);
            let harm_power = |h_mult: usize| -> f64 {
                let fh = (h_mult as f64) * f0;
                if fh >= 0.48 * ds_rate {
                    return 0.0;
                }
                let omega = std::f64::consts::TAU * fh / ds_rate;
                let mut re = 0.0_f64;
                let mut im = 0.0_f64;
                for (idx, &x) in seg.iter().enumerate() {
                    let w = 0.5 * (1.0 - (std::f64::consts::TAU * idx as f64 / n_w as f64).cos());
                    let ang = omega * idx as f64;
                    re += x * w * ang.cos();
                    im -= x * w * ang.sin();
                }
                re * re + im * im
            };
            let low2_pw = harm_power(1) + harm_power(2);
            let upper_chord_pw = harm_power(3) + harm_power(4) + harm_power(5) + harm_power(6);
            let virtual_chord_subharmonic =
                upper_chord_pw > 1e-12 && low2_pw < upper_chord_pw * 0.04;
            let ambiguous =
                min_d > 0.26 || (min_d > 0.16 && incommensurate_dip) || virtual_chord_subharmonic;
            out.push(MeasuredPitchFrame {
                time_s,
                f0_hz: (!ambiguous).then_some(f0),
                rms_linear: rms,
                yin_cmndf: min_d,
                ambiguous_polyphonic: ambiguous,
            });
        } else {
            // Active RMS > 1e-4 with no single period <= 0.32: check if harmonic comb beats (chord) vs noise
            let min_v = cmndf[min_tau..=max_tau]
                .iter()
                .copied()
                .fold(1.0_f64, f64::min);
            out.push(MeasuredPitchFrame {
                time_s,
                f0_hz: None,
                rms_linear: rms,
                yin_cmndf: min_v,
                ambiguous_polyphonic: min_v < 0.62,
            });
        }
        start += hop;
    }
    out
}

fn finite_opt(v: f64) -> Option<f64> {
    v.is_finite().then_some(v)
}

fn linear_to_dbfs(val: f64) -> Option<f64> {
    if !val.is_finite() || val <= 1e-12 {
        None
    } else {
        finite_opt(20.0 * val.log10())
    }
}

#[cfg(feature = "loudness")]
fn compute_ebur128_loudness(
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
    duration_s: f64,
    is_silent: bool,
) -> LoudnessMeasurement {
    const BACKEND: &str = "craft-audio-dsp 0.1.0 (ITU-R BS.1770-4 / EBU R128)";
    if is_silent {
        return LoudnessMeasurement {
            available: true,
            validity: MeasurementValidity::Silent,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs: None,
            backend: BACKEND.to_owned(),
            note: Some("Digital silence (below -70 LUFS EBU R128 absolute gate)".to_owned()),
        };
    }

    if channels == 0 || sample_rate < 1_000 {
        return LoudnessMeasurement {
            available: false,
            validity: MeasurementValidity::UnsupportedConfig,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs: None,
            backend: BACKEND.to_owned(),
            note: Some("craft-audio-dsp rejected sample_rate/channel configuration".to_owned()),
        };
    }

    let ch = usize::from(channels);
    let usable_len = (samples.len() / ch) * ch;
    if usable_len == 0 {
        return LoudnessMeasurement {
            available: false,
            validity: MeasurementValidity::UnsupportedConfig,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs: None,
            backend: BACKEND.to_owned(),
            note: Some("Buffer contained no complete audio frames".to_owned()),
        };
    }

    let mut meter = craft_audio_dsp::loudness::LoudnessMeter::new(f64::from(sample_rate), ch);
    meter.process_interleaved(&samples[..usable_len]);
    meter.end_program();

    let tp_db = meter.true_peak_dbtp();
    let true_peak_dbfs = (tp_db.is_finite() && tp_db > -240.0).then_some(tp_db);

    // EBU R128 momentary gating requires at least 400 ms.
    if duration_s < 0.4 {
        return LoudnessMeasurement {
            available: true,
            validity: MeasurementValidity::InsufficientDuration,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs,
            backend: BACKEND.to_owned(),
            note: Some(format!(
                "Duration {:.0} ms is shorter than the 400 ms EBU R128 momentary window; sample/true peak remain valid",
                duration_s * 1000.0
            )),
        };
    }

    let raw_i = meter.integrated();
    let integrated_lufs = (raw_i.is_finite() && raw_i > -120.0).then_some(raw_i);
    let short_term_max_lufs = if duration_s >= 3.0 {
        let st = meter.max_short_term();
        (st.is_finite() && st > -120.0).then_some(st)
    } else {
        None
    };
    let loudness_range_lu = if duration_s >= 3.0 && integrated_lufs.is_some() {
        let lra = meter.loudness_range();
        (lra.is_finite() && lra >= 0.0).then_some(lra)
    } else {
        None
    };

    let (validity, note) = if integrated_lufs.is_some() {
        (MeasurementValidity::Valid, None)
    } else {
        (
            MeasurementValidity::Silent,
            Some("Signal fell below the -70 LUFS EBU R128 absolute gate".to_owned()),
        )
    };

    LoudnessMeasurement {
        available: true,
        validity,
        integrated_lufs,
        short_term_max_lufs,
        loudness_range_lu,
        true_peak_dbfs,
        backend: BACKEND.to_owned(),
        note,
    }
}

#[cfg(not(feature = "loudness"))]
fn compute_ebur128_loudness(
    _samples: &[f32],
    _channels: u16,
    _sample_rate: u32,
    _duration_s: f64,
    is_silent: bool,
) -> LoudnessMeasurement {
    LoudnessMeasurement {
        available: false,
        validity: if is_silent {
            MeasurementValidity::Silent
        } else {
            MeasurementValidity::UnsupportedConfig
        },
        integrated_lufs: None,
        short_term_max_lufs: None,
        loudness_range_lu: None,
        true_peak_dbfs: None,
        backend: "unavailable (compile with --features loudness for EBU R128)".to_owned(),
        note: Some(
            "EBU R128 loudness and true-peak require the narrow `loudness` crate feature"
                .to_owned(),
        ),
    }
}

/// Compute observational, revision-bound measurements (sample peak, RMS, crest factor, DC offset,
/// Hann-windowed spectral band distribution, and optional EBU R128 loudness/true peak) for an
/// interleaved mono or stereo PCM buffer. Never mutates audio or emits NaN/Inf.
pub fn compute_artifact_measurement(
    artifact_id: u64,
    artifact_sha256: String,
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
) -> Result<ArtifactMeasurement> {
    if !valid_rate(sample_rate) {
        return Err(
            format!("Unsupported sample rate {sample_rate} Hz (expected 8,000–96,000 Hz)").into(),
        );
    }
    if !(1..=2).contains(&channels) {
        return Err(format!("Unsupported channel count {channels} (expected 1 or 2)").into());
    }
    if samples.is_empty() || !samples.len().is_multiple_of(usize::from(channels)) {
        return Err("Measurement buffer is empty or not aligned to channel count".into());
    }
    if samples.iter().any(|v| !v.is_finite()) {
        return Err("Measurement buffer contains non-finite (NaN/Inf) samples".into());
    }

    let ch = usize::from(channels);
    let frames = samples.len() / ch;
    let duration_s = frames as f64 / f64::from(sample_rate);

    let mut peak_lin = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum_dc = 0.0_f64;
    for &s in samples {
        let v = f64::from(s);
        peak_lin = peak_lin.max(v.abs());
        sum_sq += v * v;
        sum_dc += v;
    }
    let rms_lin = (sum_sq / samples.len() as f64).sqrt();
    let dc_offset = sum_dc / samples.len() as f64;
    let is_silent = peak_lin <= 1e-9 || rms_lin <= 1e-12;

    let sample_peak_dbfs = linear_to_dbfs(peak_lin);
    let rms_dbfs = linear_to_dbfs(rms_lin);
    let crest_factor_db = match (sample_peak_dbfs, rms_dbfs) {
        (Some(p), Some(r)) => finite_opt((p - r).max(0.0)),
        _ => None,
    };

    let spectral = if !is_silent && frames >= 16 {
        let fft_size = frames.min(4096).next_power_of_two().min(frames).max(16);
        let seg = if fft_size > frames {
            (fft_size / 2).max(2)
        } else {
            fft_size
        };
        let psd_pair: Option<(Vec<f64>, Vec<f64>, Option<f64>)> = if channels == 1 {
            welch(samples, sample_rate, seg)
                .ok()
                .map(|(freqs, power)| (freqs, power, None))
        } else {
            let mut left = Vec::with_capacity(frames);
            let mut right = Vec::with_capacity(frames);
            let mut mono_sum_sq = 0.0_f64;
            let mut chan_sum_sq = 0.0_f64;
            for &[l, r] in samples.as_chunks::<2>().0 {
                left.push(l);
                right.push(r);
                let lf = f64::from(l);
                let rf = f64::from(r);
                let m = 0.5 * (lf + rf);
                mono_sum_sq += m * m;
                chan_sum_sq += 0.5 * (lf * lf + rf * rf);
            }
            let mono_fold_db = if chan_sum_sq > 1e-24 {
                let ratio = (mono_sum_sq / chan_sum_sq).sqrt().max(1e-6);
                finite_opt(20.0 * ratio.log10())
            } else {
                None
            };
            match (
                welch(&left, sample_rate, seg),
                welch(&right, sample_rate, seg),
            ) {
                (Ok((freqs, pl)), Ok((_, pr))) if pl.len() == pr.len() => {
                    let avg_power: Vec<f64> =
                        pl.into_iter().zip(pr).map(|(a, b)| 0.5 * (a + b)).collect();
                    Some((freqs, avg_power, mono_fold_db))
                }
                _ => None,
            }
        };
        if let Some((freqs, power, mono_fold_cancellation_db)) = psd_pair {
            let mut low = 0.0_f64;
            let mut mid = 0.0_f64;
            let mut high = 0.0_f64;
            let mut weighted_f = 0.0_f64;
            for (&hz, &p) in freqs.iter().zip(&power).skip(1) {
                if p <= 0.0 || !p.is_finite() {
                    continue;
                }
                if hz < 250.0 {
                    low += p;
                } else if hz < 4000.0 {
                    mid += p;
                } else {
                    high += p;
                }
                weighted_f += hz * p;
            }
            let total = low + mid + high;
            if total > 1e-24 {
                Some(SpectralDistribution {
                    low_pct: 100.0 * low / total,
                    mid_pct: 100.0 * mid / total,
                    high_pct: 100.0 * high / total,
                    centroid_hz: finite_opt(weighted_f / total),
                    fft_size: seg,
                    window: "hann".to_owned(),
                    mono_fold_cancellation_db,
                })
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let loudness = compute_ebur128_loudness(samples, channels, sample_rate, duration_s, is_silent);
    let pitch_frames = compute_rendered_pitch_frames(samples, channels, sample_rate, is_silent);
    let validity = if is_silent {
        MeasurementValidity::Silent
    } else if duration_s < 0.4 {
        MeasurementValidity::InsufficientDuration
    } else {
        MeasurementValidity::Valid
    };

    Ok(ArtifactMeasurement {
        schema_version: ARTIFACT_MEASUREMENT_VERSION,
        artifact_id,
        artifact_sha256,
        sample_rate,
        channels,
        frames,
        duration_s,
        validity,
        sample_peak_linear: peak_lin,
        sample_peak_dbfs,
        rms_linear: rms_lin,
        rms_dbfs,
        crest_factor_db,
        dc_offset,
        spectral,
        loudness,
        pitch_frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_gates_detect_timing_and_tonal_mismatch() {
        let rate = 48000;
        let x: Vec<_> = (0..48000)
            .map(|i| {
                if i < 4800 {
                    0.
                } else {
                    (0.2 * (-((i - 4800) as f64) / 18000.).exp()
                        * (std::f64::consts::TAU * 440. * i as f64 / rate as f64).sin())
                        as f32
                }
            })
            .collect();
        assert!(frozen_score(&x, &x, rate, true).unwrap().failed.is_empty());
        let mut delayed = vec![0.; x.len()];
        delayed[480..].copy_from_slice(&x[..x.len() - 480]);
        assert!(frozen_score(&x, &delayed, rate, true)
            .unwrap()
            .failed
            .contains(&"attack_ms".into()));
        let y: Vec<_> = x
            .iter()
            .enumerate()
            .map(|(i, v)| v * (std::f64::consts::TAU * 800. * i as f64 / rate as f64).cos() as f32)
            .collect();
        assert!(frozen_score(&x, &y, rate, true)
            .unwrap()
            .failed
            .contains(&"peak_share_db".into()));
    }

    #[test]
    fn envelope_landmarks_stft_and_criteria_guard_zero_and_empty_inputs() {
        assert!(envelope(&[0.5; 16], 0).is_empty());
        assert!(landmarks(&[0.5; 16], 0).is_empty());
        assert!(landmarks(&[0.5; 16], 100).is_empty());
        let (f, t, z) = stft(&[0.5; 16], 44_100, 0, 128);
        assert!(f.is_empty() && t.is_empty() && z.is_empty());
        let (f2, t2, z2) = stft(&[0.5; 16], 44_100, 64, 0);
        assert!(f2.is_empty() && t2.is_empty() && z2.is_empty());
        let (f3, t3, z3) = stft(&[0.5; 16], 0, 64, 16);
        assert!(f3.is_empty() && t3.is_empty() && z3.is_empty());
        assert!(
            criteria_from_pitch_tracks(&[0.0; 16], &[0.0; 16], 44_100, 16, &[], &[], &[], &[])
                .is_err()
        );
    }
}

#[cfg(test)]
mod artifact_measurement_tests {
    use super::*;
    use std::f64::consts::TAU;

    fn sine_wave(rate: u32, dur_s: f64, hz: f64, peak: f64) -> Vec<f32> {
        let n = (f64::from(rate) * dur_s).round() as usize;
        (0..n)
            .map(|i| (peak * (TAU * hz * i as f64 / f64::from(rate)).sin()) as f32)
            .collect()
    }

    #[test]
    fn v11_artifact_measurement_known_sine_silence_short_and_malformed() {
        let rate = 48_000_u32;
        let sig = sine_wave(rate, 2.0, 1000.0, 0.1);
        let m = compute_artifact_measurement(7, "sha-1k".into(), &sig, 1, rate).unwrap();
        assert_eq!(m.validity, MeasurementValidity::Valid);
        assert_eq!(m.artifact_id, 7);
        assert_eq!(m.artifact_sha256, "sha-1k");
        assert!((m.sample_peak_dbfs.unwrap() - (-20.0)).abs() < 0.05);
        assert!((m.rms_dbfs.unwrap() - (-23.01)).abs() < 0.05);
        assert!((m.crest_factor_db.unwrap() - 3.01).abs() < 0.05);
        let spec = m.spectral.as_ref().expect("spectral distribution");
        assert!(spec.mid_pct > 95.0, "1 kHz sine must sit in mid band");
        assert!((spec.centroid_hz.unwrap() - 1000.0).abs() < 35.0);

        let json = serde_json::to_string(&m).unwrap();
        assert!(!json.contains("NaN") && !json.contains("Infinity"));

        #[cfg(feature = "loudness")]
        {
            assert!(m.loudness.available);
            assert_eq!(m.loudness.validity, MeasurementValidity::Valid);
            let lufs = m.loudness.integrated_lufs.expect("integrated LUFS");
            assert!(
                (lufs - (-23.01)).abs() < 0.15,
                "expected ~-23.01 LUFS for mono 1 kHz -20 dBFS peak sine, got {lufs:.2}"
            );
            let tp = m.loudness.true_peak_dbfs.expect("true peak dBTP");
            assert!(
                (tp - (-20.0)).abs() < 0.15,
                "expected ~-20.0 dBTP, got {tp:.2}"
            );
        }

        let silence = vec![0.0_f32; rate as usize];
        let ms = compute_artifact_measurement(8, "sha-sil".into(), &silence, 1, rate).unwrap();
        assert_eq!(ms.validity, MeasurementValidity::Silent);
        assert!(ms.sample_peak_dbfs.is_none());
        assert!(ms.rms_dbfs.is_none());
        assert!(ms.loudness.integrated_lufs.is_none());

        let short = sine_wave(rate, 0.05, 1000.0, 0.25);
        let mshort = compute_artifact_measurement(9, "sha-short".into(), &short, 1, rate).unwrap();
        assert_eq!(mshort.validity, MeasurementValidity::InsufficientDuration);
        assert!(mshort.sample_peak_dbfs.is_some());
        assert!(mshort.rms_dbfs.is_some());
        assert!(mshort.loudness.integrated_lufs.is_none());

        for r in [44_100_u32, 96_000_u32] {
            let mono = sine_wave(r, 1.0, 440.0, 0.2);
            let mut stereo = Vec::with_capacity(mono.len() * 2);
            for s in mono {
                stereo.push(s);
                stereo.push(s);
            }
            let mst = compute_artifact_measurement(10, "sha-st".into(), &stereo, 2, r).unwrap();
            assert_eq!(mst.channels, 2);
            assert_eq!(mst.sample_rate, r);
            assert_eq!(mst.validity, MeasurementValidity::Valid);
        }

        assert!(compute_artifact_measurement(11, "bad".into(), &[f32::NAN; 100], 1, rate).is_err());
        assert!(compute_artifact_measurement(12, "bad".into(), &[0.0; 100], 0, rate).is_err());
        assert!(compute_artifact_measurement(13, "bad".into(), &[0.0; 100], 1, 200).is_err());
    }

    #[test]
    fn a10_stereo_antiphase_correlated_unequal_and_single_sided_psd() {
        let rate = 48_000_u32;
        let mono_1k = sine_wave(rate, 1.0, 1000.0, 0.25);

        let mut antiphase = Vec::with_capacity(mono_1k.len() * 2);
        for &s in &mono_1k {
            antiphase.push(s);
            antiphase.push(-s);
        }
        let m_anti =
            compute_artifact_measurement(21, "sha-anti".into(), &antiphase, 2, rate).unwrap();
        assert_eq!(m_anti.validity, MeasurementValidity::Valid);
        let spec_anti = m_anti
            .spectral
            .as_ref()
            .expect("antiphase stereo must still produce valid per-channel energy PSD");
        assert!(
            spec_anti.mid_pct > 95.0,
            "1 kHz antiphase stereo must measure >95% mid-band energy, got {:.2}%",
            spec_anti.mid_pct
        );
        assert!(
            (spec_anti.centroid_hz.unwrap() - 1000.0).abs() < 35.0,
            "antiphase centroid must remain near 1000 Hz, got {:?}",
            spec_anti.centroid_hz
        );
        assert!(
            spec_anti.mono_fold_cancellation_db.unwrap() <= -60.0,
            "antiphase mono-fold diagnostic must report deep cancellation, got {:?}",
            spec_anti.mono_fold_cancellation_db
        );

        let mut correlated = Vec::with_capacity(mono_1k.len() * 2);
        for &s in &mono_1k {
            correlated.push(s);
            correlated.push(s);
        }
        let m_corr =
            compute_artifact_measurement(22, "sha-corr".into(), &correlated, 2, rate).unwrap();
        let spec_corr = m_corr.spectral.as_ref().unwrap();
        assert!((spec_corr.centroid_hz.unwrap() - 1000.0).abs() < 35.0);
        assert!(spec_corr.mono_fold_cancellation_db.unwrap().abs() < 0.05);

        let mut single_sided = Vec::with_capacity(mono_1k.len() * 2);
        for &s in &mono_1k {
            single_sided.push(s);
            single_sided.push(0.0);
        }
        let m_single =
            compute_artifact_measurement(23, "sha-single".into(), &single_sided, 2, rate).unwrap();
        let spec_single = m_single.spectral.as_ref().unwrap();
        assert!(spec_single.mid_pct > 95.0);
        assert!((spec_single.mono_fold_cancellation_db.unwrap() - (-3.01)).abs() < 0.1);

        let low_120 = sine_wave(rate, 1.0, 120.0, 0.25);
        let high_6k = sine_wave(rate, 1.0, 6000.0, 0.25);
        let mut split_lr = Vec::with_capacity(low_120.len() * 2);
        for (&l, &r) in low_120.iter().zip(&high_6k) {
            split_lr.push(l);
            split_lr.push(r);
        }
        let m_split =
            compute_artifact_measurement(24, "sha-split".into(), &split_lr, 2, rate).unwrap();
        let spec_split = m_split.spectral.as_ref().unwrap();
        assert!((spec_split.low_pct - 50.0).abs() < 2.0);
        assert!((spec_split.high_pct - 50.0).abs() < 2.0);
    }

    #[test]
    fn rendered_pitch_observation_distinguishes_measured_hz_polyphony_and_mute() {
        let rate = 44_100;
        let tone_440 = sine_wave(rate, 1.0, 440.0, 0.35);
        let m_mono =
            compute_artifact_measurement(31, "sha-440".into(), &tone_440, 1, rate).unwrap();
        match m_mono.resolve_rendered_note_pitch(0.10, 0.90, false, false) {
            RenderedPitchObservation::MeasuredHz(hz) => {
                assert!(
                    (hz - 440.0).abs() < 3.0,
                    "expected ~440 Hz from rendered waveform, got {hz:.2} Hz"
                );
            }
            other => panic!("expected MeasuredHz(~440), got {other:?}"),
        }
        assert_eq!(
            m_mono.resolve_rendered_note_pitch(0.10, 0.90, false, true),
            RenderedPitchObservation::Muted
        );
        assert_eq!(
            m_mono.resolve_rendered_note_pitch(0.10, 0.90, true, false),
            RenderedPitchObservation::AmbiguousPolyphonic
        );

        let n = rate as usize;
        let triad: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                (0.22 * (TAU * 329.63 * t).sin()
                    + 0.22 * (TAU * 415.30 * t).sin()
                    + 0.22 * (TAU * 493.88 * t).sin()) as f32
            })
            .collect();
        let m_triad =
            compute_artifact_measurement(32, "sha-triad".into(), &triad, 1, rate).unwrap();
        assert_eq!(
            m_triad.resolve_rendered_note_pitch(0.10, 0.90, false, false),
            RenderedPitchObservation::AmbiguousPolyphonic
        );
    }

    #[cfg(feature = "loudness")]
    #[test]
    fn craft_audio_dsp_loudness_edge_cases_never_leak_zero_or_panic() {
        let bad_ch = compute_ebur128_loudness(&[0.1; 100], 0, 48_000, 1.0, false);
        assert!(!bad_ch.available);
        assert_eq!(bad_ch.validity, MeasurementValidity::UnsupportedConfig);

        let bad_sr = compute_ebur128_loudness(&[0.1; 100], 1, 500, 1.0, false);
        assert!(!bad_sr.available);
        assert_eq!(bad_sr.validity, MeasurementValidity::UnsupportedConfig);

        let empty = compute_ebur128_loudness(&[], 2, 48_000, 0.0, false);
        assert!(!empty.available);

        let partial = compute_ebur128_loudness(&[0.2], 2, 48_000, 0.0, false);
        assert!(!partial.available);

        let silence = compute_ebur128_loudness(&[0.0; 48_000], 1, 48_000, 1.0, true);
        assert_eq!(silence.validity, MeasurementValidity::Silent);
        assert!(silence.integrated_lufs.is_none());
        assert!(silence.short_term_max_lufs.is_none());
        assert!(silence.loudness_range_lu.is_none());
        assert!(silence.true_peak_dbfs.is_none());

        let one_sec = sine_wave(48_000, 1.0, 1_000.0, 0.25);
        let short_m = compute_ebur128_loudness(&one_sec, 1, 48_000, 1.0, false);
        assert!(short_m.available);
        assert!(short_m.true_peak_dbfs.is_some());
        assert!(short_m.short_term_max_lufs.is_none());
        assert!(short_m.loudness_range_lu.is_none());

        let mut stereo_odd = vec![0.1_f32; 48_000 * 2 + 1];
        stereo_odd[48_000 * 2] = 0.9;
        let odd_m = compute_ebur128_loudness(&stereo_odd, 2, 48_000, 1.0, false);
        assert!(odd_m.available);
        assert!(odd_m.true_peak_dbfs.is_some());
    }

    #[test]
    fn adversarial_metrics_rejects_nan_gate_bypass_stft_div_zero_and_bad_pitch_windows() {
        // 1. stft with n == 1 had Hann window [0.0] -> 0.0/0.0 = NaN
        let (times, freqs, frames) = stft(&[0.5_f32; 16], 48_000, 1, 4);
        assert!(
            times.is_empty() && freqs.is_empty() && frames.is_empty(),
            "stft(n=1) must return empty rather than NaN magnitudes"
        );

        // 2. envelope must sanitize non-finite samples to finite non-negative amplitudes
        let env = envelope(
            &[f32::NAN, 0.25, f32::INFINITY, -0.5, 0.1, 0.2, 0.3, 0.4],
            4,
        );
        assert!(
            env.iter().all(|v| v.is_finite() && *v >= 0.0),
            "envelope leaked non-finite sample: {env:?}"
        );

        // 3. resolve_rendered_note_pitch must reject NaN/Inf windows and non-finite/non-positive f0 frames
        let rate = 44_100;
        let tone = sine_wave(rate, 0.5, 440.0, 0.35);
        let mut m = compute_artifact_measurement(99, "sha-adv".into(), &tone, 1, rate).unwrap();
        assert_eq!(
            m.resolve_rendered_note_pitch(f64::NAN, 0.4, false, false),
            RenderedPitchObservation::NotMeasured
        );
        assert_eq!(
            m.resolve_rendered_note_pitch(0.0, f64::INFINITY, false, false),
            RenderedPitchObservation::NotMeasured
        );
        for pf in &mut m.pitch_frames {
            pf.f0_hz = Some(f64::NAN);
        }
        assert_eq!(
            m.resolve_rendered_note_pitch(0.1, 0.4, false, false),
            RenderedPitchObservation::Unresolved
        );
    }
}
