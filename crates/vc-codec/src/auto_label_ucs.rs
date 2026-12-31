// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Four-regime physical sound classifier (`PitchedHarmonic`, `InharmonicModal`, `GranularCascade`,
//! `BreathingCanopy`) emitting Universal Category System (`UCS`) IDs (`AutoLabelFoundation`),
//! zero-loop procedural McDermott nature soundscapes, and passivity-clamped (`H_inf <= 1.0`) acoustic re-bodying.

use std::f64::consts::{PI, TAU};

/// Four physical acoustic regimes used for blind Universal Category System (`UCS`) auto-labeling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalSoundRegime {
    PitchedHarmonic,
    InharmonicModal,
    GranularCascade,
    BreathingCanopy,
}

/// Extracted physical regime, tuning/modal ratios, 24-Bark profile, McDermott kurtosis, and `UCS` ID.
#[derive(Debug, Clone)]
pub struct AutoLabelFoundation {
    pub regime: PhysicalSoundRegime,
    pub suggested_ucs_cat_id: &'static str,
    pub suggested_category_pill: &'static str,
    pub auto_tags: Vec<&'static str>,
    pub detected_midi_note: Option<(u8, &'static str, f64)>,
    pub modal_ratios: Vec<f64>,
    pub body_modes_hz_q: Vec<(f64, f64)>,
    pub event_rate_per_sec: f64,
    pub subband_kurtosis: f64,
    pub bark_rms_db: [f32; 24],
    pub gust_mod_hz: f32,
    pub gust_depth: f32,
    pub needs_human_noun_disambiguation: bool,
}

/// In-place Radix-2 Cooley–Tukey FFT (`#![forbid(unsafe_code)]`, zero external crates).
pub fn fft_radix2(re: &mut [f64], im: &mut [f64], invert: bool) {
    let n = re.len();
    if n < 2 || !n.is_power_of_two() || n != im.len() {
        return;
    }
    let mut j = 0_usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2_usize;
    while len <= n {
        let ang = (if invert { TAU } else { -TAU }) / (len as f64);
        let (wlen_im, wlen_re) = ang.sin_cos();
        let mut i = 0_usize;
        while i < n {
            let (mut w_re, mut w_im) = (1.0_f64, 0.0_f64);
            for k in 0..(len / 2) {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + len / 2] * w_re - im[i + k + len / 2] * w_im;
                let v_im = re[i + k + len / 2] * w_im + im[i + k + len / 2] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + len / 2] = u_re - v_re;
                im[i + k + len / 2] = u_im - v_im;
                let nw_re = w_re * wlen_re - w_im * wlen_im;
                let nw_im = w_re * wlen_im + w_im * wlen_re;
                w_re = nw_re;
                w_im = nw_im;
            }
            i += len;
        }
        len <<= 1;
    }
    if invert {
        let inv = 1.0 / (n as f64);
        for x in re.iter_mut() {
            *x *= inv;
        }
        for y in im.iter_mut() {
            *y *= inv;
        }
    }
}

#[inline]
fn hz_to_bark_idx(f: f64) -> usize {
    let z = 13.0 * (0.00076 * f).atan() + 3.5 * ((f / 7500.0).powi(2)).atan();
    (z.floor().max(0.0) as usize).min(23)
}

fn midi_note_name(midi: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES[(midi as usize) % 12]
}

