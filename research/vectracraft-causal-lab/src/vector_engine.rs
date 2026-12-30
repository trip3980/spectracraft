//! Vector Engine: Wild-Audio Mains-Comb Pre-Cleaning, Constructive Full-Range
//! Vector Re-Bodying, Organic Tail Extrapolation, and Diffusive Mid/Side Early Air.
//!
//! Literature validation & mathematical foundations:
//! `docs/bible/02_VECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` Sections 13–16 (Laws 18–24).
//!
//! Enforces:
//! 1. Law 24.1: Faraday Mains-Transformer Odd/Even Comb & Sub-Fundamental Pre-Cleaner.
//! 2. Law 24.4: Strict Anti-Noise Prohibition in Soloable Vector Layers.
//! 3. Laws 19 & 23: Constructive Full-Range Self-Sufficient First-Order Vector Layer.
//! 4. Kendall & Gerzon (1992/1995): 4-Stage Diffusive All-Pass Orthogonal Mid/Side Stereo Air.
//! 5. Laws 18 & 24.2–24.3: Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolator.
//! 6. Section 16.1: Seven Mandatory `audit-vector-layer` Inequalities (Gates 1–7).
//!
//! Zero `.unwrap()` / `.expect()`, zero `unsafe`, zero non-test `panic!`.

use std::f64::consts::PI;

use crate::study8::{
    anti_mud_upward_masking_ceiling, freq_to_bark_idx, occupied_articulation_bands, N_BARK,
};

/// Grid frequencies supported for mains transformer saturation comb detection.
pub const GRID_FREQ_50_HZ: f64 = 50.0;
pub const GRID_FREQ_60_HZ: f64 = 60.0;

/// Number of transformer odd/even saturation harmonics to pre-clean (`k = 1..7`).
pub const N_MAINS_HARMONICS: usize = 7;

/// Minimum note fundamental ratio below which a grid harmonic is sub-fundamental (`0.78 * f0`).
pub const SUB_F0_NOTCH_SAFETY_RATIO: f64 = 0.78;

/// Minimum pitch safety distance (`+/- 6%`) to avoid notching active musical harmonics.
pub const PITCH_SAFETY_BAND_RATIO: f64 = 0.06;

/// High-pass cutoff ratio relative to lowest detected musical fundamental (`0.74 * f0_min`).
pub const SUB_F0_HP_CUTOFF_RATIO: f64 = 0.74;

/// Boxiness relief center frequency (`Hz`) and per-pass attenuation factor (`~ -1.6 dB` total).
pub const BOXINESS_CENTER_HZ: f64 = 475.0;
pub const BOXINESS_NOMINAL_ATTEN: f64 = 0.18;

/// First-order shelf cutoff frequencies (`Hz`, Sec. 14.2).
pub const WARM_BODY_CUTOFF_HZ: f64 = 520.0;
pub const PRESENCE_CUTOFF_HZ: f64 = 1950.0;
pub const SILK_LOW_HZ: f64 = 4800.0;
pub const SILK_HIGH_HZ: f64 = 11500.0;

/// Kendall/Gerzon 4-stage Schroeder/Gerzon all-pass sample delay line lengths at `44.1 kHz`.
pub const ALLPASS_DELAYS: [usize; 4] = [113, 179, 251, 347];

/// Kendall/Gerzon all-pass feedback/feedforward coefficients (`|g| <= 0.55`).
pub const ALLPASS_FEEDBACK: [f64; 4] = [0.52, -0.49, 0.51, -0.48];

/// Prime-spaced early room delay taps (`seconds`, Sec. 14.3).
pub const EARLY_ROOM_TAPS_S: [f64; 3] = [0.0113, 0.0179, 0.0263];

/// Alternating early room tap polarities.
pub const EARLY_ROOM_TAP_GAINS: [f64; 3] = [0.58, -0.46, 0.32];

/// Side excitation high-pass frequency (`Hz`).
pub const SIDE_HP_CUTOFF_HZ: f64 = 340.0;

/// Number of captured tail harmonics in pre-knee organic extrapolation (`m = 1..6`).
pub const N_TAIL_HARMONICS: usize = 6;

/// Minimum natural string overtone floor ratios `rho_{m,min}` relative to `|Z_1|` (Sec. 15.2).
pub const MIN_TAIL_OVERTONE_RATIOS: [f64; N_TAIL_HARMONICS] = [1.0, 0.24, 0.14, 0.08, 0.05, 0.03];

/// Pre-knee lookback duration ahead of noise-gate knee (`seconds`).
pub const PRE_KNEE_LOOKBACK_S: f64 = 0.280;

/// Crossfade raised-cosine window duration (`seconds`).
pub const CROSSFADE_WINDOW_S: f64 = 0.110;

/// Natural downward wire-tension pitch relaxation maximum depth (`cents`, Sec. 15.2).
pub const NATURAL_PITCH_RELAX_CENTS: f64 = 4.5;

/// Bridge dual-polarization frequency split (`cents`, Weinreich 1977).
pub const BRIDGE_POLARIZATION_SPLIT_CENTS: f64 = 0.60;

/// Primary (`A`) and secondary (`B`) bridge polarization weights.
pub const BRIDGE_POL_WEIGHT_A: f64 = 0.75;
pub const BRIDGE_POL_WEIGHT_B: f64 = 0.25;

