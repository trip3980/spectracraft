// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Spectral noise shaping, autonomous event detection, and dynamic harmonic rendering spoke.
use super::*;

/// Deterministic overlap-add FFT spectral noise shaper for crisp narrowband (`12–16` ERB)
/// stochastic texture synthesis with exact Parseval RMS calibration.
pub(super) struct SpectralNoiseShaper {
    n_fft: usize,
    hop: usize,
    rate: f64,
    win: Vec<f64>,
    fft_fwd: std::sync::Arc<dyn rustfft::Fft<f64>>,
    fft_inv: std::sync::Arc<dyn rustfft::Fft<f64>>,
    buf: Vec<Complex<f64>>,
    scratch_fwd: Vec<Complex<f64>>,
    scratch_inv: Vec<Complex<f64>>,
    ola: Vec<f64>,
    out_queue: Vec<f64>,
    queue_pos: usize,
    band_edges: Vec<f64>,
    band_bw_fracs: Vec<f64>,
}

impl SpectralNoiseShaper {
    pub(super) fn new(rate: u32, band_edges: Vec<f64>) -> Self {
        let n_fft = 1024_usize;
        let hop = n_fft / 2;
        let fs = f64::from(rate.max(1));
        let mut planner = FftPlanner::<f64>::new();
        let fft_fwd = planner.plan_fft_forward(n_fft);
        let fft_inv = planner.plan_fft_inverse(n_fft);
        let scratch_fwd = vec![Complex::new(0.0, 0.0); fft_fwd.get_inplace_scratch_len()];
        let scratch_inv = vec![Complex::new(0.0, 0.0); fft_inv.get_inplace_scratch_len()];
        // sqrt(Hann) gives exact constant overlap-add energy at 50% overlap.
        let win: Vec<f64> = (0..n_fft)
            .map(|i| (0.5 * (1.0 - (TAU * i as f64 / n_fft as f64).cos())).sqrt())
            .collect();
        let nyq = (fs * 0.5).max(1.0);
        let n_bands = band_edges.len().saturating_sub(1);
        let band_bw_fracs: Vec<f64> = (0..n_bands)
            .map(|b| ((band_edges[b + 1] - band_edges[b]).max(1.0)) / nyq)
            .collect();
        Self {
            n_fft,
            hop,
            rate: fs,
            win,
            fft_fwd,
            fft_inv,
            buf: vec![Complex::new(0.0, 0.0); n_fft],
            scratch_fwd,
            scratch_inv,
            ola: vec![0.0; n_fft],
            out_queue: vec![0.0; hop],
            queue_pos: hop,
            band_edges,
            band_bw_fracs,
        }
    }

    /// Generate one unit-variance-calibrated noise sample shaped to `ap_w` (power share per ERB band).
    pub(super) fn next_sample(&mut self, rng_state: &mut u64, ap_w: &[f64]) -> f64 {
        if self.queue_pos >= self.hop {
            // Synthesize next deterministic white noise block
            let inv_n = 1.0 / self.n_fft as f64;
            let bin_hz = self.rate / self.n_fft as f64;
            let n_bands = self.band_bw_fracs.len().min(ap_w.len());
            // Target PSD density per band = share / band_width_fraction; linear-in-ERB amp shaping
            let mut band_amp = vec![0.0_f64; n_bands];
            for b in 0..n_bands {
                let density = ap_w[b].max(0.0) / self.band_bw_fracs[b].max(1.0e-6);
                band_amp[b] = density.sqrt();
            }
            for i in 0..self.n_fft {
                let w_unit = splitmix64_next(rng_state) * 3.0_f64.sqrt();
                self.buf[i] = Complex::new(w_unit * self.win[i], 0.0);
            }
            self.fft_fwd
                .process_with_scratch(&mut self.buf, &mut self.scratch_fwd);

            // Apply exact frequency-domain magnitude envelope matching target ERB power shares.
            let nyq_idx = self.n_fft / 2;
            self.buf[0] = Complex::new(0.0, 0.0);
            self.buf[nyq_idx] = Complex::new(0.0, 0.0);
            for k in 1..nyq_idx {
                let hz = k as f64 * bin_hz;
                let gain = if n_bands > 0 {
                    let b = find_band_index(&self.band_edges, hz).min(n_bands - 1);
                    band_amp[b]
                } else {
                    1.0
                };
                let c = self.buf[k] * gain;
                self.buf[k] = c;
                self.buf[self.n_fft - k] = c.conj();
            }
            self.fft_inv
                .process_with_scratch(&mut self.buf, &mut self.scratch_inv);
            // Exact time-domain energy normalization after sqrt(Hann) synthesis windowing:
            // each 50%-overlapped block contributes exactly `hop` units of variance so the
            // overlap-add sum has unit RMS (1.0) regardless of band width or sample rate.
            let mut block_e = 0.0_f64;
            for i in 0..self.n_fft {
                let wv = self.buf[i].re * inv_n * self.win[i];
                block_e += wv * wv;
            }
            let block_gain = if block_e > 1.0e-18 {
                (self.hop as f64 / block_e).sqrt()
            } else {
                0.0
            };
            for i in 0..self.n_fft {
                self.ola[i] += self.buf[i].re * inv_n * self.win[i] * block_gain;
            }
            self.out_queue.copy_from_slice(&self.ola[..self.hop]);
            self.ola.copy_within(self.hop.., 0);
            self.ola[self.hop..].fill(0.0);
            self.queue_pos = 0;
        }
        let v = self.out_queue[self.queue_pos];
        self.queue_pos += 1;
        v
    }
}