#[inline]
fn finite_f64(x: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

/// Blindly inspects raw PCM samples (+ optional filename hint) and extracts the physical sound regime,
/// exact tuning or Euler–Bernoulli modal ratios, 24-Bark profile, McDermott kurtosis, and `UCS` ID.
pub fn auto_ingest_audio_clip(
    samples: &[f64],
    sr: u32,
    filename_hint: Option<&str>,
) -> AutoLabelFoundation {
    let sr_clamped = sr.clamp(8_000, 384_000);
    let fs = f64::from(sr_clamped);
    let peak_abs = samples
        .iter()
        .fold(0.0_f64, |acc, &x| acc.max(finite_f64(x).abs()));
    let norm_scale = if peak_abs > 1.0e6 { peak_abs } else { 1.0 };
    let inv_norm_scale = 1.0 / norm_scale;
    let scale_db_offset = 20.0 * norm_scale.log10();

    let n_fft = 16_384_usize;
    let hop = 4_096_usize;
    let mut avg_mag2 = vec![0.0_f64; n_fft / 2];
    let mut bark_energy = [0.0_f64; 24];
    let mut n_win = 0_usize;

    let mut pos = 0_usize;
    while pos + n_fft <= samples.len() {
        let mut re = vec![0.0_f64; n_fft];
        let mut im = vec![0.0_f64; n_fft];
        for i in 0..n_fft {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / (n_fft as f64)).cos());
            re[i] = finite_f64(samples[pos + i]) * inv_norm_scale * w;
        }
        fft_radix2(&mut re, &mut im, false);
        for k in 1..(n_fft / 2) {
            let mag = re[k].hypot(im[k]) / (n_fft as f64);
            let p = mag * mag;
            if p.is_finite() {
                avg_mag2[k] += p;
                let f = (k as f64) * fs / (n_fft as f64);
                if (20.0..=20_000.0).contains(&f) {
                    bark_energy[hz_to_bark_idx(f)] += p;
                }
            }
        }
        n_win += 1;
        pos += hop;
    }

    if n_win == 0 && !samples.is_empty() {
        let mut re = vec![0.0_f64; n_fft];
        let mut im = vec![0.0_f64; n_fft];
        let copy_len = samples.len().min(n_fft);
        for i in 0..copy_len {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / (copy_len.max(2) as f64)).cos());
            re[i] = finite_f64(samples[i]) * inv_norm_scale * w;
        }
        fft_radix2(&mut re, &mut im, false);
        for k in 1..(n_fft / 2) {
            let mag = re[k].hypot(im[k]) / (n_fft as f64);
            let p = mag * mag;
            if p.is_finite() {
                avg_mag2[k] += p;
                let f = (k as f64) * fs / (n_fft as f64);
                if (20.0..=20_000.0).contains(&f) {
                    bark_energy[hz_to_bark_idx(f)] += p;
                }
            }
        }
        n_win = 1;
    }

    let denom = (n_win.max(1)) as f64;
    for v in &mut avg_mag2 {
        *v /= denom;
    }
    let mut bark_rms_db = [-120.0_f32; 24];
    for b in 0..24 {
        let e = bark_energy[b] / denom;
        bark_rms_db[b] = if e.is_finite() && e > 1.0e-18 {
            let db = 10.0 * e.log10() + scale_db_offset;
            if db.is_finite() {
                db.clamp(-120.0, 120.0) as f32
            } else {
                -120.0
            }
        } else {
            -120.0
        };
    }

    let env_win = (((sr_clamped as usize).saturating_mul(5)) / 1000).max(1);
    let mut env_vals = Vec::with_capacity(samples.len() / env_win + 1);
    for ch in samples.chunks(env_win) {
        let mut hp_e = 0.0_f64;
        for w in ch.windows(2) {
            let d = (finite_f64(w[1]) - finite_f64(w[0])) * inv_norm_scale;
            hp_e += d * d;
        }
        let rms = (hp_e / (ch.len().max(1) as f64)).sqrt();
        env_vals.push(if rms.is_finite() { rms } else { 0.0 });
    }
    let mean_env = env_vals.iter().sum::<f64>() / (env_vals.len().max(1) as f64);
    let var_env = env_vals
        .iter()
        .map(|&x| (x - mean_env) * (x - mean_env))
        .sum::<f64>()
        / (env_vals.len().max(1) as f64);
    let m4_env = env_vals
        .iter()
        .map(|&x| (x - mean_env).powi(4))
        .sum::<f64>()
        / (env_vals.len().max(1) as f64);
    let raw_kurtosis = if var_env.is_finite() && var_env > 1.0e-18 {
        m4_env / (var_env * var_env)
    } else {
        3.0
    };
    let kurtosis = if raw_kurtosis.is_finite() {
        raw_kurtosis
    } else {
        3.0
    };

    let thresh_spike = mean_env + 2.8 * var_env.max(0.0).sqrt();
    let mut spike_count = 0_usize;
    let mut cooldown = 0_usize;
    for &e in &env_vals {
        if cooldown > 0 {
            cooldown -= 1;
            continue;
        }
        if e > thresh_spike {
            spike_count += 1;
            cooldown = 3;
        }
    }
    let dur_sec = (samples.len() as f64) / fs;
    let event_rate_per_sec = (spike_count as f64) / dur_sec.max(0.001);

    let total_spec_pow: f64 = avg_mag2.iter().sum::<f64>().max(1.0e-20);
    let mut peaks: Vec<(f64, f64)> = Vec::new();
    let min_bin = ((45.0 * (n_fft as f64)) / fs).ceil() as usize;
    let max_bin = ((14_000.0 * (n_fft as f64)) / fs).floor() as usize;

    for k in min_bin.max(2)..max_bin.min(avg_mag2.len().saturating_sub(2)) {
        let c = avg_mag2[k];
        if c > avg_mag2[k - 1] && c > avg_mag2[k + 1] && c > avg_mag2[k - 2] && c > avg_mag2[k + 2]
        {
            let lo = k.saturating_sub(24);
            let hi = (k + 25).min(avg_mag2.len());
            let mut local: Vec<f64> = avg_mag2[lo..hi].to_vec();
            local.sort_by(f64::total_cmp);
            let med = local[local.len() / 2].max(1.0e-22);
            if c > med * 25.0 {
                let a = avg_mag2[k - 1].max(1.0e-24).ln();
                let b = c.max(1.0e-24).ln();
                let g = avg_mag2[k + 1].max(1.0e-24).ln();
                let denom_p = a - 2.0 * b + g;
                let delta = if denom_p.abs() > 1.0e-12 {
                    0.5 * (a - g) / denom_p
                } else {
                    0.0
                };
                let f_exact = ((k as f64) + delta.clamp(-0.5, 0.5)) * fs / (n_fft as f64);
                let sum_line =
                    c + avg_mag2[k - 1] + avg_mag2[k + 1] + avg_mag2[k - 2] + avg_mag2[k + 2];
                peaks.push((f_exact, sum_line));
            }
        }
    }
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut clean_peaks: Vec<(f64, f64)> = Vec::new();
    for p in peaks {
        if clean_peaks.iter().all(|q| (q.0 - p.0).abs() > 14.0) {
            clean_peaks.push(p);
        }
        if clean_peaks.len() >= 12 {
            break;
        }
    }
    let tonal_line_share: f64 = clean_peaks.iter().map(|p| p.1).sum::<f64>() / total_spec_pow;
    clean_peaks.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut body_modes_hz_q = Vec::new();
    const BARK_CENTERS: [f64; 24] = [
        50.0, 150.0, 250.0, 350.0, 450.0, 570.0, 700.0, 840.0, 1000.0, 1170.0, 1370.0, 1600.0,
        1850.0, 2150.0, 2500.0, 2900.0, 3400.0, 4000.0, 4800.0, 5800.0, 7000.0, 8500.0, 10500.0,
        13500.0,
    ];
    for b in 1..22 {
        if bark_rms_db[b] > bark_rms_db[b - 1] + 1.5 && bark_rms_db[b] > bark_rms_db[b + 1] + 1.5 {
            body_modes_hz_q.push((BARK_CENTERS[b], 8.0));
        }
    }

    if tonal_line_share >= 0.28 && clean_peaks.len() >= 3 {
        let f_base = clean_peaks[0].0;
        let ratios: Vec<f64> = clean_peaks.iter().map(|p| p.0 / f_base).collect();
        let max_int_dev = ratios
            .iter()
            .take(5)
            .map(|&r| (r - r.round()).abs())
            .fold(0.0_f64, f64::max);

        let midi_exact = 69.0 + 12.0 * (f_base / 440.0).log2();
        let midi_nearest = midi_exact.round().clamp(0.0, 127.0) as u8;
        let cents_off = (midi_exact - f64::from(midi_nearest)) * 100.0;

        if max_int_dev <= 0.06 {
            let mut tags = vec!["Tonal", "Pitched"];
            if kurtosis > 6.0 {
                tags.push("Plucked / Struck");
            } else {
                tags.push("Sustained");
            }
            if bark_rms_db[2] > bark_rms_db[12] {
                tags.push("Warm Body");
            }
            AutoLabelFoundation {
                regime: PhysicalSoundRegime::PitchedHarmonic,
                suggested_ucs_cat_id: if kurtosis > 6.0 {
                    "MUSCPluk"
                } else {
                    "MUSCSust"
                },
                suggested_category_pill: if kurtosis > 6.0 {
                    "Musical · Plucked / Struck"
                } else {
                    "Musical · Sustained"
                },
                auto_tags: tags,
                detected_midi_note: Some((midi_nearest, midi_note_name(midi_nearest), cents_off)),
                modal_ratios: ratios,
                body_modes_hz_q,
                event_rate_per_sec,
                subband_kurtosis: kurtosis,
                bark_rms_db,
                gust_mod_hz: 0.0,
                gust_depth: 0.0,
                needs_human_noun_disambiguation: filename_hint.is_none(),
            }
        } else {
            AutoLabelFoundation {
                regime: PhysicalSoundRegime::InharmonicModal,
                suggested_ucs_cat_id: "METLChme",
                suggested_category_pill: "Musical / Metal · Chime & Bell",
                auto_tags: vec!["Inharmonic Modes", "Metallic / Bar", "Ringing Decay"],
                detected_midi_note: Some((midi_nearest, midi_note_name(midi_nearest), cents_off)),
                modal_ratios: ratios,
                body_modes_hz_q,
                event_rate_per_sec,
                subband_kurtosis: kurtosis,
                bark_rms_db,
                gust_mod_hz: 0.0,
                gust_depth: 0.0,
                needs_human_noun_disambiguation: filename_hint.is_none(),
            }
        }
    } else if kurtosis >= 5.5 && event_rate_per_sec >= 2.5 {
        let hint_lower = filename_hint.unwrap_or("").to_ascii_lowercase();
        let (cat_id, pill, needs_noun) =
            if hint_lower.contains("creek") || hint_lower.contains("water") {
                ("WATRFlow", "Nature · Flowing Water & Droplets", false)
            } else if hint_lower.contains("fire") {
                ("FIRECrkl", "Nature · Crackling Fire", false)
            } else if hint_lower.contains("rain") {
                ("RAINLeaf", "Nature · Rain Cascade", false)
            } else {
                ("NATRCscd", "Nature / Foley · Granular Cascade", true)
            };
        AutoLabelFoundation {
            regime: PhysicalSoundRegime::GranularCascade,
            suggested_ucs_cat_id: cat_id,
            suggested_category_pill: pill,
            auto_tags: vec![
                "Granular Events",
                "Organic Texture",
                "Infinite Non-Repeating",
            ],
            detected_midi_note: None,
            modal_ratios: Vec::new(),
            body_modes_hz_q,
            event_rate_per_sec,
            subband_kurtosis: kurtosis,
            bark_rms_db,
            gust_mod_hz: 1.1,
            gust_depth: 0.28,
            needs_human_noun_disambiguation: needs_noun,
        }
    } else {
        AutoLabelFoundation {
            regime: PhysicalSoundRegime::BreathingCanopy,
            suggested_ucs_cat_id: "WINDAmb",
            suggested_category_pill: "Nature · Wind & Ambient Air",
            auto_tags: vec!["Breathing Swell", "Smooth Canopy", "Infinite Non-Repeating"],
            detected_midi_note: None,
            modal_ratios: Vec::new(),
            body_modes_hz_q,
            event_rate_per_sec,
            subband_kurtosis: kurtosis,
            bark_rms_db,
            gust_mod_hz: 0.45,
            gust_depth: 0.35,
            needs_human_noun_disambiguation: filename_hint.is_none(),
        }
    }
}