/// Biquad notch filter state for mains comb pre-cleaning.
#[derive(Clone, Copy, Debug)]
pub struct NotchFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl NotchFilter {
    /// Design a 2nd-order IIR notch filter at target frequency with quality factor `Q`.
    pub fn new(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        if !sample_rate.is_finite()
            || sample_rate <= 0.0
            || !freq_hz.is_finite()
            || freq_hz <= 0.0
            || freq_hz >= sample_rate * 0.5
            || !q.is_finite()
            || q <= 0.0
        {
            return Self::bypass();
        }
        let safe_q = q.clamp(0.1, 1000.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let alpha = (w0.sin() * 0.5) / safe_q;
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        if !a0.is_finite() || a0.abs() < 1.0e-12 {
            return Self::bypass();
        }
        Self {
            b0: 1.0 / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: 1.0 / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    /// Bypass filter returning unaltered input.
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    /// Clear internal delay state before forward or backward zero-phase pass.
    #[inline]
    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    /// Process a single audio sample through the notch filter.
    #[inline]
    pub fn step(&mut self, x: f64) -> f64 {
        if !x.is_finite() {
            return 0.0;
        }
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        let safe_y = if y.is_finite() { y } else { 0.0 };
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = safe_y;
        safe_y
    }
}

/// 4th-order zero-phase Butterworth high-pass filter for sub-fundamental cleanup.
#[derive(Clone, Debug)]
pub struct ButterworthHp4 {
    n1_b0: f64,
    n1_b1: f64,
    n1_b2: f64,
    n1_a1: f64,
    n1_a2: f64,
    n2_b0: f64,
    n2_b1: f64,
    n2_b2: f64,
    n2_a1: f64,
    n2_a2: f64,
}

impl ButterworthHp4 {
    /// Construct a 4th-order Butterworth high-pass filter from 2 cascaded biquad sections.
    pub fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        if !sample_rate.is_finite()
            || sample_rate <= 0.0
            || !cutoff_hz.is_finite()
            || cutoff_hz <= 0.0
            || cutoff_hz >= sample_rate * 0.49
        {
            return Self {
                n1_b0: 1.0,
                n1_b1: 0.0,
                n1_b2: 0.0,
                n1_a1: 0.0,
                n1_a2: 0.0,
                n2_b0: 1.0,
                n2_b1: 0.0,
                n2_b2: 0.0,
                n2_a1: 0.0,
                n2_a2: 0.0,
            };
        }
        // Section Q factors for Butterworth 4th-order: Q1 = 0.5411961, Q2 = 1.3065630
        let (n1_b0, n1_b1, n1_b2, n1_a1, n1_a2) =
            Self::calc_hp_biquad(cutoff_hz, 0.541_196_1, sample_rate);
        let (n2_b0, n2_b1, n2_b2, n2_a1, n2_a2) =
            Self::calc_hp_biquad(cutoff_hz, 1.306_563_0, sample_rate);

        Self {
            n1_b0,
            n1_b1,
            n1_b2,
            n1_a1,
            n1_a2,
            n2_b0,
            n2_b1,
            n2_b2,
            n2_a1,
            n2_a2,
        }
    }

    fn calc_hp_biquad(f: f64, q: f64, fs: f64) -> (f64, f64, f64, f64, f64) {
        let w0 = 2.0 * PI * f / fs;
        let alpha = (w0.sin() * 0.5) / q;
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        if a0.abs() < 1.0e-12 {
            return (1.0, 0.0, 0.0, 0.0, 0.0);
        }
        let b0 = ((1.0 + cos_w0) * 0.5) / a0;
        let b1 = -(1.0 + cos_w0) / a0;
        let b2 = ((1.0 + cos_w0) * 0.5) / a0;
        let a1 = (-2.0 * cos_w0) / a0;
        let a2 = (1.0 - alpha) / a0;
        (b0, b1, b2, a1, a2)
    }

    /// Process a slice of samples forwards and backwards (zero-phase filtering).
    pub fn process_zero_phase(&self, input: &[f64]) -> Vec<f64> {
        let n = input.len();
        if n == 0 {
            return Vec::new();
        }
        let mut forward = vec![0.0; n];
        let mut s1_x1 = 0.0;
        let mut s1_x2 = 0.0;
        let mut s1_y1 = 0.0;
        let mut s1_y2 = 0.0;
        let mut s2_x1 = 0.0;
        let mut s2_x2 = 0.0;
        let mut s2_y1 = 0.0;
        let mut s2_y2 = 0.0;

        for i in 0..n {
            let x = if input[i].is_finite() { input[i] } else { 0.0 };
            let y1 = self.n1_b0 * x + self.n1_b1 * s1_x1 + self.n1_b2 * s1_x2
                - self.n1_a1 * s1_y1
                - self.n1_a2 * s1_y2;
            let safe_y1 = if y1.is_finite() { y1 } else { 0.0 };
            s1_x2 = s1_x1;
            s1_x1 = x;
            s1_y2 = s1_y1;
            s1_y1 = safe_y1;

            let y2 = self.n2_b0 * safe_y1 + self.n2_b1 * s2_x1 + self.n2_b2 * s2_x2
                - self.n2_a1 * s2_y1
                - self.n2_a2 * s2_y2;
            let safe_y2 = if y2.is_finite() { y2 } else { 0.0 };
            s2_x2 = s2_x1;
            s2_x1 = safe_y1;
            s2_y2 = s2_y1;
            s2_y1 = safe_y2;
            forward[i] = safe_y2;
        }

        let mut backward = vec![0.0; n];
        s1_x1 = 0.0;
        s1_x2 = 0.0;
        s1_y1 = 0.0;
        s1_y2 = 0.0;
        s2_x1 = 0.0;
        s2_x2 = 0.0;
        s2_y1 = 0.0;
        s2_y2 = 0.0;

        for i in (0..n).rev() {
            let x = forward[i];
            let y1 = self.n1_b0 * x + self.n1_b1 * s1_x1 + self.n1_b2 * s1_x2
                - self.n1_a1 * s1_y1
                - self.n1_a2 * s1_y2;
            let safe_y1 = if y1.is_finite() { y1 } else { 0.0 };
            s1_x2 = s1_x1;
            s1_x1 = x;
            s1_y2 = s1_y1;
            s1_y1 = safe_y1;

            let y2 = self.n2_b0 * safe_y1 + self.n2_b1 * s2_x1 + self.n2_b2 * s2_x2
                - self.n2_a1 * s2_y1
                - self.n2_a2 * s2_y2;
            let safe_y2 = if y2.is_finite() { y2 } else { 0.0 };
            s2_x2 = s2_x1;
            s2_x1 = safe_y1;
            s2_y2 = s2_y1;
            s2_y1 = safe_y2;
            backward[i] = safe_y2;
        }

        backward
    }
}

/// Auto-detect mains power-grid fundamental (`50.0` vs `60.0` Hz, Law 24.1) from the
/// quietest/tail segment of `x_raw` using `k = 1` and Faraday `k = 3` saturation lines.
pub fn detect_mains_grid_hz(x_raw: &[f64], sample_rate: f64) -> f64 {
    if x_raw.len() < 256 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return GRID_FREQ_60_HZ;
    }
    let tail_start = if x_raw.len() >= 4096 {
        (x_raw.len() * 2) / 3
    } else {
        0
    };
    let seg = &x_raw[tail_start..];
    let p50 =
        single_freq_power(seg, 50.0, sample_rate) + single_freq_power(seg, 150.0, sample_rate);
    let p60 =
        single_freq_power(seg, 60.0, sample_rate) + single_freq_power(seg, 180.0, sample_rate);
    if p50 > p60 * 1.05 {
        GRID_FREQ_50_HZ
    } else {
        GRID_FREQ_60_HZ
    }
}

/// Clean Stage A: Faraday Mains-Transformer Pre-Cleaner and Base-Path Reliever
/// (`BaseCleanHealMask`, Law 24.1, Sec. 14.1).
#[derive(Clone, Debug)]
pub struct BaseCleanHealMask {
    pub detected_grid_hz: f64,
    pub sample_rate: f64,
    notches: Vec<NotchFilter>,
    sub_f0_filter: ButterworthHp4,
}

impl BaseCleanHealMask {
    /// Construct full odd/even comb notches for `50` or `60 Hz` while protecting musical harmonics.
    pub fn new(detected_grid_hz: f64, f0_min: f64, sample_rate: f64) -> Self {
        let grid = if detected_grid_hz.is_finite()
            && (detected_grid_hz - 50.0).abs() < (detected_grid_hz - 60.0).abs()
        {
            GRID_FREQ_50_HZ
        } else {
            GRID_FREQ_60_HZ
        };
        let safe_fs = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_f0 = if f0_min.is_finite() && f0_min > 0.0 {
            f0_min.clamp(20.0, 2_000.0)
        } else {
            80.0
        };
        let mut notches = Vec::with_capacity(N_MAINS_HARMONICS);
        for k in 1..=N_MAINS_HARMONICS {
            let harm_freq = (k as f64) * grid;
            let mut collides_with_note = false;
            for m in 1..=10 {
                let note_harm = (m as f64) * safe_f0;
                if (harm_freq - note_harm).abs() / note_harm < PITCH_SAFETY_BAND_RATIO {
                    collides_with_note = true;
                    break;
                }
            }
            if collides_with_note {
                notches.push(NotchFilter::bypass());
                continue;
            }
            let q = if k == 3 { 20.0 } else { 35.0 };
            notches.push(NotchFilter::new(harm_freq, q, safe_fs));
        }

        let hp_hi = (0.45 * safe_fs).max(25.0);
        let hp_cutoff = (safe_f0 * SUB_F0_HP_CUTOFF_RATIO).clamp(25.0, hp_hi);
        let sub_f0_filter = ButterworthHp4::new(hp_cutoff, safe_fs);

        Self {
            detected_grid_hz: grid,
            sample_rate: safe_fs,
            notches,
            sub_f0_filter,
        }
    }