/// Blindly detect monophonic pitch-bearing events (start_s, end_s, median_f0_hz) from raw audio
/// using RMS onset/offset hysteresis and coarse autocorrelation (zero external metadata).
pub fn detect_autonomous_events(samples: &[f32], rate: u32) -> Vec<(f64, f64, f64)> {
    if rate == 0 || samples.len() < 1024 || samples.iter().any(|v| !v.is_finite()) {
        return Vec::new();
    }
    let fs = f64::from(rate);
    let hop = ((0.015 * fs).round() as usize).max(128);
    let n_frames = samples.len() / hop;
    if n_frames < 4 {
        return Vec::new();
    }
    let mut env = Vec::with_capacity(n_frames);
    for i in 0..n_frames {
        let s0 = i * hop;
        let sq: f64 = samples[s0..s0 + hop]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        env.push((sq / hop as f64).sqrt());
    }
    let peak = env.iter().copied().fold(0.0_f64, f64::max);
    if peak <= 1.0e-5 {
        return Vec::new();
    }
    let on_thr = peak * 0.04; // ~-28 dB onset gate
    let off_thr = peak * 0.012; // ~-38 dB sustain/tail gate

    let mut spans = Vec::new();
    let mut in_note = false;
    let mut start_i = 0_usize;
    let mut quiet_run = 0_usize;
    for (i, &e) in env.iter().enumerate() {
        if !in_note && e >= on_thr {
            in_note = true;
            start_i = i.saturating_sub(1);
            quiet_run = 0;
        } else if in_note {
            if e < off_thr {
                quiet_run += 1;
                if quiet_run >= 6 {
                    let end_i = (i + 1).saturating_sub(quiet_run - 1);
                    if end_i > start_i + 4 {
                        spans.push((start_i * hop, (end_i * hop).min(samples.len())));
                    }
                    in_note = false;
                    quiet_run = 0;
                }
            } else {
                quiet_run = 0;
            }
        }
    }
    if in_note {
        let end_i = n_frames;
        if end_i > start_i + 4 {
            spans.push((start_i * hop, (end_i * hop).min(samples.len())));
        }
    }

    let mut events = Vec::new();
    for (s0, s1) in spans {
        let f0 = estimate_wide_f0_autocorr(&samples[s0..s1], fs, 45.0, 1800.0);
        if let Some(hz) = f0 {
            let t0 = s0 as f64 / fs;
            let t1 = s1 as f64 / fs;
            if t1 - t0 >= 0.08 {
                events.push((t0, t1, hz));
            }
        }
    }
    events
}

