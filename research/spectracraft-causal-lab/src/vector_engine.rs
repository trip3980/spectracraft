//! Vector Engine: Wild-Audio Mains-Comb Pre-Cleaning, Constructive Full-Range
//! Vector Re-Bodying, Organic Tail Extrapolation, and Diffusive Mid/Side Early Air.
//!
//! Literature validation & mathematical foundations:
//! `docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` Sections 13–16 (Laws 18–24).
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

        for i in 0..n {
            let x = if mid_input[i].is_finite() {
                mid_input[i]
            } else {
                0.0
            };

            let hp_y = hp_a * (self.side_hp_y1 + x - self.side_hp_x1);
            self.side_hp_x1 = x;
            self.side_hp_y1 = hp_y;

            self.tap_buffer[self.tap_ptr] = hp_y;

            let mut tap_sum = 0.0;
            for r in 0..3 {
                let delay = self.tap_delays_samples[r];
                let idx = if self.tap_ptr >= delay {
                    self.tap_ptr - delay
                } else {
                    self.tap_ptr + tap_len - delay
                };
                tap_sum += EARLY_ROOM_TAP_GAINS[r] * self.tap_buffer[idx];
            }
            self.tap_ptr = (self.tap_ptr + 1) % tap_len;

            let mut ap_signal = tap_sum;
            for stage in 0..4 {
                let g = ALLPASS_FEEDBACK[stage];
                let buf = &mut self.allpass_buffers[stage];
                let ptr = self.allpass_ptrs[stage];
                let delayed = buf[ptr];
                let y = -g * ap_signal + delayed;
                buf[ptr] = ap_signal + g * delayed;
                self.allpass_ptrs[stage] = (ptr + 1) % buf.len();
                ap_signal = y;
            }

            let gs = if self.g_stereo.is_finite() {
                self.g_stereo
            } else {
                0.0
            };
            let out_s = gs * ap_signal;
            v_side[i] = if out_s.is_finite() { out_s } else { 0.0 };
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
        let mut x_healed = x_open.to_vec();
        let Some(chop_idx) = self.detect_gate_chop(x_open) else {
            return x_healed;
        };

        let hand_idx = chop_idx.saturating_sub(self.lookback_samples);
        let anchors = self.extract_anchors(x_open, hand_idx);
        let tail_len = x_open.len().saturating_sub(hand_idx);
        let synth_tail = self.synthesize_tail(&anchors, tail_len);
        let xf_len = self.crossfade_samples.min(tail_len);

        for (i, &st) in synth_tail.iter().enumerate().take(tail_len) {
            let target_idx = hand_idx + i;
            if target_idx >= x_healed.len() {
                break;
            }
            if i < xf_len {
                let w = 0.5 * (1.0 - (PI * (i as f64) / (xf_len as f64)).cos());
                x_healed[target_idx] = (1.0 - w) * x_open[target_idx] + w * st;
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

/// Verdict for each of the 7 perceptual QA gates in Section 16.1.
#[derive(Clone, Debug, PartialEq)]
pub struct SevenGatesAuditReport {
    pub gate1_tin_can_pass: bool,
    pub gate1_margin_db: f64,
    pub gate2_smooth_shelf_pass: bool,
    pub gate2_max_prominence_db: f64,
    pub gate3_mono_compatibility_pass: bool,
    pub gate3_max_downmix_error: f64,
    pub gate3_correlation: f64,
    pub gate4_click_continuity_pass: bool,
    pub gate4_max_second_diff: f64,
    pub gate4_final_tail_rms_dbfs: f64,
    pub gate5_loudness_match_pass: bool,
    pub gate5_body_delta_db: f64,
    pub gate6_mains_hum_pass: bool,
    pub gate6_max_hum_dbfs: f64,
    pub gate7_anti_sine_stream_fusion_pass: bool,
    pub gate7_overtone_ratio_db: f64,
    pub gate7_pitch_relaxation_cents: f64,
    pub all_gates_passed: bool,
}

/// Audit all 7 perceptual regression inequalities of `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`
/// Section 16.1 from real DSP measurements across `(x_raw, x_healed, left, right, v_mid)`.
pub fn audit_seven_gates(
    x_raw: &[f64],
    x_healed: &[f64],
    left: &[f64],
    right: &[f64],
    v_mid: &[f64],
    f0_hz: f64,
    sample_rate: f64,
) -> SevenGatesAuditReport {
    let n = x_raw
        .len()
        .min(x_healed.len())
        .min(left.len())
        .min(right.len())
        .min(v_mid.len());
    let has_non_finite = x_raw[..n].iter().any(|v| !v.is_finite())
        || x_healed[..n].iter().any(|v| !v.is_finite())
        || left[..n].iter().any(|v| !v.is_finite())
        || right[..n].iter().any(|v| !v.is_finite())
        || v_mid[..n].iter().any(|v| !v.is_finite());
    if n < 64 || !sample_rate.is_finite() || sample_rate <= 0.0 || has_non_finite {
        return SevenGatesAuditReport {
            gate1_tin_can_pass: false,
            gate1_margin_db: -120.0,
            gate2_smooth_shelf_pass: false,
            gate2_max_prominence_db: 99.0,
            gate3_mono_compatibility_pass: false,
            gate3_max_downmix_error: 1.0,
            gate3_correlation: 0.0,
            gate4_click_continuity_pass: false,
            gate4_max_second_diff: 1.0,
            gate4_final_tail_rms_dbfs: 0.0,
            gate5_loudness_match_pass: false,
            gate5_body_delta_db: 99.0,
            gate6_mains_hum_pass: false,
            gate6_max_hum_dbfs: 0.0,
            gate7_anti_sine_stream_fusion_pass: false,
            gate7_overtone_ratio_db: -120.0,
            gate7_pitch_relaxation_cents: 0.0,
            all_gates_passed: false,
        };
    }

    let safe_fs = sample_rate.clamp(1.0, 384_000.0);
    let safe_f0 = if f0_hz.is_finite() && f0_hz > 20.0 {
        f0_hz.clamp(20.0, (0.45 * safe_fs).max(20.0))
    } else {
        110.0
    };
    let body_end = (n / 2).max(64).min(n);
    let analysis_end = body_end.min(8192);

    let mut downmix = Vec::with_capacity(n);
    for i in 0..n {
        downmix.push(0.5 * (left[i] + right[i]));
    }

    // Gate 1: Anti-Tin-Can Full-Range Self-Sufficiency (Law 23, Sec. 25)
    // E_dB(v_mid, 200..600 Hz) - E_dB(v_mid, 1400..4500 Hz) >= -8.0 dB (when E_dB(x_healed, 200..600 Hz) > -45.0 dBFS)
    let base_low_mid_db = band_energy(&x_healed[..analysis_end], 200.0, 600.0, sample_rate);
    let e_mid_body = band_energy(&v_mid[..analysis_end], 200.0, 600.0, sample_rate);
    let e_mid_presence = band_energy(&v_mid[..analysis_end], 1400.0, 4500.0, sample_rate);
    let gate1_margin_db = e_mid_body - e_mid_presence;
    let gate1_tin_can_pass = base_low_mid_db <= -45.0 || gate1_margin_db >= -8.0;

    // Gate 2: Smooth Shelf / Anti-Resonant-Ring Gate (Law 23, Sec. 16.1)
    // Prominence of H_eff(f) = P_dB(v_mid, f) - P_dB(x_healed, f) above 1-octave trend <= 4.5 dB
    let gate2_max_prominence_db = compute_transfer_prominence_db(
        &x_healed[..analysis_end],
        &v_mid[..analysis_end],
        sample_rate,
    );
    let gate2_smooth_shelf_pass = gate2_max_prominence_db <= 4.5;

    // Gate 3: Exact Mono Downmix & Constructive Coupling Gate (Laws 19 & 24.4, Sec. 16.1)
    // max_n |0.5*(L+R) - (x_healed + g_vec * v_mid)| <= 1e-12 and corr(x_healed, v_mid) >= 0.90
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for i in 0..n {
        num += (downmix[i] - x_healed[i]) * v_mid[i];
        den += v_mid[i] * v_mid[i];
    }
    let g_vec = if den > 1.0e-18 {
        (num / den).clamp(0.0, 4.0)
    } else {
        0.0
    };
    let mut max_downmix_err = 0.0_f64;
    for i in 0..n {
        let target = x_healed[i] + g_vec * v_mid[i];
        let diff = (downmix[i] - target).abs();
        if diff > max_downmix_err {
            max_downmix_err = diff;
        }
    }
    let corr = compute_correlation(&x_healed[..n], &v_mid[..n]);
    let gate3_mono_compatibility_pass = max_downmix_err <= 1.0e-12 && corr >= 0.90;

    // Gate 4: Sample-Level Click & Silent-Tail Continuity Gate (Law 18, Sec. 16.1)
    // max |Delta^2 L| <= 1.15 * max |Delta^2 x_raw| and final 35 ms stereo RMS <= -75.0 dBFS
    let max_d2_raw = compute_max_second_difference(&x_raw[..n]);
    let max_d2_left = compute_max_second_difference(&left[..n]);
    let max_d2_right = compute_max_second_difference(&right[..n]);
    let max_d2_stereo = max_d2_left.max(max_d2_right);
    let d2_ratio = max_d2_stereo / max_d2_raw.max(1.0e-12);
    let win_35ms = ((0.035 * safe_fs).round() as usize).clamp(1, n);
    let tail_start_35 = n - win_35ms;
    let tail_stereo_e: f64 = (tail_start_35..n)
        .map(|i| 0.5 * (left[i] * left[i] + right[i] * right[i]))
        .sum::<f64>()
        / (win_35ms as f64);
    let tail_rms_dbfs = 10.0 * tail_stereo_e.max(1.0e-24).log10();
    let gate4_click_continuity_pass = d2_ratio <= 1.15 && tail_rms_dbfs <= -75.0;

    // Gate 5: Honest Loudness-Matched Main-Body A/B Gate (Law 19, Sec. 16.1)
    // |RMS_dB(0.5*(L+R)|_body) - RMS_dB(x_raw|_body)| <= 0.25 dB
    let raw_body_rms = rms_db(&x_raw[..body_end]);
    let dm_body_rms = rms_db(&downmix[..body_end]);
    let gate5_body_delta_db = (dm_body_rms - raw_body_rms).abs();
    let gate5_loudness_match_pass = gate5_body_delta_db <= 0.25;

    // Gate 6: Zero Odd/Even Mains-Transformer Hum Survival Gate (Law 24.1, Sec. 16.1)
    // Across k*f_grid < 0.78 * f0 (k = 1..7) in decay/tail segment:
    // <= -90.0 dBFS on 0.5*(L+R) and <= -95.0 dBFS on soloed v_mid
    let grid_hz = detect_mains_grid_hz(&x_raw[..n], safe_fs);
    let min_hum_win = scale_invariant_window_size(4096, safe_fs.round() as u32);
    let hum_seg_start = if n >= min_hum_win { (n * 2) / 3 } else { 0 };
    let dm_tail = &downmix[hum_seg_start..n];
    let vm_tail = &v_mid[hum_seg_start..n];
    let mut max_dm_hum_db = -160.0_f64;
    let mut max_vm_hum_db = -160.0_f64;
    for k in 1..=N_MAINS_HARMONICS {
        let fh = (k as f64) * grid_hz;
        if fh < SUB_F0_NOTCH_SAFETY_RATIO * safe_f0 {
            let dm_h = narrowband_power_db(dm_tail, fh, 6.0, safe_fs);
            let vm_h = narrowband_power_db(vm_tail, fh, 6.0, safe_fs);
            if dm_h > max_dm_hum_db {
                max_dm_hum_db = dm_h;
            }
            if vm_h > max_vm_hum_db {
                max_vm_hum_db = vm_h;
            }
        }
    }
    let gate6_max_hum_dbfs = max_dm_hum_db.max(max_vm_hum_db);
    let gate6_mains_hum_pass = max_dm_hum_db <= -90.0 && max_vm_hum_db <= -95.0;

    // Gate 7: Anti-Sine-Drone Stream-Fusion & Monotonic Solo-Tail Decay Gate (Laws 24.2–24.4)
    // E_dB(2f0..4f0) - E_dB(f0) >= -24.0 dB, SD_cents(f0_hat(t)) >= 0.35 cents,
    // and consecutive 250 ms soloed v_mid decay windows satisfy Delta RMS <= +0.5 dB.
    let decay_start = (n / 3).min(n - 32);
    let decay_end = ((n * 4) / 5).max(decay_start + 32).min(n);
    let decay_slice = &downmix[decay_start..decay_end];
    let e_f0 = band_energy(decay_slice, 0.88 * safe_f0, 1.12 * safe_f0, safe_fs);
    let e_overtones = band_energy(decay_slice, 1.85 * safe_f0, 4.15 * safe_f0, safe_fs);
    let gate7_overtone_ratio_db = e_overtones - e_f0;
    let gate7_pitch_relaxation_cents =
        estimate_tail_pitch_std_cents(&downmix[decay_start..n], safe_f0, safe_fs);
    let max_solo_step_db = max_solo_tail_window_step_db(&v_mid[(n / 5)..n], safe_fs);
    let gate7_anti_sine_stream_fusion_pass = gate7_overtone_ratio_db >= -24.0
        && gate7_pitch_relaxation_cents >= 0.35
        && max_solo_step_db <= 0.5;

    let all_passed = gate1_tin_can_pass
        && gate2_smooth_shelf_pass
        && gate3_mono_compatibility_pass
        && gate4_click_continuity_pass
        && gate5_loudness_match_pass
        && gate6_mains_hum_pass
        && gate7_anti_sine_stream_fusion_pass;

    SevenGatesAuditReport {
        gate1_tin_can_pass,
        gate1_margin_db,
        gate2_smooth_shelf_pass,
        gate2_max_prominence_db,
        gate3_mono_compatibility_pass,
        gate3_max_downmix_error: max_downmix_err,
        gate3_correlation: corr,
        gate4_click_continuity_pass,
        gate4_max_second_diff: max_d2_stereo,
        gate4_final_tail_rms_dbfs: tail_rms_dbfs,
        gate5_loudness_match_pass,
        gate5_body_delta_db,
        gate6_mains_hum_pass,
        gate6_max_hum_dbfs,
        gate7_anti_sine_stream_fusion_pass,
        gate7_overtone_ratio_db,
        gate7_pitch_relaxation_cents,
        all_gates_passed: all_passed,
    }
}

/// Hann-windowed DFT band energy (`dBFS`) across `[f_low, f_high]` using fast phasor recurrence.
pub fn band_energy(sig: &[f64], f_low: f64, f_high: f64, fs: f64) -> f64 {
    let n_total = sig.len();
    if n_total == 0 || !fs.is_finite() || fs <= 0.0 || f_high < f_low {
        return -160.0;
    }
    let n = n_total.min(scale_invariant_window_size(4096, fs.round() as u32));
    let k_low = ((f_low * (n as f64) / fs).floor() as usize).max(1);
    let k_high = ((f_high * (n as f64) / fs).ceil() as usize).min(n / 2);
    if k_low > k_high {
        return -160.0;
    }
    let mut windowed = Vec::with_capacity(n);
    let denom_w = (n.saturating_sub(1)).max(1) as f64;
    for (i, &v) in sig.iter().take(n).enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
        let s = if v.is_finite() { v * w } else { 0.0 };
        windowed.push(s);
    }
    let norm_sq = ((n as f64) * 0.5).powi(2).max(1.0);
    let mut energy = 0.0_f64;
    for k in k_low..=k_high {
        let step = 2.0 * PI * (k as f64) / (n as f64);
        let (sin_step, cos_step) = step.sin_cos();
        let mut c = 1.0_f64;
        let mut s = 0.0_f64;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for &wv in &windowed {
            re += wv * c;
            im -= wv * s;
            let next_c = c * cos_step - s * sin_step;
            let next_s = s * cos_step + c * sin_step;
            c = next_c;
            s = next_s;
        }
        energy += (re * re + im * im) / norm_sq;
    }
    10.0 * energy.max(1.0e-16).log10()
}

fn single_freq_power(sig: &[f64], freq_hz: f64, fs: f64) -> f64 {
    let n = sig
        .len()
        .min(scale_invariant_window_size(16_384, fs.round() as u32));
    if n == 0 || !fs.is_finite() || fs <= 0.0 {
        return 0.0;
    }
    let step = 2.0 * PI * freq_hz / fs;
    let (sin_step, cos_step) = step.sin_cos();
    let denom_w = (n.saturating_sub(1)).max(1) as f64;
    let mut c = 1.0_f64;
    let mut s = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &val) in sig.iter().take(n).enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
        let wv = if val.is_finite() { val * w } else { 0.0 };
        re += wv * c;
        im -= wv * s;
        let next_c = c * cos_step - s * sin_step;
        let next_s = s * cos_step + c * sin_step;
        c = next_c;
        s = next_s;
    }
    let norm_sq = ((n as f64) * 0.5).powi(2).max(1.0);
    (re * re + im * im) / norm_sq
}