    /// Auto-detect `50 Hz` vs `60 Hz` mains comb from `x_raw` and construct cleaner,
    /// protecting any decaying/dispersive musical string line (`KINGPIN-03`, e.g. `82.41 Hz` low-`E2`).
    pub fn from_auto_grid(x_raw: &[f64], f0_min: f64, sample_rate: f64) -> Self {
        let grid = detect_mains_grid_hz(x_raw, sample_rate);
        let mut mask = Self::new(grid, f0_min, sample_rate);
        for (idx, notch) in mask.notches.iter_mut().enumerate() {
            let fh = ((idx + 1) as f64) * mask.detected_grid_hz;
            if classify_low_freq_line_from_pcm(x_raw, fh, sample_rate)
                == LowFreqLineVerdict::MusicalStringFundamental
            {
                *notch = NotchFilter::bypass();
            }
        }
        mask
    }

    /// Process raw track `x_raw[n]` into `x_open[n]` via zero-phase mains-comb notch,
    /// zero-phase 4th-order sub-`f0` high-pass, and zero-phase `380–570 Hz` boxiness relief.
    pub fn process_clean(&mut self, x_raw: &[f64]) -> Vec<f64> {
        let n = x_raw.len();
        if n == 0 {
            return Vec::new();
        }
        let mut comb_filtered: Vec<f64> = x_raw
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
        let mut fwd = vec![0.0; n];
        for notch in &mut self.notches {
            notch.reset();
            for i in 0..n {
                fwd[i] = notch.step(comb_filtered[i]);
            }
            notch.reset();
            for i in (0..n).rev() {
                comb_filtered[i] = notch.step(fwd[i]);
            }
        }

        // Step 2: Zero-phase 4th-order sub-f0 high-pass filter
        let sub_cleaned = self.sub_f0_filter.process_zero_phase(&comb_filtered);

        // Step 3: Zero-phase forward-backward anti-boxiness relief centered at 475 Hz (Sec. 14.1)
        let half_atten = 0.5 * BOXINESS_NOMINAL_ATTEN;
        let mut box_filter = NotchFilter::new(BOXINESS_CENTER_HZ, 1.4, self.sample_rate);
        for i in 0..n {
            let notched = box_filter.step(sub_cleaned[i]);
            fwd[i] = sub_cleaned[i] - half_atten * (sub_cleaned[i] - notched);
        }
        box_filter.reset();
        let mut x_open = vec![0.0; n];
        for i in (0..n).rev() {
            let notched = box_filter.step(fwd[i]);
            x_open[i] = fwd[i] - half_atten * (fwd[i] - notched);
        }

        x_open
    }
}

/// Zero-phase forward-backward 1st-order low-pass shelf (`Q <= 0.707`, zero phase shift).
fn zero_phase_lp1(sig: &[f64], cutoff_hz: f64, fs: f64) -> Vec<f64> {
    let n = sig.len();
    if n == 0 || !fs.is_finite() || fs <= 0.0 {
        return Vec::new();
    }
    let hi = (fs * 0.45).max(1.0e-6);
    let lo = 10.0_f64.min(hi);
    let fc = if cutoff_hz.is_finite() {
        cutoff_hz.clamp(lo, hi)
    } else {
        lo
    };
    let a = 1.0 - (-2.0 * PI * fc / fs).exp();
    let mut fwd = vec![0.0; n];
    let mut st = if sig[0].is_finite() { sig[0] } else { 0.0 };
    for i in 0..n {
        let x = if sig[i].is_finite() { sig[i] } else { 0.0 };
        st += a * (x - st);
        fwd[i] = st;
    }
    let mut out = vec![0.0; n];
    st = fwd[n - 1];
    for i in (0..n).rev() {
        st += a * (fwd[i] - st);
        out[i] = st;
    }
    out
}

/// Zero-phase forward-backward 1st-order high-pass shelf (`Q <= 0.707`, zero phase shift).
fn zero_phase_hp1(sig: &[f64], cutoff_hz: f64, fs: f64) -> Vec<f64> {
    let lp = zero_phase_lp1(sig, cutoff_hz, fs);
    let mut out = Vec::with_capacity(sig.len());
    for (&x, &l) in sig.iter().zip(lp.iter()) {
        let xs = if x.is_finite() { x } else { 0.0 };
        out.push(xs - l);
    }
    out
}

/// Constructive Full-Range First-Order Vector Layer (Section 14.2, Laws 19, 23 & 24.4).
#[derive(Clone, Debug)]
pub struct VectorSonorityLayer {
    pub sample_rate: f64,
    pub w_body: f64,
    pub w_dir: f64,
    pub w_pres: f64,
    pub w_silk: f64,
    /// Law 16 Occupied-Bark upward-masking corridor scalar `gamma_corridor in (0, 1]`.
    pub corridor_gain: f64,
}

impl VectorSonorityLayer {
    /// Construct default full-range vector sonority layer parameters.
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            w_body: 0.65,
            w_dir: 0.28,
            w_pres: 0.26,
            w_silk: 0.10,
            corridor_gain: 1.0,
        }
    }

    /// Constrain warm-body gain via the Law 16 24-Bark upward-masking corridor ceiling.
    pub fn with_bark_corridor(mut self, bark_power_lin: &[f64]) -> Self {
        if bark_power_lin.len() >= N_BARK {
            let occ = occupied_articulation_bands(bark_power_lin);
            let z_body = freq_to_bark_idx(320.0);
            let ceil_p = anti_mud_upward_masking_ceiling(z_body, &occ, bark_power_lin);
            let body_p = bark_power_lin[z_body].max(1.0e-12);
            let ratio = (ceil_p / body_p).sqrt();
            self.corridor_gain = if ratio.is_finite() {
                ratio.clamp(0.25, 1.0)
            } else {
                1.0
            };
        }
        self
    }

    #[inline]
    fn lp1_coeff(cutoff_hz: f64, fs: f64) -> f64 {
        let hi = (fs * 0.45).max(1.0e-6);
        let lo = 10.0_f64.min(hi);
        let fc = if cutoff_hz.is_finite() {
            cutoff_hz.clamp(lo, hi)
        } else {
            lo
        };
        1.0 - (-2.0 * PI * fc / fs).exp()
    }

    /// Process healed base track `x_healed[n]` into constructive full-range vector layer
    /// `v_mid[n]`. Strictly zero-phase 1st-order shelves (`Q <= 0.707`), zero anti-noise
    /// (`x_healed - x_raw` prohibited by Law 24.4), ensuring `corr(x_healed, v_mid) >= 0.95`.
    pub fn process_v_mid(&self, x_healed: &[f64]) -> Vec<f64> {
        let n = x_healed.len();
        if n == 0 || !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return Vec::new();
        }
        let fs = self.sample_rate.clamp(1.0, 384_000.0);
        let clean_in: Vec<f64> = x_healed
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();

        // Scale-normalize extreme amplitudes before squaring so rolling energy never overflows to Inf - Inf = NaN
        let peak = clean_in.iter().fold(0.0_f64, |acc, &v| acc.max(v.abs()));
        let norm_scale = if peak.is_finite() && peak > 1.0e6 {
            peak
        } else {
            1.0
        };
        let inv_scale = 1.0 / norm_scale;

        // Short-term (12 ms) and long-term (96 ms) energy tracking for delayed bloom
        let win_12ms = ((0.012 * fs) as usize).max(4);
        let win_96ms = ((0.096 * fs) as usize).max(16);

        let mut p_12ms = vec![0.0; n];
        let mut p_96ms = vec![0.0; n];
        let mut sum_12 = 0.0;
        let mut sum_96 = 0.0;
        let mut total_sq_norm = 0.0;

        for i in 0..n {
            let s_cur = clean_in[i] * inv_scale;
            let sq = s_cur * s_cur;
            total_sq_norm += sq;
            sum_12 += sq;
            if i >= win_12ms {
                let s_old = clean_in[i - win_12ms] * inv_scale;
                sum_12 -= s_old * s_old;
            }
            p_12ms[i] = (sum_12 / (win_12ms as f64)).max(0.0);

            sum_96 += sq;
            if i >= win_96ms {
                let s_old = clean_in[i - win_96ms] * inv_scale;
                sum_96 -= s_old * s_old;
            }
            p_96ms[i] = (sum_96 / (win_96ms as f64)).max(0.0);
        }

        let global_rms_norm = (total_sq_norm / (n as f64)).sqrt();
        let global_rms = (global_rms_norm * norm_scale).max(1.0e-8);
        let rms_denom_norm = (global_rms * inv_scale).max(1.0e-12);

        // Zero-phase 1st-order shelves (520 Hz warm body, 1950 Hz presence, 4.8-11.5 kHz silk)
        let body_lp = zero_phase_lp1(&clean_in, WARM_BODY_CUTOFF_HZ, fs);
        let pres_hp = zero_phase_hp1(&clean_in, PRESENCE_CUTOFF_HZ, fs);
        let silk_hp = zero_phase_hp1(&clean_in, SILK_LOW_HZ, fs);
        let silk_band = zero_phase_lp1(&silk_hp, SILK_HIGH_HZ, fs);

        let mut bloom_lp = 0.0;
        let a_bloom = Self::lp1_coeff(14.0, fs);
        let gamma_corr = if self.corridor_gain.is_finite() {
            self.corridor_gain.clamp(0.1, 1.0)
        } else {
            1.0
        };
        let w_body = if self.w_body.is_finite() {
            self.w_body
        } else {
            0.0
        };
        let w_dir = if self.w_dir.is_finite() {
            self.w_dir
        } else {
            0.0
        };
        let w_pres = if self.w_pres.is_finite() {
            self.w_pres
        } else {
            0.0
        };
        let w_silk = if self.w_silk.is_finite() {
            self.w_silk
        } else {
            0.0
        };
        let mut v_mid = vec![0.0; n];

        for i in 0..n {
            let x = clean_in[i];
            let crest = ((p_12ms[i] / (p_96ms[i] + 1.0e-12) - 1.35) / 2.5).clamp(0.0, 1.0);
            bloom_lp += a_bloom * (crest - bloom_lp);
            let g_bloom = 1.0 - 0.45 * bloom_lp;
            let rms_ratio = p_96ms[i].sqrt() / rms_denom_norm;
            let d_vel = rms_ratio.powf(0.28).clamp(0.75, 1.42);
            let g_silk = ((rms_ratio - 0.025) / 0.12).clamp(0.0, 1.0);
            let sb = silk_band[i];
            let silk_harm = sb + 0.15 * (1.4 * sb / global_rms).tanh() * global_rms;

            let v = gamma_corr * w_body * g_bloom * d_vel * body_lp[i]
                + w_dir * x
                + w_pres * d_vel * pres_hp[i]
                + w_silk * g_silk * silk_harm;

            v_mid[i] = if v.is_finite() { v } else { 0.0 };
        }

        v_mid
    }
}