/// Wide-range normalized autocorrelation F0 estimator with octave-error resistance (first strong peak >= 0.85 * global max).
fn estimate_wide_f0_autocorr(slice: &[f32], rate: f64, f_min: f64, f_max: f64) -> Option<f64> {
    let win_len = slice.len().min(8192);
    if win_len < 512 {
        return None;
    }
    // Choose the loudest interior window for highest SNR
    let mut best_p = 0_usize;
    let mut best_e = -1.0_f64;
    let step = (win_len / 2).max(256);
    let mut p = 0_usize;
    while p + win_len <= slice.len() {
        let e: f64 = slice[p..p + win_len]
            .iter()
            .step_by(4)
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        if e > best_e {
            best_e = e;
            best_p = p;
        }
        p += step;
    }
    let frame = &slice[best_p..best_p + win_len];
    let tau_min = (rate / f_max.min(rate * 0.25)).floor().max(4.0) as usize;
    let tau_max = ((rate / f_min.max(25.0)).ceil() as usize).min(frame.len() / 2);
    if tau_max <= tau_min + 2 {
        return None;
    }
    let w = frame.len() - tau_max;
    let e0: f64 = frame[..w]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    if e0 < 1.0e-9 {
        return None;
    }
    let mut rs = Vec::with_capacity(tau_max - tau_min + 1);
    let mut max_r = -1.0_f64;
    for tau in tau_min..=tau_max {
        let mut cross = 0.0_f64;
        let mut et = 0.0_f64;
        for j in 0..w {
            let a = f64::from(frame[j]);
            let b = f64::from(frame[j + tau]);
            cross += a * b;
            et += b * b;
        }
        let den = (e0 * et).sqrt();
        let r = if den > 1.0e-18 { cross / den } else { 0.0 };
        if r > max_r {
            max_r = r;
        }
        rs.push(r);
    }
    if max_r < 0.35 {
        return None;
    }
    // Prefer the shortest lag (highest F0, avoiding sub-harmonic octave halving) that is a local peak >= 0.88 * max_r.
    let threshold = max_r * 0.88;
    let mut chosen = 0_usize;
    let mut found = false;
    for idx in 1..rs.len().saturating_sub(1) {
        if rs[idx] >= threshold && rs[idx] >= rs[idx - 1] && rs[idx] >= rs[idx + 1] {
            chosen = idx;
            found = true;
            break;
        }
    }
    if !found {
        chosen = rs
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap_or(0);
    }
    let tau = tau_min + chosen;
    let tau_ref = if chosen > 0 && chosen + 1 < rs.len() {
        let y0 = rs[chosen - 1];
        let y1 = rs[chosen];
        let y2 = rs[chosen + 1];
        let den = y0 - 2.0 * y1 + y2;
        let shift = if den.abs() > 1.0e-12 {
            (0.5 * (y0 - y2) / den).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        tau as f64 + shift
    } else {
        tau as f64
    };
    Some(rate / tau_ref)
}

impl DynamicPerformanceBundle {
    /// Validate bundle schema, source-free guarantee, allocation cap, and every event profile.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!(
                "Unsupported DynamicPerformanceBundle schema_version {}",
                self.schema_version
            ));
        }
        if !self.source_free {
            return Err("Bundle must remain source_free=true".into());
        }
        if self.sample_rate == 0 {
            return Err("Invalid bundle sample_rate".into());
        }
        if self.discovery_mode.trim().is_empty() {
            return Err("Bundle discovery_mode must not be empty".into());
        }
        let max_samples = (self.sample_rate as usize).saturating_mul(3600);
        if self.total_samples > max_samples {
            return Err(format!(
                "Bundle total_samples ({}) exceeds 1-hour cap ({max_samples})",
                self.total_samples
            ));
        }
        if self.events.len() > 4096 {
            return Err(format!(
                "Bundle events count ({}) exceeds limit (4096)",
                self.events.len()
            ));
        }
        for (idx, ev) in self.events.iter().enumerate() {
            if ev.sample_rate != self.sample_rate {
                return Err(format!(
                    "Bundle event {idx} sample_rate ({}) does not match bundle sample_rate ({})",
                    ev.sample_rate, self.sample_rate
                ));
            }
            ev.validate()
                .map_err(|e| format!("Bundle event {idx} invalid: {e}"))?;
        }
        Ok(())
    }
}

/// Render all events in a validated source-free [`DynamicPerformanceBundle`] into one mono buffer.
pub fn render_blind_bundle(
    bundle: &DynamicPerformanceBundle,
    enable_texture: bool,
) -> std::result::Result<Vec<f32>, String> {
    bundle.validate()?;
    let mut out_f64 = vec![0.0_f64; bundle.total_samples];
    for ev in &bundle.events {
        let ev_pcm =
            render_dynamic_performance(ev, bundle.total_samples, enable_texture, false, 1.0)?;
        for (dst, &src) in out_f64.iter_mut().zip(ev_pcm.iter()) {
            if src.is_finite() {
                *dst += f64::from(src);
            }
        }
    }
    let out = out_f64
        .into_iter()
        .map(|v| {
            if !v.is_finite() || v.abs() < 1.0e-15 {
                0.0_f32
            } else {
                v.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32
            }
        })
        .collect();
    Ok(out)
}