fn narrowband_power_db(sig: &[f64], center_hz: f64, half_bw_hz: f64, fs: f64) -> f64 {
    let mut max_p = 1.0e-16_f64;
    for frac in [-1.0_f64, -0.5, 0.0, 0.5, 1.0] {
        let f = (center_hz + frac * half_bw_hz).max(1.0);
        let p = single_freq_power(sig, f, fs);
        if p > max_p {
            max_p = p;
        }
    }
    10.0 * max_p.log10()
}

/// Gate 2: Compute maximum narrow prominence (`dB`) of `H_eff(f) = P_dB(v_mid) - P_dB(x_healed)`
/// above its 1-octave moving average across 1/6-octave bands in `300..6000 Hz`.
fn compute_transfer_prominence_db(x_healed: &[f64], v_mid: &[f64], fs: f64) -> f64 {
    const N_SUBBANDS: usize = 27;
    let mut base_db = [-160.0_f64; N_SUBBANDS];
    let mut vec_db = [-160.0_f64; N_SUBBANDS];
    let mut peak_base = -160.0_f64;
    let half_band = (1.0_f64 / 12.0).exp2();

    for j in 0..N_SUBBANDS {
        let fc = 300.0 * ((j as f64) / 6.0).exp2();
        if fc * half_band >= 0.46 * fs {
            break;
        }
        let b = band_energy(x_healed, fc / half_band, fc * half_band, fs);
        let v = band_energy(v_mid, fc / half_band, fc * half_band, fs);
        base_db[j] = b;
        vec_db[j] = v;
        if b > peak_base {
            peak_base = b;
        }
    }

    let active_floor = peak_base - 42.0;
    let mut active_idx = Vec::with_capacity(N_SUBBANDS);
    let mut h_eff = [0.0_f64; N_SUBBANDS];
    for j in 0..N_SUBBANDS {
        if base_db[j] > active_floor && base_db[j] > -130.0 {
            h_eff[j] = vec_db[j] - base_db[j];
            active_idx.push(j);
        }
    }
    if active_idx.len() < 2 {
        return 0.0;
    }

    let mut max_prom = 0.0_f64;
    for &j in &active_idx {
        let mut sum = 0.0_f64;
        let mut cnt = 0usize;
        for &k in &active_idx {
            if k.abs_diff(j) <= 3 {
                sum += h_eff[k];
                cnt += 1;
            }
        }
        if cnt > 0 {
            let trend = sum / (cnt as f64);
            let prom = (h_eff[j] - trend).max(0.0);
            if prom > max_prom {
                max_prom = prom;
            }
        }
    }
    max_prom
}