/// Kendall/Gerzon 4-Stage Diffusive All-Pass Orthogonal Mid/Side Stereo Early Air (Sec. 14.3).
#[derive(Clone, Debug)]
pub struct KendallGerzonEarlyAir {
    pub sample_rate: f64,
    pub g_stereo: f64,
    allpass_buffers: [Vec<f64>; 4],
    allpass_ptrs: [usize; 4],
    tap_delays_samples: [usize; 3],
    tap_buffer: Vec<f64>,
    tap_ptr: usize,
    side_hp_x1: f64,
    side_hp_y1: f64,
}

impl KendallGerzonEarlyAir {
    /// Construct 4-stage Schroeder/Gerzon diffusive all-pass stereo air matrix.
    pub fn new(sample_rate: f64, g_stereo: f64) -> Self {
        let safe_fs = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_g = if g_stereo.is_finite() { g_stereo } else { 0.0 };
        let fs_scale = safe_fs / 44_100.0;
        let mut ap_bufs = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for (i, &d) in ALLPASS_DELAYS.iter().enumerate() {
            let len = ((d as f64 * fs_scale).round() as usize).max(4);
            ap_bufs[i] = vec![0.0; len];
        }

        let mut tap_samples = [0usize; 3];
        let mut max_tap = 0;
        for (i, &tap_s) in EARLY_ROOM_TAPS_S.iter().enumerate() {
            let samps = ((tap_s * safe_fs).round() as usize).max(2);
            tap_samples[i] = samps;
            if samps > max_tap {
                max_tap = samps;
            }
        }
        let tap_buf = vec![0.0; max_tap + 16];

        Self {
            sample_rate: safe_fs,
            g_stereo: safe_g,
            allpass_buffers: ap_bufs,
            allpass_ptrs: [0; 4],
            tap_delays_samples: tap_samples,
            tap_buffer: tap_buf,
            tap_ptr: 0,
            side_hp_x1: 0.0,
            side_hp_y1: 0.0,
        }
    }

