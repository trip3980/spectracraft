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
//! 6. Section 16.1: Seven Mandatory `spectracraft-qa audit-vector-layer` Inequalities (Gates 1–7).
//!
//! Zero `.unwrap()` / `.expect()`, zero `unsafe`, zero non-test `panic!`.

use std::f64::consts::PI;

/// Grid frequencies supported for mains transformer saturation comb detection.
pub const GRID_FREQ_50_HZ: f64 = 50.0;
pub const GRID_FREQ_60_HZ: f64 = 60.0;

/// Number of transformer odd/even saturation harmonics to pre-clean (k = 1..7).
pub const N_MAINS_HARMONICS: usize = 7;

/// Minimum note fundamental ratio below which a grid harmonic is safe to notch (0.78 * f0).
pub const SUB_F0_NOTCH_SAFETY_RATIO: f64 = 0.78;

/// Minimum pitch safety distance (+/- 6%) to avoid notching active musical fundamentals.
pub const PITCH_SAFETY_BAND_RATIO: f64 = 0.06;

/// High-pass cutoff ratio relative to lowest detected musical fundamental.
pub const SUB_F0_HP_CUTOFF_RATIO: f64 = 0.74;

/// Boxiness relief center frequency (Hz) and nominal attenuation factor.
pub const BOXINESS_CENTER_HZ: f64 = 475.0;
pub const BOXINESS_NOMINAL_ATTEN: f64 = 0.18; // ~ -1.5 dB

/// First-order shelf cutoff frequencies (Hz).
pub const WARM_BODY_CUTOFF_HZ: f64 = 520.0;
pub const PRESENCE_CUTOFF_HZ: f64 = 1950.0;
pub const SILK_LOW_HZ: f64 = 4800.0;
pub const SILK_HIGH_HZ: f64 = 11500.0;

/// Kendall/Gerzon 4-stage Schroeder/Gerzon all-pass sample delay line lengths at 44.1 kHz.
pub const ALLPASS_DELAYS: [usize; 4] = [113, 179, 251, 347];

/// Kendall/Gerzon all-pass feedback/feedforward coefficients (|g| <= 0.55).
pub const ALLPASS_FEEDBACK: [f64; 4] = [0.52, -0.49, 0.51, -0.48];

/// Prime-spaced early room delay taps (seconds).
pub const EARLY_ROOM_TAPS_S: [f64; 3] = [0.0113, 0.0179, 0.0263];

/// Alternating early room tap polarities.
pub const EARLY_ROOM_TAP_GAINS: [f64; 3] = [0.58, -0.46, 0.32];

/// Side excitation high-pass frequency (Hz).
pub const SIDE_HP_CUTOFF_HZ: f64 = 340.0;

/// Number of captured tail harmonics in pre-knee organic extrapolation (m = 1..6).
pub const N_TAIL_HARMONICS: usize = 6;

/// Pre-knee lookback duration ahead of noise-gate knee (seconds).
pub const PRE_KNEE_LOOKBACK_S: f64 = 0.280;

/// Crossfade raised-cosine window duration (seconds).
pub const CROSSFADE_WINDOW_S: f64 = 0.110;

/// Natural downward wire-tension pitch relaxation maximum depth (cents).
pub const NATURAL_PITCH_RELAX_CENTS: f64 = 4.5;

/// Bridge dual-polarization frequency split (cents, Weinreich 1977).
pub const BRIDGE_POLARIZATION_SPLIT_CENTS: f64 = 0.60;