/// Gate 7: Estimate short-window fundamental pitch standard deviation (`cents`) across active
/// decay frames using two-subwindow heterodyne phase-slope estimation around `f0_hz`.
fn estimate_tail_pitch_std_cents(tail_sig: &[f64], f0_hz: f64, fs: f64) -> f64 {
    if !fs.is_finite() || fs <= 0.0 || !f0_hz.is_finite() || f0_hz <= 0.0 {
        return 0.0;
    }
    let safe_fs = fs.clamp(1.0, 384_000.0);
    let sub_w = ((0.036 * safe_fs).round() as usize).max(64);
    let delta_samps = ((0.016 * safe_fs).round() as usize).max(16);
    let frame_len = sub_w.saturating_add(delta_samps);
    let hop = ((0.040 * safe_fs).round() as usize).max(32);
    if tail_sig.len() < frame_len.saturating_add(hop) {
        return 0.0;
    }
    let dt = (delta_samps as f64) / safe_fs;
    let step = 2.0 * PI * f0_hz / safe_fs;
    let (sin_step, cos_step) = step.sin_cos();
    let denom_w = (sub_w.saturating_sub(1)).max(1) as f64;

    let mut cents_track = Vec::new();
    let mut start = 0usize;
    while start.saturating_add(frame_len) <= tail_sig.len() {
        let frame = &tail_sig[start..start + frame_len];
        if rms_db(frame) > -58.0 {
            let (re1, im1) = heterodyne_subwindow(&frame[..sub_w], sin_step, cos_step, denom_w);
            let (re2, im2) = heterodyne_subwindow(
                &frame[delta_samps..delta_samps + sub_w],
                sin_step,
                cos_step,
                denom_w,
            );
            // Adjust expected carrier advance over delta_samps:
            // heterodyne_subwindow multiplies by exp(-i*w0*i) starting at local i = 0, so
            // z2 ~ z1 * exp(+i * 2*pi*f_inst*dt); rotate z1 forward by exp(+i * 2*pi*f0*dt).
            let carrier_adv = 2.0 * PI * f0_hz * dt;
            let (sa, ca) = carrier_adv.sin_cos();
            let z1_rot_re = re1 * ca - im1 * sa;
            let z1_rot_im = im1 * ca + re1 * sa;
            let cross_re = re2 * z1_rot_re + im2 * z1_rot_im;
            let cross_im = im2 * z1_rot_re - re2 * z1_rot_im;
            let mag = (cross_re * cross_re + cross_im * cross_im).sqrt();
            if mag > 1.0e-14 {
                let dphi = cross_im.atan2(cross_re);
                let df = dphi / (2.0 * PI * dt);
                let f_hat = (f0_hz + df).max(20.0);
                let c = 1200.0 * (f_hat / f0_hz).log2();
                if c.is_finite() && c.abs() < 80.0 {
                    cents_track.push(c);
                }
            }
        }
        start += hop;
    }

    if cents_track.len() < 2 {
        return 0.0;
    }
    let mean_c = cents_track.iter().sum::<f64>() / (cents_track.len() as f64);
    let var_c = cents_track
        .iter()
        .map(|&c| (c - mean_c) * (c - mean_c))
        .sum::<f64>()
        / (cents_track.len() as f64);
    var_c.max(0.0).sqrt()
}