    /// Process canonical Side excitation `x_healed + 0.5 * v_mid` (Sec. 14.3 Eq. 683).
    pub fn process_side_coupled(&mut self, x_healed: &[f64], v_mid: &[f64]) -> Vec<f64> {
        let n = x_healed.len().min(v_mid.len());
        let mut drive = Vec::with_capacity(n);
        for i in 0..n {
            let xh = if x_healed[i].is_finite() {
                x_healed[i]
            } else {
                0.0
            };
            let vm = if v_mid[i].is_finite() { v_mid[i] } else { 0.0 };
            drive.push(xh + 0.5 * vm);
        }
        self.process_side(&drive)
    }

    /// Process mid drive signal and synthesize decorrelated Side signal `v_side[n]`.
    pub fn process_side(&mut self, mid_input: &[f64]) -> Vec<f64> {
        let n = mid_input.len();
        if n == 0 {
            return Vec::new();
        }
        let mut v_side = vec![0.0; n];
        let hp_a = (-2.0 * PI * SIDE_HP_CUTOFF_HZ / self.sample_rate).exp();
        let tap_len = self.tap_buffer.len();

        let flush = |v: f64| {
            if v.is_finite() && v.abs() >= 1.0e-15 {
                v
            } else {
                0.0
            }
        };
        for i in 0..n {
            let x = if mid_input[i].is_finite() {
                mid_input[i].clamp(-1.0e6, 1.0e6)
            } else {
                0.0
            };
            let hp_y = flush(hp_a * (self.side_hp_y1 + x - self.side_hp_x1));
            self.side_hp_x1 = x;
            self.side_hp_y1 = hp_y;
            self.tap_buffer[self.tap_ptr] = hp_y;

            let mut tap_sum = 0.0;
            for (&gain, &delay) in EARLY_ROOM_TAP_GAINS.iter().zip(&self.tap_delays_samples) {
                let idx = if self.tap_ptr >= delay {
                    self.tap_ptr - delay
                } else {
                    self.tap_ptr + tap_len - delay
                };
                tap_sum += gain * flush(self.tap_buffer[idx]);
            }
            self.tap_ptr = (self.tap_ptr + 1) % tap_len;

            let mut ap_signal = flush(tap_sum);
            for (stage, &g) in ALLPASS_FEEDBACK.iter().enumerate() {
                let buf = &mut self.allpass_buffers[stage];
                let ptr = self.allpass_ptrs[stage];
                let delayed = flush(buf[ptr]);
                let y = flush(-g * ap_signal + delayed);
                buf[ptr] = flush(ap_signal + g * delayed);
                self.allpass_ptrs[stage] = (ptr + 1) % buf.len();
                ap_signal = y;
            }
            let gs = if self.g_stereo.is_finite() {
                self.g_stereo.clamp(-16.0, 16.0)
            } else {
                0.0
            };
            v_side[i] = flush(gs * ap_signal);
        }

        v_side
    }