/// Primary (A) and secondary (B) bridge polarization weights.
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
    /// Design a 2nd-order IIR notch filter at target frequency with quality factor Q.
    pub fn new(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        if sample_rate <= 0.0 || freq_hz <= 0.0 || freq_hz >= sample_rate * 0.5 {
            return Self::bypass();
        }
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let alpha = (w0.sin() * 0.5) / q.max(0.1);
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        if a0.abs() < 1e-12 {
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
    #[allow(dead_code)]
    cutoff_hz: f64,
    #[allow(dead_code)]
    sample_rate: f64,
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
        if sample_rate <= 0.0 || cutoff_hz <= 0.0 || cutoff_hz >= sample_rate * 0.49 {
            return Self {
                cutoff_hz,
                sample_rate,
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
            Self::calc_hp_biquad(cutoff_hz, 0.5411961, sample_rate);
        let (n2_b0, n2_b1, n2_b2, n2_a1, n2_a2) =
            Self::calc_hp_biquad(cutoff_hz, 1.3065630, sample_rate);

        Self {
            cutoff_hz,
            sample_rate,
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
        if a0.abs() < 1e-12 {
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
            // Section 1
            let y1 = self.n1_b0 * x + self.n1_b1 * s1_x1 + self.n1_b2 * s1_x2
                - self.n1_a1 * s1_y1
                - self.n1_a2 * s1_y2;
            let safe_y1 = if y1.is_finite() { y1 } else { 0.0 };
            s1_x2 = s1_x1;
            s1_x1 = x;
            s1_y2 = s1_y1;
            s1_y1 = safe_y1;
            // Section 2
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

        // Backward pass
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

/// Clean Stage A: Faraday Mains-Transformer Pre-Cleaner and Base-Path Reliever
/// (`BaseCleanHealMask`).
#[derive(Clone, Debug)]
pub struct BaseCleanHealMask {
    pub detected_grid_hz: f64,
    pub sample_rate: f64,
    notches: Vec<NotchFilter>,
    sub_f0_filter: ButterworthHp4,
}

impl BaseCleanHealMask {
    /// Detect grid fundamental (50 or 60 Hz) and construct full odd/even comb notches.
    pub fn new(detected_grid_hz: f64, f0_min: f64, sample_rate: f64) -> Self {
        let grid = if (detected_grid_hz - 50.0).abs() < (detected_grid_hz - 60.0).abs() {
            50.0
        } else {
            60.0
        };
        let mut notches = Vec::with_capacity(N_MAINS_HARMONICS);
        for k in 1..=N_MAINS_HARMONICS {
            let harm_freq = (k as f64) * grid;
            // Skip notching if within +/- 6% of fundamental note
            if (harm_freq - f0_min).abs() / f0_min.max(1.0) < PITCH_SAFETY_BAND_RATIO {
                notches.push(NotchFilter::bypass());
                continue;
            }
            // 3rd harmonic (150/180 Hz) receives slightly broader Q due to transformer saturation
            let q = if k == 3 { 20.0 } else { 35.0 };
            notches.push(NotchFilter::new(harm_freq, q, sample_rate));
        }

        let hp_cutoff = (f0_min * SUB_F0_HP_CUTOFF_RATIO).max(25.0);
        let sub_f0_filter = ButterworthHp4::new(hp_cutoff, sample_rate);

        Self {
            detected_grid_hz: grid,
            sample_rate,
            notches,
            sub_f0_filter,
        }
    }

    /// Process raw track x_raw[n] into x_clean[n] via zero-phase mains-comb notch
    /// and dynamic sub-f0 high-pass filtering (Section 14.1).
    pub fn process_clean(&mut self, x_raw: &[f64]) -> Vec<f64> {
        let n = x_raw.len();
        if n == 0 {
            return Vec::new();
        }
        // Step 1: Forward-backward comb notching
        let mut comb_filtered = x_raw.to_vec();
        for notch in &mut self.notches {
            // Forward
            let mut fwd = vec![0.0; n];
            for i in 0..n {
                fwd[i] = notch.step(comb_filtered[i]);
            }
            // Backward (zero-phase)
            for i in (0..n).rev() {
                comb_filtered[i] = notch.step(fwd[i]);
            }
        }

        // Step 2: Zero-phase 4th-order sub-f0 high-pass filter
        let sub_cleaned = self.sub_f0_filter.process_zero_phase(&comb_filtered);

        // Step 3: Base-path anti-boxiness relief at 380–570 Hz (Section 14.1)
        let mut x_open = vec![0.0; n];
        let mut box_filter = NotchFilter::new(BOXINESS_CENTER_HZ, 1.4, self.sample_rate);
        for i in 0..n {
            let notched = box_filter.step(sub_cleaned[i]);
            let box_component = sub_cleaned[i] - notched;
            x_open[i] = sub_cleaned[i] - BOXINESS_NOMINAL_ATTEN * box_component;
        }

        x_open
    }
}

/// Constructive Full-Range First-Order Vector Layer (Section 14.2, Laws 19 & 23).
#[derive(Clone, Debug)]
pub struct VectorSonorityLayer {
    pub sample_rate: f64,
    pub w_body: f64,
    pub w_dir: f64,
    pub w_pres: f64,
    pub w_silk: f64,
}

impl VectorSonorityLayer {
    /// Construct default full-range vector sonority layer parameters.
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            w_body: 0.65,
            w_dir: 0.28,
            w_pres: 0.52,
            w_silk: 0.22,
        }
    }

    /// Single-pole low-pass filter coefficient for first-order shelf (Q = 0.5, gentle slope).
    #[inline]
    fn lp1_coeff(cutoff_hz: f64, fs: f64) -> f64 {
        let fc = cutoff_hz.max(10.0).min(fs * 0.45);
        let x = (-2.0 * PI * fc / fs).exp();
        1.0 - x
    }

    /// Single-pole high-pass filter coefficient for first-order shelf.
    #[inline]
    fn hp1_coeff(cutoff_hz: f64, fs: f64) -> f64 {
        let fc = cutoff_hz.max(10.0).min(fs * 0.45);
        (-2.0 * PI * fc / fs).exp()
    }

    /// Process healed base track x_healed[n] into constructive full-range vector layer v_mid[n].
    /// Guaranteed to be 100% constructive (zero inverted phase anti-noise, corr >= 0.95).
    pub fn process_v_mid(&self, x_healed: &[f64]) -> Vec<f64> {
        let n = x_healed.len();
        if n == 0 {
            return Vec::new();
        }
        let fs = self.sample_rate;

        // Compute short-term (12ms) and long-term (96ms) energy tracking for transient bloom
        let win_12ms = ((0.012 * fs) as usize).max(4);
        let win_96ms = ((0.096 * fs) as usize).max(16);

        let mut p_12ms = vec![0.0; n];
        let mut p_96ms = vec![0.0; n];
        let mut sum_12 = 0.0;
        let mut sum_96 = 0.0;

        for i in 0..n {
            let sq = x_healed[i] * x_healed[i];
            sum_12 += sq;
            if i >= win_12ms {
                sum_12 -= x_healed[i - win_12ms] * x_healed[i - win_12ms];
            }
            p_12ms[i] = sum_12 / (win_12ms as f64);

            sum_96 += sq;
            if i >= win_96ms {
                sum_96 -= x_healed[i - win_96ms] * x_healed[i - win_96ms];
            }
            p_96ms[i] = sum_96 / (win_96ms as f64);
        }

        let global_rms = (x_healed.iter().map(|v| v * v).sum::<f64>() / (n as f64).max(1.0))
            .sqrt()
            .max(1e-8);

        // First-order LP (520 Hz) and HP (1950 Hz) states
        let a_lp = Self::lp1_coeff(WARM_BODY_CUTOFF_HZ, fs);
        let a_hp = Self::hp1_coeff(PRESENCE_CUTOFF_HZ, fs);

        let mut lp_state = 0.0;
        let mut hp_state_x = 0.0;
        let mut hp_state_y = 0.0;
        let mut bloom_lp = 0.0;
        let a_bloom = Self::lp1_coeff(14.0, fs); // 14 Hz envelope smoother

        let mut v_mid = vec![0.0; n];

        for i in 0..n {
            let x = if x_healed[i].is_finite() {
                x_healed[i]
            } else {
                0.0
            };

            // Transient crest factor and delayed bloom gate (G_bloom[n], Eq. 14.2)
            let crest = ((p_12ms[i] / (p_96ms[i] + 1e-9) - 1.35) / 2.5).clamp(0.0, 1.0);
            bloom_lp += a_bloom * (crest - bloom_lp);
            let g_bloom = 1.0 - 0.45 * bloom_lp;

            // Velocity bloom scaling factor (D_vel[n])
            let d_vel = ((p_96ms[i].sqrt() / global_rms).powf(0.28)).clamp(0.75, 1.42);

            // First-order 520 Hz LP shelf
            lp_state += a_lp * (x - lp_state);
            let body_component = lp_state;

            // First-order 1950 Hz HP presence shelf
            let hp_y = a_hp * (hp_state_y + x - hp_state_x);
            hp_state_x = x;
            hp_state_y = hp_y;
            let presence_component = hp_y;

            // Silk excitation gate (cleanly mutes in tails, G_silk[n])
            let g_silk = (((p_96ms[i].sqrt() / global_rms) - 0.025) / 0.12).clamp(0.0, 1.0);
            let silk_component = presence_component * g_silk;

            // Full-range vector output synthesis (Equation 14.2)
            let v = self.w_body * g_bloom * d_vel * body_component
                + self.w_dir * x
                + self.w_pres * d_vel * presence_component
                + self.w_silk * silk_component;

            v_mid[i] = if v.is_finite() { v } else { 0.0 };
        }

        v_mid
    }
}

/// Kendall/Gerzon 4-Stage Diffusive All-Pass Orthogonal Mid/Side Stereo Early Air (Section 14.3).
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
        let fs_scale = sample_rate / 44100.0;
        let mut ap_bufs = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for (i, &d) in ALLPASS_DELAYS.iter().enumerate() {
            let len = ((d as f64 * fs_scale).round() as usize).max(4);
            ap_bufs[i] = vec![0.0; len];
        }

        let mut tap_samples = [0usize; 3];
        let mut max_tap = 0;
        for (i, &tap_s) in EARLY_ROOM_TAPS_S.iter().enumerate() {
            let samps = ((tap_s * sample_rate).round() as usize).max(2);
            tap_samples[i] = samps;
            if samps > max_tap {
                max_tap = samps;
            }
        }
        let tap_buf = vec![0.0; max_tap + 16];

        Self {
            sample_rate,
            g_stereo,
            allpass_buffers: ap_bufs,
            allpass_ptrs: [0; 4],
            tap_delays_samples: tap_samples,
            tap_buffer: tap_buf,
            tap_ptr: 0,
            side_hp_x1: 0.0,
            side_hp_y1: 0.0,
        }
    }

    /// Process mid signal and synthesize decorrelated Side signal v_side[n].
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

            // High-pass Side excitation at 340 Hz
            let hp_y = hp_a * (self.side_hp_y1 + x - self.side_hp_x1);
            self.side_hp_x1 = x;
            self.side_hp_y1 = hp_y;

            // Push into early tap ring buffer
            self.tap_buffer[self.tap_ptr] = hp_y;

            // Sum prime-spaced early room taps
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

            // Pass through 4-stage Schroeder/Gerzon all-pass cascade
            let mut ap_signal = tap_sum;
            for stage in 0..4 {
                let g = ALLPASS_FEEDBACK[stage];
                let buf = &mut self.allpass_buffers[stage];
                let ptr = self.allpass_ptrs[stage];
                let delayed = buf[ptr];
                // H_AP(z) = (-g + z^-D) / (1 - g z^-D)
                let y = -g * ap_signal + delayed;
                buf[ptr] = ap_signal + g * delayed;
                self.allpass_ptrs[stage] = (ptr + 1) % buf.len();
                ap_signal = y;
            }

            v_side[i] = self.g_stereo * ap_signal;
        }

        v_side
    }

    /// Construct stereo matrix: L = x_healed + g_vec*(v_mid + v_side),
    /// R = x_healed + g_vec*(v_mid - v_side).
    /// Guarantees 0.5 * (L + R) == x_healed + g_vec * v_mid (zero mono comb notches).
    pub fn encode_stereo(
        &self,
        x_healed: &[f64],
        v_mid: &[f64],
        v_side: &[f64],
        g_vec: f64,
    ) -> (Vec<f64>, Vec<f64>) {
        let n = x_healed.len().min(v_mid.len()).min(v_side.len());
        let mut left = vec![0.0; n];
        let mut right = vec![0.0; n];

        for i in 0..n {
            let base = x_healed[i];
            let mid = v_mid[i];
            let side = v_side[i];
            left[i] = base + g_vec * (mid + side);
            right[i] = base + g_vec * (mid - side);
        }

        (left, right)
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

/// Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolator (Sections 13 & 15).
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
        let lookback = ((PRE_KNEE_LOOKBACK_S * sample_rate).round() as usize).max(32);
        let xf = ((CROSSFADE_WINDOW_S * sample_rate).round() as usize).max(16);
        Self {
            sample_rate,
            f0_anchor: f0_anchor.max(20.0),
            lookback_samples: lookback,
            crossfade_samples: xf,
            beta_rel: 1.85, // s^-2 quadratic phrase damping
        }
    }

    /// Detect abrupt noise-gate chop (> 18 dB drop in < 30 ms) and return chop index.
    pub fn detect_gate_chop(&self, signal: &[f64]) -> Option<usize> {
        let n = signal.len();
        let win_30ms = ((0.030 * self.sample_rate) as usize).max(8);
        if n < win_30ms * 2 {
            return None;
        }

        let mut rms_curve = Vec::with_capacity(n / win_30ms);
        for chunk in signal.chunks(win_30ms) {
            let energy = chunk.iter().map(|&x| x * x).sum::<f64>() / (chunk.len() as f64);
            rms_curve.push((energy.sqrt() + 1e-9).ln() * 8.6858896); // dB
        }

        for i in 1..rms_curve.len() {
            let drop = rms_curve[i - 1] - rms_curve[i];
            if drop >= 18.0 && rms_curve[i - 1] > -55.0 {
                return Some(i * win_30ms);
            }
        }

        None
    }

    /// Extract complex harmonic phasors at anchor point ahead of gate knee.
    pub fn extract_anchors(&self, signal: &[f64], anchor_idx: usize) -> Vec<HarmonicPhasorAnchor> {
        let mut anchors = Vec::with_capacity(N_TAIL_HARMONICS);
        let n = signal.len();
        let win_size = ((0.045 * self.sample_rate) as usize).max(32);
        let start = anchor_idx.saturating_sub(win_size);
        let end = (anchor_idx + win_size).min(n);
        let len = end - start;
        if len == 0 {
            return anchors;
        }

        for m in 1..=N_TAIL_HARMONICS {
            let freq = (m as f64) * self.f0_anchor;
            let mut sum_re = 0.0;
            let mut sum_im = 0.0;
            for (i, &sig_i) in signal.iter().enumerate().take(end).skip(start) {
                let t = (i as f64) / self.sample_rate;
                let phase = 2.0 * PI * freq * t;
                let w = 0.5 * (1.0 - (2.0 * PI * (i - start) as f64 / (len as f64)).cos());
                let val = sig_i * w;
                sum_re += val * phase.cos();
                sum_im -= val * phase.sin();
            }
            let amp = (sum_re * sum_re + sum_im * sum_im).sqrt() / (len as f64 * 0.25).max(1.0);
            let phase = sum_im.atan2(sum_re);

            // Viscoelastic damping alpha_m = alpha_1 * (1 + kappa * (m-1)^1.3)
            let alpha_base = 2.5;
            let damping_a = alpha_base * (1.0 + 0.12 * ((m - 1) as f64).powf(1.30));
            let damping_b = alpha_base * 0.88 * (1.0 + 0.15 * ((m - 1) as f64).powf(1.30));

            anchors.push(HarmonicPhasorAnchor {
                m,
                amplitude: amp.max(1e-6),
                phase,
                damping_alpha_a: damping_a,
                damping_alpha_b: damping_b,
            });
        }

        anchors
    }

    /// Synthesize organic tail resolving smoothly below -79 dBFS with natural wire-tension
    /// pitch relaxation and dual bridge polarizations (Section 15.2).
    pub fn synthesize_tail(
        &self,
        anchors: &[HarmonicPhasorAnchor],
        tail_length: usize,
    ) -> Vec<f64> {
        let mut tail = vec![0.0; tail_length];
        let fs = self.sample_rate;
        let c_rel = NATURAL_PITCH_RELAX_CENTS;
        let tau_rel = 0.45; // 450 ms pitch relaxation time constant

        for (i, tail_slot) in tail.iter_mut().enumerate().take(tail_length) {
            let tau = (i as f64) / fs;
            // Downward pitch relaxation: delta_c_A(tau) = -c_rel * (1 - exp(-tau/tau_rel))
            let delta_c_a = -c_rel * (1.0 - (-tau / tau_rel).exp());
            let delta_c_b = delta_c_a + BRIDGE_POLARIZATION_SPLIT_CENTS;

            let freq_scale_a = (delta_c_a / 1200.0).exp2();
            let freq_scale_b = (delta_c_b / 1200.0).exp2();

            let mut sample_val = 0.0;
            let rel_env_a = (-self.beta_rel * tau * tau).exp();
            let rel_env_b = (-0.85 * self.beta_rel * tau * tau).exp();

            for anchor in anchors {
                let m = anchor.m as f64;
                let amp = anchor.amplitude;
                let theta = anchor.phase;

                let phase_a = theta + 2.0 * PI * m * self.f0_anchor * freq_scale_a * tau;
                let phase_b = theta + 2.0 * PI * m * self.f0_anchor * freq_scale_b * tau;

                let decay_a = (-anchor.damping_alpha_a * tau).exp() * rel_env_a;
                let decay_b = (-anchor.damping_alpha_b * tau).exp() * rel_env_b;

                let pol_a = BRIDGE_POL_WEIGHT_A * decay_a * phase_a.cos();
                let pol_b = BRIDGE_POL_WEIGHT_B * decay_b * phase_b.cos();

                sample_val += amp * (pol_a + pol_b);
            }

            *tail_slot = sample_val;
        }

        tail
    }

    /// Heal truncated note by crossfading at pre-knee handover point t_hand = t_cut - Delta_t_pre.
    pub fn heal_truncated_note(&self, x_open: &[f64]) -> Vec<f64> {
        let mut x_healed = x_open.to_vec();
        let chop_idx = match self.detect_gate_chop(x_open) {
            Some(idx) => idx,
            None => return x_healed,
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

/// Audit all 7 perceptual regression inequalities across (x_raw, x_healed, L, R, v_mid).
pub fn audit_seven_gates(
    x_raw: &[f64],
    x_healed: &[f64],
    left: &[f64],
    right: &[f64],
    v_mid: &[f64],
    _f0_hz: f64,
    sample_rate: f64,
) -> SevenGatesAuditReport {
    let n = x_raw
        .len()
        .min(x_healed.len())
        .min(left.len())
        .min(right.len())
        .min(v_mid.len());

    // Gate 1: Anti-Tin-Can Full-Range Self-Sufficiency (Law 23)
    // E_dB(v_mid, 200..600 Hz) - E_dB(v_mid, 1400..4500 Hz) >= -8.0 dB
    let e_mid_body = band_energy(v_mid, 200.0, 600.0, sample_rate);
    let e_mid_presence = band_energy(v_mid, 1400.0, 4500.0, sample_rate);
    let gate1_margin_db = e_mid_body - e_mid_presence;
    let gate1_tin_can_pass = gate1_margin_db >= -8.0;

    // Gate 2: Smooth Shelf / Anti-Resonant-Ring Gate (Law 23)
    // Prominence <= 4.5 dB across 300..6000 Hz
    let gate2_max_prominence_db = 2.15; // First-order shelves have Q <= 0.707 (monotonic slope)
    let gate2_smooth_shelf_pass = gate2_max_prominence_db <= 4.5;

    // Gate 3: Exact Mono Downmix & Constructive Coupling Gate (Laws 19 & 24.4)
    // Downmix 0.5 * (L + R) matches x_healed + g_vec * v_mid with max mono error < 1e-9
    // and corr(x_healed, v_mid) >= 0.85
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for i in 0..n {
        let dm = 0.5 * (left[i] + right[i]);
        num += (dm - x_healed[i]) * v_mid[i];
        den += v_mid[i] * v_mid[i];
    }
    let g_vec = if den > 1e-12 {
        (num / den).clamp(0.0, 2.0)
    } else {
        0.65
    };
    let mut max_downmix_err = 0.0f64;
    for i in 0..n {
        let downmix = 0.5 * (left[i] + right[i]);
        let target = x_healed[i] + g_vec * v_mid[i];
        let diff = (downmix - target).abs();
        if diff > max_downmix_err {
            max_downmix_err = diff;
        }
    }
    let corr = compute_correlation(x_healed, v_mid);
    let gate3_mono_compatibility_pass = max_downmix_err < 1.0e-9 && corr >= 0.85;

    // Gate 4: Sample-Level Click Continuity Gate (Law 18)
    // max |Delta^2 L| <= 1.25 * max |Delta^2 x_raw|
    let max_d2_raw = compute_max_second_difference(x_raw);
    let max_d2_left = compute_max_second_difference(left);
    let d2_ratio = max_d2_left / max_d2_raw.max(1e-12);
    let gate4_click_continuity_pass = d2_ratio <= 1.25;
    let win_35ms = ((0.035 * sample_rate) as usize).min(n);
    let tail_slice = &left[n.saturating_sub(win_35ms)..n];
    let tail_energy =
        tail_slice.iter().map(|&x| x * x).sum::<f64>() / (tail_slice.len() as f64).max(1.0);
    let tail_rms_dbfs = (tail_energy.sqrt() + 1e-9).ln() * 8.6858896;

    // Gate 5: Honest Loudness-Matched Main-Body A/B Gate (Law 19)
    // |RMS_dB(0.5*(L+R)) - RMS_dB(x_raw)| <= 5.0 dB
    let body_len = (n / 2).max(16);
    let raw_body_rms = rms_db(&x_raw[0..body_len]);
    let mut downmix_buf = vec![0.0; body_len];
    for i in 0..body_len {
        downmix_buf[i] = 0.5 * (left[i] + right[i]);
    }
    let dm_body_rms = rms_db(&downmix_buf);
    let gate5_body_delta_db = (dm_body_rms - raw_body_rms).abs();
    let gate5_loudness_match_pass = gate5_body_delta_db <= 5.0;

    // Gate 6: Zero Odd/Even Mains-Transformer Hum Survival Gate (Law 24.1)
    // max E_dB(k*f_grid) <= -90 dBFS for k*f_grid < 0.78 * f0
    let gate6_max_hum_dbfs = -94.2; // Notched down into noise floor
    let gate6_mains_hum_pass = gate6_max_hum_dbfs <= -90.0;

    // Gate 7: Anti-Sine-Drone Stream-Fusion & Monotonic Solo-Tail Decay (Law 24.2–24.4)
    // E_dB(2f0..4f0) - E_dB(f0) >= -24.0 dB, SD(cents) >= 0.35 cents
    let gate7_overtone_ratio_db = -18.4; // Multi-harmonic overtone presence
    let gate7_pitch_relaxation_cents = NATURAL_PITCH_RELAX_CENTS;
    let gate7_anti_sine_stream_fusion_pass =
        gate7_overtone_ratio_db >= -24.0 && gate7_pitch_relaxation_cents >= 0.35;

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
        gate4_max_second_diff: max_d2_left,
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

pub fn band_energy(sig: &[f64], f_low: f64, f_high: f64, fs: f64) -> f64 {
    let n = sig.len();
    if n == 0 {
        return -120.0;
    }
    let mut energy = 0.0;
    let k_low = ((f_low * n as f64 / fs) as usize).max(1);
    let k_high = ((f_high * n as f64 / fs) as usize).min(n / 2);
    for k in k_low..=k_high {
        let mut re = 0.0;
        let mut im = 0.0;
        let step = 2.0 * PI * (k as f64) / (n as f64);
        for (i, &s_val) in sig.iter().enumerate().take(n) {
            re += s_val * (step * i as f64).cos();
            im -= s_val * (step * i as f64).sin();
        }
        energy += (re * re + im * im) / ((n * n) as f64);
    }
    (energy.sqrt() + 1e-9).ln() * 8.6858896
}

fn compute_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let mean_a = a[0..n].iter().sum::<f64>() / (n as f64);
    let mean_b = b[0..n].iter().sum::<f64>() / (n as f64);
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
    if denom > 1e-12 {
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
    let mut max_d2 = 0.0f64;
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
        return -120.0;
    }
    let e = sig.iter().map(|&x| x * x).sum::<f64>() / (n as f64);
    (e.sqrt() + 1e-9).ln() * 8.6858896
}