fn heterodyne_subwindow(slice: &[f64], sin_step: f64, cos_step: f64, denom_w: f64) -> (f64, f64) {
    let mut c = 1.0_f64;
    let mut s = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &val) in slice.iter().enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
        let wv = if val.is_finite() { val * w } else { 0.0 };
        re += wv * c;
        im -= wv * s;
        let next_c = c * cos_step - s * sin_step;
        let next_s = s * cos_step + c * sin_step;
        c = next_c;
        s = next_s;
    }
    (re, im)
}

/// Gate 7: Maximum consecutive `250 ms` RMS change (`dB`) on soloed `v_mid` post-bloom decay.
fn max_solo_tail_window_step_db(v_mid_post_bloom: &[f64], fs: f64) -> f64 {
    if !fs.is_finite() || fs <= 0.0 {
        return 0.0;
    }
    let safe_fs = fs.clamp(1.0, 384_000.0);
    let win = ((0.250 * safe_fs).round() as usize).max(64);
    if v_mid_post_bloom.len() < win.saturating_mul(2) {
        return 0.0;
    }
    let mut levels = Vec::new();
    for chunk in v_mid_post_bloom.chunks_exact(win) {
        let db = rms_db(chunk);
        if db > -90.0 {
            levels.push(db);
        }
    }
    if levels.len() < 2 {
        return 0.0;
    }
    let mut max_step = f64::NEG_INFINITY;
    for i in 1..levels.len() {
        let step = levels[i] - levels[i - 1];
        if step > max_step {
            max_step = step;
        }
    }
    if max_step.is_finite() {
        max_step
    } else {
        0.0
    }
}