/// Extract a strictly source-free [`DynamicHarmonicProfile`] from one audio event span.
pub fn analyze_dynamic_performance_cues(
    samples: &[f32],
    rate: u32,
    f0_hint_hz: f64,
    t_start_s: f64,
    t_end_s: f64,
    cfg: &DynamicAnalysisConfig,
) -> std::result::Result<DynamicHarmonicProfile, String> {
    if rate == 0 || samples.is_empty() {
        return Err("Invalid sample rate or empty audio input".into());
    }
    if !f0_hint_hz.is_finite() || f0_hint_hz < 20.0 || f0_hint_hz >= f64::from(rate) * 0.45 {
        return Err(format!("Invalid f0_hint_hz: {f0_hint_hz}"));
    }
    if !cfg.hop_s.is_finite() || cfg.hop_s <= 0.0 {
        return Err("Invalid hop_s".into());
    }
    if cfg.max_harmonics == 0 || cfg.max_harmonics > 64 {
        return Err("max_harmonics must be in 1..=64".into());
    }
    if !cfg.inharmonicity_b.is_finite() || cfg.inharmonicity_b < 0.0 {
        return Err("Invalid inharmonicity_b".into());
    }

    if !t_start_s.is_finite() || !t_end_s.is_finite() || t_start_s < 0.0 || t_end_s <= t_start_s {
        return Err(format!(
            "Invalid event time bounds: [{t_start_s}, {t_end_s}]"
        ));
    }
    let fs = f64::from(rate);
    let i_start = ((t_start_s.max(0.0) * fs).round() as usize).min(samples.len());
    let i_end = ((t_end_s.max(0.0) * fs).round() as usize).min(samples.len());
    if i_end <= i_start.saturating_add(16) {
        return Err("Event span too short for dynamic harmonic analysis".into());
    }
    if samples[i_start..i_end].iter().any(|v| !v.is_finite()) {
        return Err("Non-finite audio sample in dynamic harmonic analysis span".into());
    }

    let inharm_b = if cfg.auto_inharmonicity {
        estimate_inharmonicity_b(samples, rate, f0_hint_hz, t_start_s, t_end_s)
    } else {
        cfg.inharmonicity_b
    };

    let fine_edges: Option<Vec<f64>> = if cfg.noise_bands == 4 {
        None
    } else if (8..=32).contains(&cfg.noise_bands) {
        Some(build_erb_band_edges(rate, cfg.noise_bands))
    } else {
        return Err(format!(
            "noise_bands must be 4 or in 8..=32, got {}",
            cfg.noise_bands
        ));
    };

    let hop = ((cfg.hop_s * fs).round() as usize).max(64);
    let (win_len, window_periods_used) =
        select_analysis_window(rate, f0_hint_hz, i_end - i_start, cfg);
    let bh_win = blackman_harris_window(win_len);
    let bh_sum: f64 = bh_win.iter().sum::<f64>().max(1.0e-12);
    let bh_pow: f64 = bh_win.iter().map(|v| v * v).sum::<f64>().max(1.0e-12);
    let bh_lobe_half_hz = 4.0 * fs / win_len as f64;
    let half_win = win_len / 2;

    let rms_win_len = ((3.0 * fs / f0_hint_hz.max(35.0)).ceil() as usize)
        .max(hop)
        .min(2048);
    let rms_win = hann_window(rms_win_len);
    let rms_w_pow: f64 = rms_win.iter().map(|v| v * v).sum::<f64>().max(1.0e-12);
    let rms_half = rms_win_len / 2;

    // Reusable FFT buffer and planner for fast O(N log N) inter-harmonic noise estimation.
    let n_fft = win_len.next_power_of_two();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(n_fft);
    let mut fft_buf = vec![Complex::new(0.0_f64, 0.0_f64); n_fft];
    let mut scratch = vec![Complex::new(0.0_f64, 0.0_f64); fft.get_inplace_scratch_len()];
    let mut seg_buf = vec![0.0_f32; win_len];

    let nyq_top = fs * 0.46;
    let bw_fracs = [
        1000.0 / nyq_top,
        2000.0 / nyq_top,
        3000.0 / nyq_top,
        (nyq_top - 6000.0).max(0.0) / nyq_top,
    ];
    let default_ap = [0.15, 0.25, 0.30, 0.30];

    let fine_bw_fracs: Option<Vec<f64>> = fine_edges.as_ref().map(|edges| {
        let nb = edges.len() - 1;
        (0..nb)
            .map(|b| ((edges[b + 1] - edges[b]).max(1.0)) / nyq_top)
            .collect()
    });

    // Event peak RMS used only by opt-in quiet-tail noise gating.
    let event_peak_rms = if cfg.gate_quiet_noise {
        let mut pk = 0.0_f64;
        let mut p = i_start;
        let step = hop.max(128);
        while p + step <= i_end {
            let sq: f64 = samples[p..p + step]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum();
            let r = (sq / step as f64).sqrt();
            if r > pk {
                pk = r;
            }
            p += step;
        }
        pk
    } else {
        0.0
    };

    let mut positions: Vec<usize> = (i_start..i_end).step_by(hop).collect();
    if positions.last().copied().unwrap_or(0) < i_end {
        positions.push(i_end);
    }

    let mut frames = Vec::with_capacity(positions.len());
    let mut tracked_f0 = f0_hint_hz;

    for p in positions {
        // Fill analysis window slice safely without leaking outside event span when span >= win_len.
        if i_end - i_start >= win_len {
            let w0 = p.saturating_sub(half_win).max(i_start).min(i_end - win_len);
            seg_buf.copy_from_slice(&samples[w0..w0 + win_len]);
        } else {
            let w0 = p.saturating_sub(half_win);
            let w1 = (w0 + win_len).min(samples.len());
            let copy_len = w1.saturating_sub(w0);
            seg_buf.fill(0.0);
            seg_buf[..copy_len].copy_from_slice(&samples[w0..w1]);
        }

        // Pitch-synchronous Hann-weighted RMS envelope (asymmetric edge handling preserves ramps).
        let local_rms = if p - i_start < rms_half {
            let r0 = i_start;
            let r1 = (p + (p - i_start).max(8)).max(i_start + 16).min(i_end);
            let n = (r1 - r0).max(1) as f64;
            let sq: f64 = samples[r0..r1]
                .iter()
                .map(|&v| {
                    let x = f64::from(v);
                    x * x
                })
                .sum();
            (sq / n).sqrt()
        } else if i_end.saturating_sub(p) < rms_win_len - rms_half {
            let r1 = i_end;
            let r0 = p
                .saturating_sub((i_end - p).max(8))
                .min(i_end.saturating_sub(16))
                .max(i_start);
            let n = (r1 - r0).max(1) as f64;
            let sq: f64 = samples[r0..r1]
                .iter()
                .map(|&v| {
                    let x = f64::from(v);
                    x * x
                })
                .sum();
            (sq / n).sqrt()
        } else {
            let rw0 = p - rms_half;
            let sq: f64 = samples[rw0..rw0 + rms_win_len]
                .iter()
                .zip(rms_win.iter())
                .map(|(&s, &w)| {
                    let x = f64::from(s) * w;
                    x * x
                })
                .sum();
            (sq / rms_w_pow).sqrt()
        };

        let hint = if cfg.follow_pitch {
            tracked_f0
        } else {
            f0_hint_hz
        };
        let (f0_use, conf) = if local_rms > 0.004 {
            let (est, c) = estimate_f0_autocorr(&seg_buf, fs, hint);
            if c >= 0.45 && est >= 25.0 && est < fs * 0.25 {
                if cfg.follow_pitch && c >= 0.55 {
                    tracked_f0 = est;
                }
                (est, c)
            } else {
                (hint, c)
            }
        } else {
            (hint, 0.0)
        };

        // Per-harmonic Blackman-Harris DFT magnitude projection (zero phase stored).
        let mut mags = vec![0.0_f64; cfg.max_harmonics];
        let mut tone_est_sq = 0.0_f64;
        for k in 1..=cfg.max_harmonics {
            let kf = k as f64;
            let fk = kf * f0_use * (1.0 + inharm_b * kf * kf).sqrt();
            if fk >= nyq_top {
                continue;
            }
            let m = windowed_tone_magnitude(&seg_buf, &bh_win, bh_sum, fs, fk);
            mags[k - 1] = m;
            tone_est_sq += m * m;
        }

        let quiet_gate = if cfg.gate_quiet_noise && event_peak_rms > 1.0e-6 {
            ((local_rms / event_peak_rms - 0.015) / 0.045).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let l2 = tone_est_sq.sqrt();
        let (rel_harmonics, noise_ratio, ap_weights_4, ap_weights_fine) = if l2 > 1.0e-6 {
            let rel: Vec<f64> = mags.iter().map(|&m| m / l2).collect();
            let (nr, ap, ap_fine) = if cfg.estimate_texture && quiet_gate > 0.0 {
                fft_buf.fill(Complex::new(0.0, 0.0));
                for (i, (&s, &w)) in seg_buf.iter().zip(bh_win.iter()).enumerate() {
                    fft_buf[i] = Complex::new(f64::from(s) * w, 0.0);
                }
                fft.process_with_scratch(&mut fft_buf, &mut scratch);
                let bin_hz = fs / n_fft as f64;
                let harm_bw = (f0_use * 0.38).min((f0_use * 0.22).max(bh_lobe_half_hz * 0.90));
                let mut band_vals: [Vec<f64>; 4] = Default::default();
                let mut fine_vals: Option<Vec<Vec<f64>>> = fine_edges
                    .as_ref()
                    .map(|edges| vec![Vec::new(); edges.len() - 1]);

                for (b_idx, cval) in fft_buf.iter().enumerate().take(n_fft / 2).skip(2) {
                    let hz = b_idx as f64 * bin_hz;
                    if hz > nyq_top {
                        break;
                    }
                    let k_est = (hz / f0_use.max(20.0)).round().max(1.0) as isize;
                    let mut min_dist = f64::MAX;
                    for kk in (k_est - 2).max(1)..=(k_est + 2) {
                        let kf = kk as f64;
                        let fk = kf * f0_use * (1.0 + inharm_b * kf * kf).sqrt();
                        let d = (hz - fk).abs();
                        if d < min_dist {
                            min_dist = d;
                        }
                    }
                    if min_dist > harm_bw {
                        let psd_bin = cval.norm_sqr() / bh_pow;
                        band_vals[ap_band_index(hz)].push(psd_bin);
                        if let (Some(edges), Some(fv)) = (fine_edges.as_ref(), fine_vals.as_mut()) {
                            let fb = find_band_index(edges, hz);
                            fv[fb].push(psd_bin);
                        }
                    }
                }
                let mut band_means = [0.0_f64; 4];
                let mut has_any = false;
                for b in 0..4 {
                    let vals = &mut band_vals[b];
                    if vals.len() >= 3 {
                        vals.sort_by(f64::total_cmp);
                        // median / ln(2) converts exponential periodogram power to mean PSD
                        band_means[b] = vals[vals.len() / 2] / std::f64::consts::LN_2;
                        has_any = true;
                    }
                }

                // Compute fine ERB band weights when enabled; use exact band median PSD
                // (falling back to the parent 4-band median when a narrow band has < 3 inter-harmonic bins).
                let computed_fine: Option<(Vec<f64>, f64)> =
                    if let (Some(edges), Some(fv), Some(fbw)) = (
                        fine_edges.as_ref(),
                        fine_vals.as_mut(),
                        fine_bw_fracs.as_ref(),
                    ) {
                        let nb = fbw.len();
                        let mut shares = vec![0.0_f64; nb];
                        for b in 0..nb {
                            let vals = &mut fv[b];
                            let mean_psd = if vals.len() >= 2 {
                                vals.sort_by(f64::total_cmp);
                                vals[vals.len() / 2] / std::f64::consts::LN_2
                            } else {
                                let fc = 0.5 * (edges[b] + edges[b + 1]);
                                band_means[ap_band_index(fc)]
                            };
                            shares[b] = (mean_psd * fbw[b]).max(0.0);
                        }
                        let ssum: f64 = shares.iter().sum();
                        let w_norm = if ssum > 1.0e-18 {
                            shares.iter().map(|v| v / ssum).collect()
                        } else {
                            vec![1.0 / nb.max(1) as f64; nb]
                        };
                        Some((w_norm, ssum))
                    } else {
                        None
                    };

                if has_any {
                    let total_noise_var = if let Some((_, fvar)) = computed_fine.as_ref() {
                        *fvar
                    } else {
                        (0..4).map(|b| band_means[b] * bw_fracs[b]).sum()
                    };
                    let est_noise_rms = total_noise_var.max(0.0).sqrt();
                    let tone_rms = (0.5 * tone_est_sq).sqrt();
                    let raw_frac = est_noise_rms
                        / (tone_rms * tone_rms + est_noise_rms * est_noise_rms + 1.0e-18).sqrt();
                    let noise_frac = raw_frac * quiet_gate;
                    if noise_frac < NOISE_FLOOR_THRESHOLD {
                        (0.0, default_ap, computed_fine.map(|(w, _)| w))
                    } else {
                        let shares: [f64; 4] = std::array::from_fn(|b| band_means[b] * bw_fracs[b]);
                        let ssum: f64 = shares.iter().sum();
                        let ap = if ssum > 1.0e-18 {
                            std::array::from_fn(|b| shares[b] / ssum)
                        } else {
                            default_ap
                        };
                        (noise_frac.min(0.85), ap, computed_fine.map(|(w, _)| w))
                    }
                } else {
                    (0.0, default_ap, computed_fine.map(|(w, _)| w))
                }
            } else {
                let empty_fine = fine_bw_fracs
                    .as_ref()
                    .map(|fbw| vec![1.0 / fbw.len().max(1) as f64; fbw.len()]);
                (0.0, default_ap, empty_fine)
            };
            (rel, nr, ap, ap_fine)
        } else {
            let mut rel = vec![0.0_f64; cfg.max_harmonics];
            rel[0] = 1.0;
            let empty_fine = fine_bw_fracs
                .as_ref()
                .map(|fbw| vec![1.0 / fbw.len().max(1) as f64; fbw.len()]);
            (rel, 0.0, default_ap, empty_fine)
        };

        frames.push(DynamicHarmonicFrame {
            t_s: p as f64 / fs,
            f0_hz: f0_use,
            rms: local_rms,
            confidence: conf,
            rel_harmonics,
            noise_ratio,
            ap_weights_4,
            ap_weights_fine,
        });
    }

    let (excitation_regime, interior_drop_db) =
        DynamicHarmonicProfile::classify_excitation_regime(&frames, t_start_s, t_end_s);

    Ok(DynamicHarmonicProfile {
        schema_version: 2,
        source_free: true,
        sample_rate: rate,
        start_s: t_start_s,
        end_s: t_end_s,
        hop_s: cfg.hop_s,
        max_harmonics: cfg.max_harmonics,
        analysis_window_samples: win_len,
        window_periods_used,
        inharmonicity_b: inharm_b,
        seed: cfg.seed,
        excitation_regime,
        interior_drop_db,
        ap_band_edges_hz: fine_edges,
        auto_inharmonicity_estimated: if cfg.auto_inharmonicity {
            Some(true)
        } else {
            None
        },
        frames,
    })
}

/// Render audio strictly from a validated source-free [`DynamicHarmonicProfile`].
///
/// Guarantees:
/// - Zero original PCM, zero copied source phase, zero residual audio.
/// - Continuous sample-by-sample phase accumulation (zero frame-reset clicks).
/// - Strict energy/identity separation (`||h(t)||_2 == 1`, scaled once by `target_rms * sqrt(2)`).
/// - Deterministic, Parseval-calibrated 4-band stochastic texture preserving total frame RMS.
pub fn render_dynamic_performance(
    profile: &DynamicHarmonicProfile,
    n_samples: usize,
    enable_texture: bool,
    force_static_harmonics: bool,
    gain_scale: f64,
) -> std::result::Result<Vec<f32>, String> {
    profile.validate()?;
    if !gain_scale.is_finite() || gain_scale < 0.0 {
        return Err("Invalid gain_scale".into());
    }
    let mut out = vec![0.0_f32; n_samples];
    if profile.frames.is_empty() || n_samples == 0 {
        return Ok(out);
    }

    let fs = f64::from(profile.sample_rate);
    let nyq_top = fs * 0.46;
    let max_k = profile.max_harmonics;
    let static_h = if force_static_harmonics {
        Some(
            profile.frames[profile.frames.len() / 2]
                .rel_harmonics
                .as_slice(),
        )
    } else {
        None
    };

    let mut phases = vec![0.0_f64; max_k];
    let mut h_raw = vec![0.0_f64; max_k];
    let mut shaper = Calibrated4BandShaper::new(profile.sample_rate);
    let mut fine_shaper = profile
        .ap_band_edges_hz
        .as_ref()
        .filter(|e| e.len() >= 3)
        .map(|edges| SpectralNoiseShaper::new(profile.sample_rate, edges.clone()));
    let mut fine_w_buf: Vec<f64> = profile
        .ap_band_edges_hz
        .as_ref()
        .map(|e| vec![0.0; e.len().saturating_sub(1)])
        .unwrap_or_default();
    let mut rng_state = profile.seed;

    let i_start = (profile.start_s.max(0.0) * fs).round() as usize;
    let i_end = ((profile.end_s.max(0.0) * fs).round() as usize).min(n_samples);
    let edge_samples = (0.002 * fs).round().max(1.0) as usize;
    let sqrt2 = std::f64::consts::SQRT_2;

    let mut f_idx = 0_usize;
    let n_frames = profile.frames.len();

    for (i, sample_out) in out.iter_mut().enumerate().take(i_end).skip(i_start) {
        let t = i as f64 / fs;
        while f_idx + 1 < n_frames && profile.frames[f_idx + 1].t_s <= t {
            f_idx += 1;
        }
        let f0 = &profile.frames[f_idx];
        let (f1, alpha) = if f_idx + 1 < n_frames {
            let next = &profile.frames[f_idx + 1];
            let span = (next.t_s - f0.t_s).max(1.0e-9);
            (next, ((t - f0.t_s) / span).clamp(0.0, 1.0))
        } else {
            (f0, 0.0)
        };

        let inst_f0 = (1.0 - alpha) * f0.f0_hz + alpha * f1.f0_hz;
        let target_rms = ((1.0 - alpha) * f0.rms + alpha * f1.rms) * gain_scale;

        let edge = if i - i_start < edge_samples {
            (i - i_start) as f64 / edge_samples as f64
        } else if i_end - 1 - i < edge_samples {
            (i_end - 1 - i) as f64 / edge_samples as f64
        } else {
            1.0
        };

        let h_slice: &[f64] = if let Some(sh) = static_h {
            sh
        } else {
            let mut norm_sq = 0.0_f64;
            for (k, slot) in h_raw.iter_mut().enumerate() {
                let v = (1.0 - alpha) * f0.rel_harmonics[k] + alpha * f1.rel_harmonics[k];
                *slot = v;
                norm_sq += v * v;
            }
            let l2 = norm_sq.sqrt();
            if l2 > 1.0e-9 {
                let inv = 1.0 / l2;
                for slot in &mut h_raw {
                    *slot *= inv;
                }
            } else {
                h_raw.fill(0.0);
                h_raw[0] = 1.0;
            }
            &h_raw
        };

        let mut tone = 0.0_f64;
        for (k, &hk) in h_slice.iter().enumerate() {
            let kf = (k + 1) as f64;
            let fk = kf * inst_f0 * (1.0 + profile.inharmonicity_b * kf * kf).sqrt();
            if fk >= nyq_top {
                continue;
            }
            phases[k] += TAU * fk / fs;
            if phases[k] > TAU {
                phases[k] -= TAU;
            }
            if hk > 1.0e-6 {
                tone += hk * phases[k].sin();
            }
        }

        let val = if enable_texture {
            let nr = ((1.0 - alpha) * f0.noise_ratio + alpha * f1.noise_ratio).clamp(0.0, 0.85);
            if nr > NOISE_FLOOR_THRESHOLD {
                let tone_gain = (1.0 - nr * nr).max(0.0).sqrt();
                let shaped = if let (Some(fs_shaper), Some(w0), Some(w1)) = (
                    fine_shaper.as_mut(),
                    f0.ap_weights_fine.as_deref(),
                    f1.ap_weights_fine.as_deref(),
                ) {
                    let nb = fine_w_buf.len().min(w0.len()).min(w1.len());
                    for b in 0..nb {
                        fine_w_buf[b] = (1.0 - alpha) * w0[b] + alpha * w1[b];
                    }
                    fs_shaper.next_sample(&mut rng_state, &fine_w_buf[..nb])
                } else {
                    let ap_w: [f64; 4] = std::array::from_fn(|b| {
                        (1.0 - alpha) * f0.ap_weights_4[b] + alpha * f1.ap_weights_4[b]
                    });
                    shaper.next_sample(&mut rng_state, &ap_w)
                };
                edge * target_rms * (tone_gain * sqrt2 * tone + nr * shaped)
            } else {
                edge * target_rms * sqrt2 * tone
            }
        } else {
            edge * target_rms * sqrt2 * tone
        };
        *sample_out = if !val.is_finite() || val.abs() < 1.0e-15 {
            0.0
        } else {
            val.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32
        };
    }

    Ok(out)
}

impl DynamicHarmonicProfile {
    /// Classify physical excitation regime purely from interior frame RMS slope.
    pub fn classify_excitation_regime(
        frames: &[DynamicHarmonicFrame],
        start_s: f64,
        end_s: f64,
    ) -> (ExcitationRegime, f64) {
        let interior: Vec<f64> = frames
            .iter()
            .filter(|f| f.t_s >= start_s + 0.08 && f.t_s <= end_s - 0.08)
            .map(|f| f.rms)
            .collect();
        if interior.len() < 4 {
            return (ExcitationRegime::Unknown, 0.0);
        }
        let max_rms = interior.iter().copied().fold(0.0_f64, f64::max);
        if max_rms <= 1.0e-5 {
            return (ExcitationRegime::Unknown, 0.0);
        }
        let q = (interior.len() / 4).max(1);
        let early: f64 = interior[..q].iter().sum::<f64>() / q as f64;
        let late: f64 = interior[interior.len() - q..].iter().sum::<f64>() / q as f64;
        let drop_db = 20.0 * (late.max(1.0e-6) / early.max(1.0e-6)).log10();
        let regime = if drop_db < -6.0 {
            ExcitationRegime::FreeDecay
        } else {
            ExcitationRegime::ContinuouslyExcited
        };
        (regime, drop_db)
    }

    /// Validate that every frame contains strictly finite, bounded, normalized source-free data.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.schema_version != 2 {
            return Err(format!(
                "Unsupported DynamicHarmonicProfile version {}",
                self.schema_version
            ));
        }
        if !self.source_free {
            return Err("DynamicHarmonicProfile must remain source_free=true".into());
        }
        if self.sample_rate == 0 || !self.hop_s.is_finite() || self.hop_s <= 0.0 {
            return Err("Invalid sample_rate or hop_s".into());
        }
        if self.max_harmonics == 0 || self.max_harmonics > 64 {
            return Err("Invalid max_harmonics".into());
        }
        if !self.inharmonicity_b.is_finite() || self.inharmonicity_b < 0.0 {
            return Err("Invalid inharmonicity_b".into());
        }
        if !self.start_s.is_finite()
            || !self.end_s.is_finite()
            || self.start_s < 0.0
            || self.end_s < self.start_s
        {
            return Err("Invalid start_s/end_s".into());
        }
        let expected_fine_bands = if let Some(edges) = self.ap_band_edges_hz.as_ref() {
            if edges.len() < 3 || edges.len() > 33 {
                return Err("ap_band_edges_hz length must be in 3..=33".into());
            }
            let nyq = f64::from(self.sample_rate) * 0.5;
            for (i, &e) in edges.iter().enumerate() {
                if !e.is_finite() || e <= 0.0 || e >= nyq {
                    return Err(format!("ap_band_edges_hz[{i}] out of range ({e})"));
                }
                if i > 0 && e <= edges[i - 1] {
                    return Err(format!(
                        "ap_band_edges_hz must be strictly increasing at {i}"
                    ));
                }
            }
            Some(edges.len() - 1)
        } else {
            None
        };
        for (idx, f) in self.frames.iter().enumerate() {
            if f.rel_harmonics.len() != self.max_harmonics {
                return Err(format!(
                    "Frame {idx}: expected {} harmonics, got {}",
                    self.max_harmonics,
                    f.rel_harmonics.len()
                ));
            }
            if !f.t_s.is_finite() || f.t_s < 0.0 {
                return Err(format!("Frame {idx}: invalid t_s ({})", f.t_s));
            }
            if idx > 0 && f.t_s < self.frames[idx - 1].t_s {
                return Err(format!(
                    "Frame {idx}: non-monotonic t_s ({} < {})",
                    f.t_s,
                    self.frames[idx - 1].t_s
                ));
            }
            if !f.f0_hz.is_finite()
                || f.f0_hz <= 0.0
                || !f.rms.is_finite()
                || f.rms < 0.0
                || !f.confidence.is_finite()
                || !f.noise_ratio.is_finite()
                || !(0.0..=0.95).contains(&f.noise_ratio)
            {
                return Err(format!("Frame {idx}: invalid scalar field"));
            }
            if f.rel_harmonics.iter().any(|v| !v.is_finite()) {
                return Err(format!("Frame {idx}: non-finite rel_harmonics"));
            }
            if f.ap_weights_4.iter().any(|w| !w.is_finite() || *w < 0.0) {
                return Err(format!("Frame {idx}: invalid ap_weights_4"));
            }
            match (expected_fine_bands, f.ap_weights_fine.as_deref()) {
                (Some(nb), Some(wf)) => {
                    if wf.len() != nb || wf.iter().any(|w| !w.is_finite() || *w < 0.0) {
                        return Err(format!("Frame {idx}: invalid ap_weights_fine"));
                    }
                }
                (Some(_), None) => {
                    return Err(format!(
                        "Frame {idx}: missing ap_weights_fine for ap_band_edges_hz"
                    ));
                }
                (None, Some(_)) => {
                    return Err(format!(
                        "Frame {idx}: unexpected ap_weights_fine without ap_band_edges_hz"
                    ));
                }
                (None, None) => {}
            }
            let norm_sq: f64 = f.rel_harmonics.iter().map(|v| v * v).sum();
            if !norm_sq.is_finite() || (norm_sq.sqrt() - 1.0).abs() > 0.02 {
                return Err(format!(
                    "Frame {idx}: rel_harmonics not L2-normalized ({})",
                    norm_sq.sqrt()
                ));
            }
        }
        Ok(())
    }
}