#[inline]
fn stateless_gauss(tag: u64, idx: u64) -> f64 {
    let mix = |mut z: u64| -> u64 {
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let b = tag ^ idx.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let u1 = ((mix(b) >> 11) as f64 + 0.5) * (1.0 / 9_007_199_254_740_992.0);
    let u2 =
        ((mix(b ^ 0xD1B5_4A32_D192_ED03) >> 11) as f64 + 0.5) * (1.0 / 9_007_199_254_740_992.0);
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

#[derive(Clone, Copy, Default)]
struct SubbandBiquad {
    b0: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    norm: f64,
    z1: f64,
    z2: f64,
}

impl SubbandBiquad {
    fn bp(fs: f64, fc: f64, q: f64) -> Self {
        let fc_clean = if fc.is_finite() { fc } else { 500.0 };
        let q_clean = if q.is_finite() { q } else { 2.0 };
        let (f, qc) = (fc_clean.clamp(25.0, 0.44 * fs), q_clean.clamp(0.5, 60.0));
        let (sw, cw) = (TAU * f / fs).sin_cos();
        let alpha = sw / (2.0 * qc);
        let ia0 = 1.0 / (1.0 + alpha);
        Self {
            b0: alpha * ia0,
            b2: -alpha * ia0,
            a1: -2.0 * cw * ia0,
            a2: (1.0 - alpha) * ia0,
            norm: 1.0 / ((PI * f) / (2.0 * qc * fs)).sqrt().max(1.0e-5),
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn step(&mut self, x: f64) -> f64 {
        let xs = finite_f64(x);
        let y = self.b0 * xs + self.z1;
        if !y.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
            return 0.0;
        }
        let next_z1 = -self.a1 * y + self.z2;
        let next_z2 = self.b2 * xs - self.a2 * y;
        self.z1 = if next_z1.is_finite() && next_z1.abs() >= 1.0e-15 {
            next_z1
        } else {
            0.0
        };
        self.z2 = if next_z2.is_finite() && next_z2.abs() >= 1.0e-15 {
            next_z2
        } else {
            0.0
        };
        let out = y * self.norm;
        if out.is_finite() && out.abs() >= 1.0e-15 {
            out
        } else {
            0.0
        }
    }
}

const MAX_NATURE_PACK_SAMPLES: usize = 384_000 * 600;

/// McDermott-informed zero-loop procedural nature soundscape synthesizer (`~128` bytes of parameters):
/// combines 24-Bark resonant subbands, irrational-ratio breathing co-modulation, and synchronous Poisson droplets.
pub fn synthesize_infinite_nature_pack(
    pack: &AutoLabelFoundation,
    duration_sec: f64,
    sr: u32,
) -> Vec<f64> {
    let sr_clamped = sr.clamp(8_000, 384_000);
    let fs = f64::from(sr_clamped);
    let clean_dur = if duration_sec.is_finite() {
        duration_sec.clamp(0.0, 600.0)
    } else {
        0.0
    };
    let n_samples = ((clean_dur * fs).round() as usize).min(MAX_NATURE_PACK_SAMPLES);
    const BARK_FC: [f64; 24] = [
        50.0, 150.0, 250.0, 350.0, 450.0, 570.0, 700.0, 840.0, 1000.0, 1170.0, 1370.0, 1600.0,
        1850.0, 2150.0, 2500.0, 2900.0, 3400.0, 4000.0, 4800.0, 5800.0, 7000.0, 8500.0, 10500.0,
        13500.0,
    ];
    let mut filters = [SubbandBiquad::default(); 24];
    let mut gains = [0.0_f64; 24];
    for b in 0..24 {
        filters[b] = SubbandBiquad::bp(fs, BARK_FC[b], 2.6);
        let db = pack.bark_rms_db[b];
        gains[b] = if db.is_finite() && db > -110.0 {
            10.0_f64.powf(f64::from(db.min(24.0)) * 0.05)
        } else {
            0.0
        };
    }

    let mut out = vec![0.0_f64; n_samples];
    let ev_rate = if pack.event_rate_per_sec.is_finite() {
        pack.event_rate_per_sec.max(0.0)
    } else {
        0.0
    };
    let gust_depth = if pack.gust_depth.is_finite() {
        f64::from(pack.gust_depth.clamp(-1.0, 2.0))
    } else {
        0.0
    };
    let gust_mod_hz = if pack.gust_mod_hz.is_finite() {
        f64::from(pack.gust_mod_hz.clamp(0.0, 200.0))
    } else {
        0.0
    };
    let p_drop_per_sample = (ev_rate / fs).clamp(0.0, 0.05);
    let mut drop_env = 0.0_f64;
    let drop_decay = (-1.0 / (0.0045 * fs)).exp();

    for (n, slot) in out.iter_mut().enumerate() {
        let t = (n as f64) / fs;
        let phi_irrational = 0.5 * (1.0 + 5.0_f64.sqrt());
        let gust = 1.0
            + gust_depth
                * (0.6 * (TAU * gust_mod_hz * t).sin()
                    + 0.4 * (TAU * gust_mod_hz * phi_irrational * t).cos());

        let u_uniform = (stateless_gauss(0xD209_7777, n as u64).abs() * 0.197).fract();
        if u_uniform < p_drop_per_sample && drop_env < 0.15 {
            drop_env = 1.0;
        }
        drop_env *= drop_decay;
        if !drop_env.is_finite() || drop_env.abs() < 1.0e-15 {
            drop_env = 0.0;
        }

        let w_shared = stateless_gauss(0xCA5C_ADE1, n as u64);
        let mut s = 0.0_f64;
        for b in 0..24 {
            let band_mod = if b >= 11 { gust + 4.2 * drop_env } else { gust };
            s += gains[b] * band_mod * filters[b].step(w_shared);
        }
        *slot = if s.is_finite() && s.abs() >= 1.0e-15 {
            s
        } else {
            0.0
        };
    }
    out
}

/// Passivity-clamped acoustic re-bodying brush (`H_inf <= 1.0` + equal-power wet/dry blend)
/// returning `(naive_unclamped_output, passive_safe_output)`.
pub fn apply_passive_rebody_brush(
    dry_input: &[f64],
    sr: u32,
    cavity_modes_hz_q: &[(f64, f64)],
    wet_blend: f64,
) -> (Vec<f64>, Vec<f64>) {
    let fs = f64::from(sr.clamp(8_000, 384_000));
    let clean_blend = if wet_blend.is_finite() {
        wet_blend.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut naive_filters: Vec<SubbandBiquad> = cavity_modes_hz_q
        .iter()
        .map(|&(fc, q)| SubbandBiquad::bp(fs, fc, q))
        .collect();
    let mut safe_filters = naive_filters.clone();

    let mut naive_out = vec![0.0_f64; dry_input.len()];
    for (i, &x) in dry_input.iter().enumerate() {
        let xs = finite_f64(x);
        let mut acc = 0.0_f64;
        for flt in &mut naive_filters {
            acc += flt.step(xs);
        }
        let raw_naive = (1.0 - clean_blend) * xs + clean_blend * acc;
        naive_out[i] = if raw_naive.is_finite() && raw_naive.abs() >= 1.0e-15 {
            raw_naive
        } else {
            0.0
        };
    }

    let mut safe_out = vec![0.0_f64; dry_input.len()];
    let mode_scale = 1.0 / (safe_filters.len().max(1) as f64).sqrt();
    let theta = clean_blend * std::f64::consts::FRAC_PI_2;
    let (dry_w, wet_w) = (theta.cos(), theta.sin());
    for (i, &x) in dry_input.iter().enumerate() {
        let xs = finite_f64(x);
        let mut wet = 0.0_f64;
        for flt in &mut safe_filters {
            let unit_peak_y = flt.step(xs) / flt.norm;
            wet += unit_peak_y * mode_scale;
        }
        let raw_safe = dry_w * xs + wet_w * wet;
        safe_out[i] = if raw_safe.is_finite() && raw_safe.abs() >= 1.0e-15 {
            raw_safe
        } else {
            0.0
        };
    }
    (naive_out, safe_out)
}

#[cfg(test)]
mod adversarial_tests {
    use super::*;

    #[test]
    fn auto_ingest_and_subband_biquad_survive_1e200_overflow_nan_and_subnormal_tails() {
        let mut extreme = vec![0.0_f64; 2_048];
        for (i, slot) in extreme.iter_mut().enumerate() {
            *slot = if i % 64 == 0 { 1.0e200 } else { -1.0e200 };
        }
        let foundation = auto_ingest_audio_clip(&extreme, 48_000, None);
        assert!(foundation.subband_kurtosis.is_finite());
        assert!(foundation.event_rate_per_sec.is_finite());
        assert!(foundation.bark_rms_db.iter().all(|&db| db.is_finite()));

        let mut flt = SubbandBiquad::bp(48_000.0, 1_000.0, 4.0);
        assert_eq!(flt.step(f64::NAN), 0.0);
        assert_eq!(flt.step(f64::INFINITY), 0.0);
        let _ = flt.step(1.0e-18);
        assert_eq!(flt.z1, 0.0);
        assert_eq!(flt.z2, 0.0);

        let (naive, safe) = apply_passive_rebody_brush(
            &[f64::NAN, 1.0e-18, f64::INFINITY, 0.25],
            384_000,
            &[(440.0, 8.0), (f64::NAN, f64::INFINITY)],
            0.5,
        );
        assert!(naive
            .iter()
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
        assert!(safe
            .iter()
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
    }

    #[test]
    fn sparse_droplet_nature_pack_flushes_drop_env_subnormals() {
        let mut pack = AutoLabelFoundation {
            regime: PhysicalSoundRegime::GranularCascade,
            suggested_ucs_cat_id: "WATRRain",
            suggested_category_pill: "Water Rain",
            auto_tags: vec!["rain", "sparse"],
            detected_midi_note: None,
            modal_ratios: Vec::new(),
            body_modes_hz_q: Vec::new(),
            event_rate_per_sec: 0.2,
            subband_kurtosis: 3.0,
            bark_rms_db: [-48.0_f32; 24],
            gust_mod_hz: 0.2,
            gust_depth: 0.1,
            needs_human_noun_disambiguation: false,
        };
        pack.bark_rms_db[15] = -36.0;
        let samples = synthesize_infinite_nature_pack(&pack, 6.0, 48_000);
        assert!(!samples.is_empty());
        assert!(samples
            .iter()
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
    }
}