fn compute_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let mean_a = a[..n].iter().sum::<f64>() / (n as f64);
    let mean_b = b[..n].iter().sum::<f64>() / (n as f64);
    let mut num = 0.0;
    let mut den_a = 0.0;
    let mut den_b = 0.0;
    for i in 0..n {
        let da = a[i] - mean_a;
        let db = b[i] - mean_b;
        num += da * db;
        den_a += da * da;
        den_b += db * db;
    }
    let denom = (den_a * den_b).sqrt();
    if denom > 1.0e-12 {
        (num / denom).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn compute_max_second_difference(sig: &[f64]) -> f64 {
    let n = sig.len();
    if n < 3 {
        return 0.0;
    }
    let mut max_d2 = 0.0_f64;
    for i in 2..n {
        let d2 = (sig[i] - 2.0 * sig[i - 1] + sig[i - 2]).abs();
        if d2 > max_d2 {
            max_d2 = d2;
        }
    }
    max_d2
}

fn rms_db(sig: &[f64]) -> f64 {
    let n = sig.len();
    if n == 0 {
        return -160.0;
    }
    let e = sig
        .iter()
        .map(|&x| if x.is_finite() { x * x } else { 0.0 })
        .sum::<f64>()
        / (n as f64);
    10.0 * e.max(1.0e-24).log10()
}

/// `KINGPIN-01`: Sample-rate-invariant power-of-two STFT window sizing (`[256, 32768]`).
pub fn scale_invariant_window_size(base_48k_win: usize, sample_rate: u32) -> usize {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let scaled = ((base_48k_win.max(64)) as f64) * (f64::from(safe_sr) / 48_000.0);
    let pow2 = scaled.max(256.0).log2().round() as u32;
    1_usize << pow2.clamp(8, 15)
}

/// `KINGPIN-03`: Verdict separating a musical stiff-string fundamental from stationary Faraday hum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LowFreqLineVerdict {
    MusicalStringFundamental,
    StationaryFaradayHum,
}