    /// Construct stereo matrix: `L = x_healed + g_vec*(v_mid + v_side)`,
    /// `R = x_healed + g_vec*(v_mid - v_side)`.
    /// Guarantees `0.5 * (L + R) == x_healed + g_vec * v_mid` (zero mono comb notches).
    pub fn encode_stereo(
        &self,
        x_healed: &[f64],
        v_mid: &[f64],
        v_side: &[f64],
        g_vec: f64,
    ) -> (Vec<f64>, Vec<f64>) {
        let n = x_healed.len().min(v_mid.len()).min(v_side.len());
        let g = if g_vec.is_finite() { g_vec } else { 0.0 };
        let mut left = vec![0.0; n];
        let mut right = vec![0.0; n];

        for i in 0..n {
            let base = if x_healed[i].is_finite() {
                x_healed[i]
            } else {
                0.0
            };
            let mid = if v_mid[i].is_finite() { v_mid[i] } else { 0.0 };
            let side = if v_side[i].is_finite() {
                v_side[i]
            } else {
                0.0
            };
            let l_val = base + g * (mid + side);
            let r_val = base + g * (mid - side);
            left[i] = if l_val.is_finite() { l_val } else { 0.0 };
            right[i] = if r_val.is_finite() { r_val } else { 0.0 };
        }

        (left, right)
    }

    /// Encode stereo Mid/Side matrix and apply exact main-body (`0..body_end`) loudness
    /// matching against `x_raw` (`|Delta RMS_body| == 0.000 dB <= 0.25 dB` Gate 5), returning
    /// `(x_healed_matched, v_mid_matched, left_matched, right_matched, scale)`.
    pub fn encode_stereo_loudness_matched(
        &self,
        x_raw: &[f64],
        x_healed: &[f64],
        v_mid: &[f64],
        v_side: &[f64],
        g_vec: f64,
        body_end: usize,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, f64) {
        let (mut left, mut right) = self.encode_stereo(x_healed, v_mid, v_side, g_vec);
        let n = left.len().min(x_raw.len());
        if n == 0 {
            return (Vec::new(), Vec::new(), left, right, 1.0);
        }
        let b_len = body_end.clamp(1, n);
        let raw_e: f64 = x_raw[..b_len]
            .iter()
            .map(|&v| if v.is_finite() { v * v } else { 0.0 })
            .sum::<f64>()
            / (b_len as f64);
        let dm_e: f64 = (0..b_len)
            .map(|i| {
                let dm = 0.5 * (left[i] + right[i]);
                if dm.is_finite() {
                    dm * dm
                } else {
                    0.0
                }
            })
            .sum::<f64>()
            / (b_len as f64);
        let raw_scale =
            if dm_e.is_finite() && raw_e.is_finite() && dm_e > 1.0e-20 && raw_e > 1.0e-20 {
                (raw_e / dm_e).sqrt()
            } else {
                1.0
            };
        let scale = if raw_scale.is_finite() {
            raw_scale
        } else {
            1.0
        };
        let mut xh_out = Vec::with_capacity(n);
        let mut vm_out = Vec::with_capacity(n);
        for i in 0..n {
            left[i] *= scale;
            right[i] *= scale;
            let xh_s = if x_healed[i].is_finite() {
                x_healed[i] * scale
            } else {
                0.0
            };
            let vm_s = if v_mid[i].is_finite() {
                v_mid[i] * scale
            } else {
                0.0
            };
            xh_out.push(if xh_s.is_finite() { xh_s } else { 0.0 });
            vm_out.push(if vm_s.is_finite() { vm_s } else { 0.0 });
        }
        left.truncate(n);
        right.truncate(n);
        (xh_out, vm_out, left, right, scale)
    }
}

/// Harmonic Phasor Anchor for Organic Tail Extrapolation.
#[derive(Clone, Copy, Debug)]
pub struct HarmonicPhasorAnchor {
    pub m: usize,
    pub amplitude: f64,
    pub phase: f64,
    pub damping_alpha_a: f64,
    pub damping_alpha_b: f64,
}

/// Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolator (Laws 18 & 24.2–24.3, Sec. 15).
#[derive(Clone, Debug)]
pub struct OrganicTailExtrapolator {
    pub sample_rate: f64,
    pub f0_anchor: f64,
    pub lookback_samples: usize,
    pub crossfade_samples: usize,
    pub beta_rel: f64,
}

impl OrganicTailExtrapolator {
    /// Construct tail extrapolator with specified anchor fundamental and sample rate.
    pub fn new(f0_anchor: f64, sample_rate: f64) -> Self {
        let safe_fs = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_f0 = if f0_anchor.is_finite() && f0_anchor > 0.0 {
            f0_anchor.clamp(20.0, (0.45 * safe_fs).max(20.0))
        } else {
            110.0
        };
        let lookback = ((PRE_KNEE_LOOKBACK_S * safe_fs).round() as usize).max(32);
        let xf = ((CROSSFADE_WINDOW_S * safe_fs).round() as usize).max(16);
        Self {
            sample_rate: safe_fs,
            f0_anchor: safe_f0,
            lookback_samples: lookback,
            crossfade_samples: xf,
            beta_rel: 1.85,
        }
    }