/// `KINGPIN-03`: Stiff-string dispersion + acoustic decay classifier.
pub fn classify_82hz_guitar_vs_faraday_hum(
    early_rms: f64,
    late_rms: f64,
    elapsed_sec: f64,
    measured_partial_4_hz: f64,
    measured_f0_hz: f64,
) -> LowFreqLineVerdict {
    if !early_rms.is_finite()
        || !late_rms.is_finite()
        || !elapsed_sec.is_finite()
        || !measured_partial_4_hz.is_finite()
        || !measured_f0_hz.is_finite()
        || early_rms <= 0.0
        || late_rms < 0.0
        || elapsed_sec <= 0.0
        || measured_partial_4_hz <= 0.0
        || measured_f0_hz <= 0.0
    {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let decay_rate_per_sec =
        (late_rms.max(1.0e-9) / early_rms.max(1.0e-9)).ln() / elapsed_sec.max(0.05);
    let ratio_4 = measured_partial_4_hz / measured_f0_hz.max(1.0);
    let estimated_b = ((ratio_4 / 4.0).powi(2) - 1.0) / 16.0;
    let physical_string_dispersion =
        estimated_b.is_finite() && (2.5e-5..=0.01).contains(&estimated_b);
    let acoustic_decay = decay_rate_per_sec.is_finite() && decay_rate_per_sec <= -0.12;
    if physical_string_dispersion || acoustic_decay {
        LowFreqLineVerdict::MusicalStringFundamental
    } else {
        LowFreqLineVerdict::StationaryFaradayHum
    }
}

/// `KINGPIN-03`: Direct PCM probe classifying `candidate_hz` as musical string vs stationary hum.
pub fn classify_low_freq_line_from_pcm(
    signal: &[f64],
    candidate_hz: f64,
    sample_rate: f64,
) -> LowFreqLineVerdict {
    if signal.len() < 1024
        || !candidate_hz.is_finite()
        || !sample_rate.is_finite()
        || candidate_hz < 25.0
        || sample_rate < 8_000.0
    {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let global_rms = (signal
        .iter()
        .map(|&v| if v.is_finite() { v * v } else { 0.0 })
        .sum::<f64>()
        / (signal.len() as f64))
        .sqrt();
    let skip = ((0.045 * sample_rate).round() as usize).min(signal.len() / 6);
    let usable = signal.len().saturating_sub(skip);
    let third = (usable / 3).max(256).min(signal.len());
    let early_slice = &signal[skip..(skip + third).min(signal.len())];
    let late_slice = &signal[signal.len() - third..];
    let measure_amp = |seg: &[f64], freq: f64| -> f64 {
        let step = 2.0 * PI * freq / sample_rate;
        let (ss, cs) = step.sin_cos();
        let (mut c, mut s, mut re, mut im) = (1.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let denom = seg.len().saturating_sub(1).max(1) as f64;
        for (i, &val) in seg.iter().enumerate() {
            let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos());
            let x = if val.is_finite() { val * w } else { 0.0 };
            re += x * c;
            im -= x * s;
            let nc = c * cs - s * ss;
            let ns = s * cs + c * ss;
            c = nc;
            s = ns;
        }
        4.0 * (re * re + im * im).sqrt() / (seg.len().max(1) as f64)
    };

    let early_amp = measure_amp(early_slice, candidate_hz);
    if global_rms > 1.0e-7 && early_amp < 0.04 * global_rms {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let late_amp = measure_amp(late_slice, candidate_hz);
    let elapsed_sec = ((signal.len().saturating_sub(skip + third)) as f64) / sample_rate;

    let mut best_f4 = 4.0 * candidate_hz;
    let mut best_a4 = 0.0_f64;
    if 4.35 * candidate_hz < 0.46 * sample_rate {
        for step_idx in 0..=24 {
            let f_try = 4.0 * candidate_hz * (1.0 + 0.0002 * (step_idx as f64));
            let a_try = measure_amp(early_slice, f_try);
            if a_try > best_a4 {
                best_a4 = a_try;
                best_f4 = f_try;
            }
        }
    }
    let flank_valley = if 4.35 * candidate_hz < 0.46 * sample_rate {
        0.5 * (measure_amp(early_slice, 3.65 * candidate_hz)
            + measure_amp(early_slice, 4.35 * candidate_hz))
    } else {
        0.0
    };
    let effective_f4 = if best_a4 > 0.015 * early_amp.max(1.0e-9) && best_a4 > 3.5 * flank_valley {
        best_f4
    } else {
        4.0 * candidate_hz
    };
    classify_82hz_guitar_vs_faraday_hum(
        early_amp,
        late_amp,
        elapsed_sec,
        effective_f4,
        candidate_hz,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_rebodied_pipeline_passes_all_seven_real_gates_and_catches_negative_controls() {
        let fs = 44_100.0;
        let f0 = 110.0;
        let mut raw = synthesize_physical_test_note(fs, f0, 1.5);
        // Inject realistic sub-fundamental 60 Hz hum (-56 dBFS) into raw note
        for (i, v) in raw.iter_mut().enumerate() {
            let t = (i as f64) / fs;
            *v += 0.0015 * (2.0 * PI * 60.0 * t).sin();
        }

        let mut cleaner = BaseCleanHealMask::from_auto_grid(&raw, f0, fs);
        assert_eq!(cleaner.detected_grid_hz, 60.0);
        let cleaned = cleaner.process_clean(&raw);

        let vec_layer = VectorSonorityLayer::new(fs);
        let v_mid = vec_layer.process_v_mid(&cleaned);
        let mut stereo_air = KendallGerzonEarlyAir::new(fs, 0.40);
        let v_side = stereo_air.process_side_coupled(&cleaned, &v_mid);
        let body_end = cleaned.len() / 2;
        let (xh_m, vm_m, left, right, _scale) = stereo_air
            .encode_stereo_loudness_matched(&raw, &cleaned, &v_mid, &v_side, 0.38, body_end);

        let rep = audit_seven_gates(&raw, &xh_m, &left, &right, &vm_m, f0, fs);
        assert!(rep.gate1_tin_can_pass, "g1={}", rep.gate1_margin_db);
        assert!(
            rep.gate2_smooth_shelf_pass,
            "g2={}",
            rep.gate2_max_prominence_db
        );
        assert!(
            rep.gate3_mono_compatibility_pass,
            "g3 err={} corr={}",
            rep.gate3_max_downmix_error, rep.gate3_correlation
        );
        assert!(
            rep.gate4_click_continuity_pass,
            "g4 d2={} tail={}",
            rep.gate4_max_second_diff, rep.gate4_final_tail_rms_dbfs
        );
        assert!(
            rep.gate5_loudness_match_pass,
            "g5={}",
            rep.gate5_body_delta_db
        );
        assert!(rep.gate6_mains_hum_pass, "g6={}", rep.gate6_max_hum_dbfs);
        assert!(
            rep.gate7_anti_sine_stream_fusion_pass,
            "g7 ov={} cents={}",
            rep.gate7_overtone_ratio_db, rep.gate7_pitch_relaxation_cents
        );
        assert!(rep.all_gates_passed);

        // Negative control: uncleaned 60 Hz hum + loudness mismatch + single-sine static drone
        let mut bad_sine = vec![0.0; raw.len()];
        for (i, slot) in bad_sine.iter_mut().enumerate() {
            let t = (i as f64) / fs;
            *slot = 0.25 * (2.0 * PI * f0 * t).sin() + 0.01 * (2.0 * PI * 60.0 * t).sin();
        }
        let bad_rep = audit_seven_gates(&raw, &bad_sine, &bad_sine, &bad_sine, &bad_sine, f0, fs);
        assert!(!bad_rep.gate4_click_continuity_pass);
        assert!(!bad_rep.gate6_mains_hum_pass);
        assert!(!bad_rep.gate7_anti_sine_stream_fusion_pass);
        assert!(!bad_rep.all_gates_passed);
    }

    #[test]
    fn organic_tail_extrapolator_restores_chopped_note_below_minus_79_dbfs() {
        let fs = 44_100.0;
        let f0 = 110.0;
        let mut note = synthesize_physical_test_note(fs, f0, 1.4);
        // Simulate abrupt noise-gate chop at t = 0.70 s
        let chop_at = (0.70 * fs) as usize;
        for slot in note.iter_mut().skip(chop_at) {
            *slot = 0.0;
        }
        let extrap = OrganicTailExtrapolator::new(f0, fs);
        assert!(extrap.detect_gate_chop(&note).is_some());
        let healed = extrap.heal_truncated_note(&note);
        let mid_tail_rms = rms_db(&healed[chop_at..chop_at + 4096]);
        let end_tail_rms = rms_db(&healed[healed.len() - 1600..]);
        assert!(
            mid_tail_rms > -48.0,
            "extrapolated tail must sustain smoothly"
        );
        assert!(end_tail_rms <= -79.0, "end_tail_rms={end_tail_rms}");
    }

    #[test]
    fn synthesize_physical_test_note_bounds_non_finite_and_huge_duration() {
        let nan_note = synthesize_physical_test_note(44_100.0, 110.0, f64::NAN);
        assert_eq!(nan_note.len(), 22_050);
        assert!(nan_note.iter().all(|v| v.is_finite()));

        let inf_note = synthesize_physical_test_note(44_100.0, 110.0, f64::INFINITY);
        assert_eq!(inf_note.len(), 22_050);
        assert!(inf_note.iter().all(|v| v.is_finite()));

        let huge_note = synthesize_physical_test_note(8_000.0, 110.0, 1.0e9);
        assert_eq!(huge_note.len(), 8_000 * 60);
    }

    #[test]
    fn kingpin_01_and_03_preserve_82hz_guitar_e2_and_scale_window_invariantly() {
        assert_eq!(scale_invariant_window_size(2048, 48_000), 2048);
        assert_eq!(scale_invariant_window_size(2048, 96_000), 4096);
        let fs = 48_000.0;
        let e2_note = synthesize_physical_test_note(fs, 82.406_9, 1.2);
        assert_eq!(
            classify_low_freq_line_from_pcm(&e2_note, 82.406_9, fs),
            LowFreqLineVerdict::MusicalStringFundamental
        );
        let mut cleaner = BaseCleanHealMask::from_auto_grid(&e2_note, 82.406_9, fs);
        let cleaned = cleaner.process_clean(&e2_note);
        let e_before = band_energy(&e2_note, 75.0, 90.0, fs);
        let e_after = band_energy(&cleaned, 75.0, 90.0, fs);
        assert!((e_after - e_before).abs() < 1.5);
    }
}