    /// Detect abrupt noise-gate chop (`> 18 dB` drop in `< 30 ms`) and return chop index.
    pub fn detect_gate_chop(&self, signal: &[f64]) -> Option<usize> {
        let n = signal.len();
        let safe_fs = if self.sample_rate.is_finite() && self.sample_rate > 0.0 {
            self.sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let win_30ms = ((0.030 * safe_fs) as usize).max(8);
        if n < win_30ms.saturating_mul(2) {
            return None;
        }

        let mut rms_curve = Vec::with_capacity(n / win_30ms);
        for chunk in signal.chunks(win_30ms) {
            rms_curve.push(rms_db(chunk));
        }

        for i in 1..rms_curve.len() {
            let drop = rms_curve[i - 1] - rms_curve[i];
            if drop >= 18.0 && rms_curve[i - 1] > -55.0 {
                return Some(i * win_30ms);
            }
        }

        None
    }

    /// Extract complex harmonic phasors ahead of the gate knee, enforcing the natural string
    /// overtone floor `|Z_m| >= rho_{m,min} |Z_1|` locked to measured phase `theta_m` (Sec. 15.2).
    pub fn extract_anchors(&self, signal: &[f64], anchor_idx: usize) -> Vec<HarmonicPhasorAnchor> {
        let mut anchors = Vec::with_capacity(N_TAIL_HARMONICS);
        let n = signal.len();
        let safe_fs = if self.sample_rate.is_finite() && self.sample_rate > 0.0 {
            self.sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_f0 = if self.f0_anchor.is_finite() && self.f0_anchor > 0.0 {
            self.f0_anchor.clamp(20.0, (0.45 * safe_fs).max(20.0))
        } else {
            110.0
        };
        let win_size = ((0.045 * safe_fs) as usize).max(32);
        let start = anchor_idx.saturating_sub(win_size);
        let end = anchor_idx.saturating_add(win_size).min(n);
        let len = end.saturating_sub(start);
        if len == 0 {
            return anchors;
        }

        let b_stiff = 1.2e-4_f64;
        let mut fundamental_amp = 1.0e-5_f64;

        for m in 1..=N_TAIL_HARMONICS {
            let mf = m as f64;
            let psi_m = ((1.0 + b_stiff * mf * mf) / (1.0 + b_stiff)).sqrt();
            let freq = mf * psi_m * safe_f0;
            let mut sum_re = 0.0;
            let mut sum_im = 0.0;
            for (i, &sig_i) in signal.iter().enumerate().take(end).skip(start) {
                let s_clean = if sig_i.is_finite() { sig_i } else { 0.0 };
                let t_rel = ((i as isize - anchor_idx as isize) as f64) / safe_fs;
                let phase = 2.0 * PI * (freq * t_rel).fract();
                let w = 0.5 * (1.0 - (2.0 * PI * (i - start) as f64 / (len as f64)).cos());
                let val = s_clean * w;
                let (s, c) = phase.sin_cos();
                sum_re += val * c;
                sum_im -= val * s;
            }
            let raw_amp = sum_re.hypot(sum_im) / (len as f64 * 0.25).max(1.0);
            let raw_amp = if raw_amp.is_finite() { raw_amp } else { 0.0 };
            let phase = if sum_im.is_finite() && sum_re.is_finite() {
                sum_im.atan2(sum_re)
            } else {
                0.0
            };
            if m == 1 {
                fundamental_amp = raw_amp.max(1.0e-5);
            }
            let min_floor = MIN_TAIL_OVERTONE_RATIOS[m - 1] * fundamental_amp;
            let amp = raw_amp.max(min_floor);

            let alpha_base = 2.5;
            let damping_a = alpha_base * (1.0 + 0.12 * ((m - 1) as f64).powf(1.30));
            let damping_b = alpha_base * 0.88 * (1.0 + 0.15 * ((m - 1) as f64).powf(1.30));

            anchors.push(HarmonicPhasorAnchor {
                m,
                amplitude: amp,
                phase,
                damping_alpha_a: damping_a,
                damping_alpha_b: damping_b,
            });
        }

        anchors
    }

    /// Synthesize organic tail resolving smoothly below `-79 dBFS` with sample-integrated
    /// wire-tension pitch relaxation, decaying micro-vibrato, stiff-string dispersion, and
    /// dual bridge polarizations (Sec. 15.2 Eq. 704–718).
    pub fn synthesize_tail(
        &self,
        anchors: &[HarmonicPhasorAnchor],
        tail_length: usize,
    ) -> Vec<f64> {
        let mut tail = vec![0.0; tail_length];
        if tail_length == 0 || anchors.is_empty() {
            return tail;
        }
        let fs = if self.sample_rate.is_finite() && self.sample_rate > 0.0 {
            self.sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_f0 = if self.f0_anchor.is_finite() && self.f0_anchor > 0.0 {
            self.f0_anchor.clamp(20.0, (0.45 * fs).max(20.0))
        } else {
            110.0
        };
        let beta_rel = if self.beta_rel.is_finite() {
            self.beta_rel.max(0.0)
        } else {
            1.85
        };
        let c_rel = NATURAL_PITCH_RELAX_CENTS;
        let tau_rel = 0.45;
        let c_vib = 1.15;
        let tau_vib = 0.38;
        let f_vib = 5.2;
        let b_stiff = 1.2e-4_f64;

        let mut phi_a: Vec<f64> = anchors
            .iter()
            .map(|a| if a.phase.is_finite() { a.phase } else { 0.0 })
            .collect();
        let mut phi_b: Vec<f64> = phi_a.clone();
        let psi: Vec<f64> = anchors
            .iter()
            .map(|a| {
                let mf = a.m.max(1) as f64;
                ((1.0 + b_stiff * mf * mf) / (1.0 + b_stiff)).sqrt()
            })
            .collect();

        let release_len = ((0.220 * fs).round() as usize).min(tail_length / 2);
        let settle_len = ((0.045 * fs).round() as usize).min(tail_length / 4);
        let taper_end = tail_length.saturating_sub(settle_len);
        let taper_start = taper_end.saturating_sub(release_len);

        for (i, tail_slot) in tail.iter_mut().enumerate().take(tail_length) {
            let tau = (i as f64) / fs;
            let vib = c_vib * (-tau / tau_vib).exp() * (2.0 * PI * f_vib * tau).sin();
            let delta_c_a = -c_rel * (1.0 - (-tau / tau_rel).exp()) + vib;
            let delta_c_b = delta_c_a + BRIDGE_POLARIZATION_SPLIT_CENTS;

            let freq_scale_a = (delta_c_a / 1200.0).exp2();
            let freq_scale_b = (delta_c_b / 1200.0).exp2();

            let rel_env_a = (-beta_rel * tau * tau).exp();
            let rel_env_b = (-0.85 * beta_rel * tau * tau).exp();

            let w_rel = if release_len > 8 && i >= taper_start {
                if i >= taper_end {
                    0.0
                } else {
                    let u = (i - taper_start) as f64 / (taper_end - taper_start) as f64;
                    let h = 0.5 * (1.0 + (PI * u).cos());
                    h * h
                }
            } else {
                1.0
            };

            let mut sample_val = 0.0;
            for (idx, anchor) in anchors.iter().enumerate() {
                if !anchor.amplitude.is_finite() {
                    continue;
                }
                let mf = anchor.m.max(1) as f64;
                let alpha_a = if anchor.damping_alpha_a.is_finite() {
                    anchor.damping_alpha_a.max(0.0)
                } else {
                    2.5
                };
                let alpha_b = if anchor.damping_alpha_b.is_finite() {
                    anchor.damping_alpha_b.max(0.0)
                } else {
                    2.2
                };
                let decay_a = (-alpha_a * tau).exp() * rel_env_a;
                let decay_b = (-alpha_b * tau).exp() * rel_env_b;

                let pol_a = BRIDGE_POL_WEIGHT_A * decay_a * phi_a[idx].cos();
                let pol_b = BRIDGE_POL_WEIGHT_B * decay_b * phi_b[idx].cos();
                sample_val += anchor.amplitude * (pol_a + pol_b);

                let cyc_a = (mf * psi[idx] * safe_f0 * freq_scale_a / fs).fract();
                let cyc_b = (mf * psi[idx] * safe_f0 * freq_scale_b / fs).fract();
                let dphi_a = 2.0 * PI * cyc_a;
                let dphi_b = 2.0 * PI * cyc_b;
                phi_a[idx] = (phi_a[idx] + dphi_a + PI).rem_euclid(2.0 * PI) - PI;
                phi_b[idx] = (phi_b[idx] + dphi_b + PI).rem_euclid(2.0 * PI) - PI;
            }

            let out_val = w_rel * sample_val;
            *tail_slot = if out_val.is_finite() { out_val } else { 0.0 };
        }

        tail
    }

    /// Heal truncated note by crossfading at pre-knee handover point `t_hand = t_cut - Delta_t_pre`.
    pub fn heal_truncated_note(&self, x_open: &[f64]) -> Vec<f64> {
        let mut x_healed: Vec<f64> = x_open
            .iter()
            .map(|&v| {
                if v.is_finite() {
                    v.clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                }
            })
            .collect();
        let Some(chop_idx) = self.detect_gate_chop(&x_healed) else {
            return x_healed;
        };

        let hand_idx = chop_idx.saturating_sub(self.lookback_samples);
        let anchors = self.extract_anchors(&x_healed, hand_idx);
        let tail_len = x_healed.len().saturating_sub(hand_idx);
        let synth_tail = self.synthesize_tail(&anchors, tail_len);
        let xf_len = self.crossfade_samples.min(tail_len);

        for (i, &st) in synth_tail.iter().enumerate().take(tail_len) {
            let target_idx = hand_idx + i;
            if target_idx >= x_healed.len() {
                break;
            }
            if i < xf_len {
                let w = 0.5 * (1.0 - (PI * (i as f64) / (xf_len as f64)).cos());
                x_healed[target_idx] = (1.0 - w) * x_healed[target_idx] + w * st;
            } else {
                x_healed[target_idx] = st;
            }
        }

        x_healed
    }
}

/// Synthesize a realistic deterministic dry string note (`duration_s >= 0.8 s`) with smooth
/// `20 ms` raised-cosine attack, multi-harmonic stiff-string dispersion, natural tension-sag
/// & downward wire-tension pitch relaxation, and smooth `C^3` phrase release resolving `< -95 dBFS`.
pub fn synthesize_physical_test_note(sample_rate: f64, f0_hz: f64, duration_s: f64) -> Vec<f64> {
    let fs = if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate.clamp(1.0, 384_000.0)
    } else {
        44_100.0
    };
    let f0 = if f0_hz.is_finite() && f0_hz > 20.0 {
        f0_hz.clamp(20.0, (0.45 * fs).max(20.0))
    } else {
        110.0
    };
    let dur = if duration_s.is_finite() {
        duration_s.clamp(0.5, 60.0)
    } else {
        0.5
    };
    let n = ((fs * dur).round() as usize).clamp(1, 384_000 * 60);
    let weights: [f64; 16] = [
        0.50, 0.35, 0.22, 0.14, 0.095, 0.065, 0.048, 0.036, 0.028, 0.022, 0.017, 0.014, 0.011,
        0.009, 0.007, 0.006,
    ];
    let b_stiff = 1.2e-4_f64;
    let mut phases = [0.0_f64; 16];
    let mut psi = [1.0_f64; 16];
    for (idx, p_slot) in psi.iter_mut().enumerate() {
        let mf = (idx + 1) as f64;
        *p_slot = ((1.0 + b_stiff * mf * mf) / (1.0 + b_stiff)).sqrt();
    }

    let settle_len = ((0.065 * fs).round() as usize).min(n / 5);
    let release_len = ((0.240 * fs).round() as usize).min(n / 3);
    let taper_end = n.saturating_sub(settle_len);
    let taper_start = taper_end.saturating_sub(release_len);

    let mut out = vec![0.0; n];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = (i as f64) / fs;
        let attack = 0.5 * (1.0 - (PI * (t / 0.020).min(1.0)).cos());
        let w_rel = if i >= taper_start {
            if i >= taper_end {
                0.0
            } else {
                let u = (i - taper_start) as f64 / (taper_end - taper_start) as f64;
                let h = 0.5 * (1.0 + (PI * u).cos());
                h * h
            }
        } else {
            1.0
        };

        let cents = 8.5 * (-t / 0.085).exp() - 5.2 * (1.0 - (-t / 0.70).exp())
            + 0.95 * (-t / 0.90).exp() * (2.0 * PI * 5.1 * t).sin();
        let f_inst = f0 * (cents / 1200.0).exp2();

        let mut acc = 0.0;
        for m_idx in 0..16 {
            let mf = (m_idx + 1) as f64;
            let alpha_m = 1.8 + 0.085 * (mf - 1.0).powf(1.45);
            acc += weights[m_idx] * (-alpha_m * t).exp() * phases[m_idx].sin();
            let dphi = 2.0 * PI * (mf * psi[m_idx] * f_inst / fs).fract();
            phases[m_idx] = (phases[m_idx] + dphi + PI).rem_euclid(2.0 * PI) - PI;
        }
        *slot = 0.55 * attack * w_rel * acc;
    }
    out
}

#[path = "vector_engine_gates.rs"]
mod vector_engine_gates;

pub use self::vector_engine_gates::{
    audit_seven_gates, band_energy, classify_82hz_guitar_vs_faraday_hum,
    classify_low_freq_line_from_pcm, scale_invariant_window_size, LowFreqLineVerdict,
    SevenGatesAuditReport,
};
use self::vector_engine_gates::{rms_db, single_freq_power};
