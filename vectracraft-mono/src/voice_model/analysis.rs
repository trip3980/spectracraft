// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Solo voice frame-level pitch, envelope, and aperiodicity analyzer spoke.
use super::*;

fn analyze_solo_voice_inner(
    input: &[f32],
    rate: u32,
    compute_diagnostics: bool,
    cancel: Option<&CancellationToken>,
) -> Result<(VoiceTrack, Vec<Option<VoiceHarmonicDiagnostics>>)> {
    if !valid_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.0)
    {
        return Err(
            "Invalid solo-voice input audio (expected finite mono 8–96 kHz, <= 90 s)".into(),
        );
    }

    let hp = highpass_45hz(input, rate);
    let hop_samples = (rate as usize / 100).max(VoiceTrack::min_hop_samples_for_rate(rate));
    let target_win = ((f64::from(rate) * 0.042).round() as usize).max(512);
    let fft_len = target_win.next_power_of_two();
    let yin_len = ((f64::from(rate) * 0.040).round() as usize).max(256);

    let hann: Vec<f64> = (0..fft_len)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / fft_len as f64).cos())
        .collect();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(fft_len);
    let mut fft_buf = vec![Complex::new(0.0, 0.0); fft_len];
    let mut mags = vec![0.0_f64; fft_len / 2 + 1];
    let bin_hz = f64::from(rate) / fft_len as f64;

    let frame_count = VoiceTrack::expected_frame_count(input.len(), hop_samples);
    let mut frames = Vec::with_capacity(frame_count);
    let mut diagnostics = if compute_diagnostics {
        Vec::with_capacity(frame_count)
    } else {
        Vec::new()
    };
    let mut yin_scratch = vec![0.0_f64; yin_len];

    for frame_idx in 0..frame_count {
        if frame_idx.is_multiple_of(32) && cancel.is_some_and(CancellationToken::is_cancelled) {
            return Err("Solo-voice analysis cancelled".into());
        }

        let center = (frame_idx * hop_samples).min(input.len());
        let time_s = (center as f64 / f64::from(rate)) as f32;

        // RMS over one 20 ms centered analysis window (responsive to attacks, quiet tails, and silences).
        let rms_half = hop_samples;
        let rms_start = center.saturating_sub(rms_half);
        let rms_end = (center + rms_half).min(hp.len());
        let (hp_rms, raw_rms, raw_exact_zero) = if rms_end > rms_start {
            let len = (rms_end - rms_start) as f64;
            let hp_sq: f64 = hp[rms_start..rms_end].iter().map(|v| v * v).sum();
            let mut raw_sq = 0.0_f64;
            let mut all_zero = true;
            for &s in &input[rms_start..rms_end] {
                if s != 0.0 {
                    all_zero = false;
                    let sf = f64::from(s);
                    raw_sq += sf * sf;
                }
            }
            ((hp_sq / len).sqrt(), (raw_sq / len).sqrt(), all_zero)
        } else {
            (0.0, 0.0, true)
        };

        // Exact digital silence policy (A11):
        // Only classify as `Silence` (`rms: 0.0`) when raw input samples in the window are exact
        // digital zeros and any residual 45 Hz IIR high-pass ringdown has decayed below -120 dBFS (`1e-6`).
        if raw_exact_zero && hp_rms <= 1e-6 {
            frames.push(VoiceFrame {
                time_s,
                state: VoiceFrameState::Silence,
                f0_hz: None,
                voicing_confidence: 0.0,
                rms: 0.0,
                spectral_envelope_db: [-80.0; VOICE_ENVELOPE_BANDS],
                aperiodicity: [1.0; VOICE_APERIODICITY_BANDS],
            });
            if compute_diagnostics {
                diagnostics.push(None);
            }
            continue;
        }

        // Preserve non-zero measured energy even for sub-45 Hz / weak content.
        let rms = if hp_rms > 0.0 { hp_rms } else { raw_rms };

        // Fill centered Hann-windowed FFT buffer.
        let half_fft = fft_len / 2;
        for (i, slot) in fft_buf.iter_mut().enumerate() {
            let s_idx = (center + i).checked_sub(half_fft);
            let sample = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
            *slot = Complex::new(sample * hann[i], 0.0);
        }
        fft.process(&mut fft_buf);
        for (m, c) in mags.iter_mut().zip(&fft_buf) {
            *m = c.norm();
        }

        // 24-band Bark/ERB smoothed log-magnitude spectral envelope (normalized to peak 0 dB).
        let mut band_power = [0.0_f64; VOICE_ENVELOPE_BANDS];
        let mut total_energy = 0.0_f64;
        let mut hf_energy = 0.0_f64;
        for (k, &mag) in mags.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            let e = mag * mag;
            total_energy += e;
            if hz >= 2500.0 {
                hf_energy += e;
            }
        }
        let hf_ratio = if total_energy > 1e-24 {
            hf_energy / total_energy
        } else {
            0.0
        };

        let nyquist_hz = f64::from(rate) * 0.5;
        for b in 0..VOICE_ENVELOPE_BANDS {
            let f_lo = VOICE_BAND_EDGES_HZ[b];
            let f_hi = VOICE_BAND_EDGES_HZ[b + 1];
            if f_lo >= nyquist_hz {
                band_power[b] = 0.0;
                continue;
            }
            let clamped_hi = f_hi.min(nyquist_hz);
            let k_lo = ((f_lo / bin_hz).floor() as usize).clamp(1, mags.len() - 1);
            let k_hi = ((clamped_hi / bin_hz).ceil() as usize).clamp(k_lo, mags.len() - 1);
            let mut sum_e = 0.0_f64;
            let mut count = 0_usize;
            for &mag in &mags[k_lo..=k_hi] {
                sum_e += mag * mag;
                count += 1;
            }
            band_power[b] = if count > 0 {
                (sum_e / count as f64).sqrt()
            } else {
                0.0
            };
        }
        let max_band = band_power.iter().copied().fold(1e-20_f64, f64::max);
        let mut raw_db: [f64; VOICE_ENVELOPE_BANDS] = std::array::from_fn(|b| {
            (20.0 * (band_power[b].max(1e-20) / max_band).log10()).clamp(-80.0, 0.0)
        });

        // Sub-floor policy (A11): non-zero frames below the deliberate `-80 dBFS` floor retain
        // their measured `rms` and spectral envelope as `Uncertain` while abstaining from pitch.
        if rms < VOICE_SYNTHESIS_FLOOR_RMS {
            let mut env_db = [0.0_f32; VOICE_ENVELOPE_BANDS];
            for b in 0..VOICE_ENVELOPE_BANDS {
                let prev = raw_db[b.saturating_sub(1)];
                let cur = raw_db[b];
                let next = raw_db[(b + 1).min(VOICE_ENVELOPE_BANDS - 1)];
                env_db[b] = (0.18 * prev + 0.64 * cur + 0.18 * next).clamp(-80.0, 0.0) as f32;
            }
            let env_peak = env_db.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if env_peak.is_finite() {
                for v in &mut env_db {
                    *v = (*v - env_peak).clamp(-80.0, 0.0);
                }
            }
            frames.push(VoiceFrame {
                time_s,
                state: VoiceFrameState::Uncertain,
                f0_hz: None,
                voicing_confidence: 0.0,
                rms: (rms as f32).max(f32::MIN_POSITIVE),
                spectral_envelope_db: env_db,
                aperiodicity: [0.85, 0.90, 0.95, 0.98],
            });
            if compute_diagnostics {
                diagnostics.push(None);
            }
            continue;
        }

        // Fill centered unwindowed slice for YIN CMNDF.
        let half_yin = yin_len / 2;
        for (i, slot) in yin_scratch.iter_mut().enumerate() {
            let s_idx = (center + i).checked_sub(half_yin);
            *slot = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
        }

        let yin = yin_estimate(&yin_scratch, rate);

        // Bridge inter-harmonic empty Bark bands for high-F0 voices (`f0 >= 165 Hz`) so vibrato
        // does not ride down -30 dB picket-fence valleys between narrow low-frequency Bark bands.
        if let Some((f0_est, cmndf_est)) = yin {
            if cmndf_est < 0.36 && f0_est >= 165.0 {
                let nyq = f64::from(rate) * 0.45;
                let max_h = ((nyq / f0_est).floor() as usize).clamp(1, 64);
                let mut has_harm = [false; VOICE_ENVELOPE_BANDS];
                for h in 1..=max_h {
                    let fh = h as f64 * f0_est;
                    for b in 0..VOICE_ENVELOPE_BANDS {
                        if fh >= VOICE_BAND_EDGES_HZ[b] && fh <= VOICE_BAND_EDGES_HZ[b + 1] {
                            has_harm[b] = true;
                        }
                    }
                }
                let centers = band_centers_hz();
                let orig_raw = raw_db;
                for b in 0..VOICE_ENVELOPE_BANDS {
                    if has_harm[b] || centers[b] > 5500.0 {
                        continue;
                    }
                    let lo_b = (0..b).rev().find(|&k| has_harm[k]);
                    let hi_b = ((b + 1)..VOICE_ENVELOPE_BANDS).find(|&k| has_harm[k]);
                    if let (Some(lb), Some(hb)) = (lo_b, hi_b) {
                        let t = ((centers[b].ln() - centers[lb].ln())
                            / (centers[hb].ln() - centers[lb].ln()).max(1e-9))
                        .clamp(0.0, 1.0);
                        let bridged = orig_raw[lb] * (1.0 - t) + orig_raw[hb] * t;
                        raw_db[b] = raw_db[b].max(bridged);
                    }
                }
            }
        }

        let mut env_db = [0.0_f32; VOICE_ENVELOPE_BANDS];
        for b in 0..VOICE_ENVELOPE_BANDS {
            let prev = raw_db[b.saturating_sub(1)];
            let cur = raw_db[b];
            let next = raw_db[(b + 1).min(VOICE_ENVELOPE_BANDS - 1)];
            env_db[b] = (0.18 * prev + 0.64 * cur + 0.18 * next).clamp(-80.0, 0.0) as f32;
        }
        let env_peak = env_db.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if env_peak.is_finite() {
            for v in &mut env_db {
                *v = (*v - env_peak).clamp(-80.0, 0.0);
            }
        }

        let compute_ap = |f0: f64, cmndf_min: f64| -> [f32; VOICE_APERIODICITY_BANDS] {
            let mut band_tot = [0.0_f64; VOICE_APERIODICITY_BANDS];
            let mut band_aper = [0.0_f64; VOICE_APERIODICITY_BANDS];
            let harm_bw = (f0 * 0.22).max(bin_hz * 1.6);
            for (k, &mag) in mags.iter().enumerate().skip(1) {
                let hz = k as f64 * bin_hz;
                if hz > f64::from(rate) * 0.45 {
                    break;
                }
                let b = aperiodicity_band_index(hz);
                let e = mag * mag;
                band_tot[b] += e;
                let nearest_k = (hz / f0).round().max(1.0);
                let dist = (hz - nearest_k * f0).abs();
                if dist > harm_bw {
                    band_aper[b] += e;
                }
            }
            std::array::from_fn(|b| {
                let spec_ap = if band_tot[b] > 1e-18 {
                    (band_aper[b] / band_tot[b]).clamp(0.0, 1.0)
                } else {
                    (cmndf_min * 0.5).clamp(0.02, 0.40)
                };
                let blended = (0.78 * spec_ap + 0.22 * cmndf_min).clamp(0.01, 0.98);
                blended as f32
            })
        };

        let cand_diag = yin.map(|(f0, _)| {
            measure_voice_harmonic_diagnostics(&mags, bin_hz, rate, total_energy, &yin_scratch, f0)
        });

        let (state, f0_hz, confidence, aperiodicity) = match (yin, cand_diag) {
            (Some((f0, cmndf_min)), _) if cmndf_min < 0.24 && hf_ratio < 0.88 => (
                VoiceFrameState::Voiced,
                Some(f0 as f32),
                (1.0 - cmndf_min).clamp(0.0, 1.0) as f32,
                compute_ap(f0, cmndf_min),
            ),
            // Strong multi-harmonic vocal resonance during breathy/vibrato/chest transitions:
            // require >= 3 resolved harmonics + >= 52% harmonic energy share + positive lag autocorr.
            (Some((f0, cmndf_min)), Some(d))
                if cmndf_min < 0.34
                    && hf_ratio < 0.65
                    && d.harmonic_count >= 3
                    && d.explained_fraction >= 0.52
                    && d.autocorr >= 0.55 =>
            {
                (
                    VoiceFrameState::Voiced,
                    Some(f0 as f32),
                    (1.0 - cmndf_min).clamp(0.55, 1.0) as f32,
                    compute_ap(f0, cmndf_min),
                )
            }
            (Some((f0, cmndf_min)), _) if cmndf_min < 0.38 && hf_ratio < 0.78 => (
                VoiceFrameState::Uncertain,
                Some(f0 as f32),
                (1.0 - cmndf_min).clamp(0.0, 0.65) as f32,
                compute_ap(f0, cmndf_min),
            ),
            _ => (
                VoiceFrameState::Unvoiced,
                None,
                0.0_f32,
                [1.0; VOICE_APERIODICITY_BANDS],
            ),
        };

        if compute_diagnostics {
            diagnostics.push(if f0_hz.is_some() { cand_diag } else { None });
        }

        frames.push(VoiceFrame {
            time_s,
            state,
            f0_hz,
            voicing_confidence: confidence,
            rms: rms as f32,
            spectral_envelope_db: env_db,
            aperiodicity,
        });
    }

    // Bridge isolated 1–2 frame `Uncertain` micro-dips inside contiguous sustained `Voiced` phrases
    // when the `Uncertain` frame already carries a coherent F0 within < 95 cents of both neighbors.
    if frames.len() >= 4 {
        let mut idx = 1;
        while idx + 1 < frames.len() {
            if frames[idx].state == VoiceFrameState::Uncertain && frames[idx].f0_hz.is_some() {
                let end_u = if idx + 2 < frames.len()
                    && frames[idx + 1].state == VoiceFrameState::Uncertain
                    && frames[idx + 1].f0_hz.is_some()
                {
                    idx + 2
                } else {
                    idx + 1
                };
                if end_u < frames.len()
                    && frames[idx - 1].state == VoiceFrameState::Voiced
                    && frames[end_u].state == VoiceFrameState::Voiced
                {
                    if let (Some(l_f0), Some(r_f0)) = (frames[idx - 1].f0_hz, frames[end_u].f0_hz) {
                        let span_c = (1200.0 * (f64::from(r_f0) / f64::from(l_f0)).log2()).abs();
                        let inner_ok = (idx..end_u).all(|k| {
                            f64::from(frames[k].rms) >= VOICE_SYNTHESIS_FLOOR_RMS * 4.0
                                && frames[k].voicing_confidence >= 0.60
                                && frames[k].f0_hz.is_some_and(|u_f0| {
                                    (1200.0 * (f64::from(u_f0) / f64::from(l_f0)).log2()).abs()
                                        < 95.0
                                })
                        });
                        if span_c < 110.0 && inner_ok {
                            for slot in &mut frames[idx..end_u] {
                                slot.state = VoiceFrameState::Voiced;
                            }
                        }
                    }
                }
                idx = end_u;
            } else {
                idx += 1;
            }
        }
    }

    // Demote isolated <= 8-frame (<= 80 ms) ultra-quiet room/breath micro-bursts (> 32 dB below
    // active p90 vocal RMS and < -58.4 dBFS) from `Voiced` to `Uncertain` (`f0_hz: None`),
    // strictly preserving measured `rms` and `spectral_envelope_db` (`A11`, `SC-LIB-006`).
    {
        let mut voiced_rms: Vec<f32> = frames
            .iter()
            .filter(|f| f.state == VoiceFrameState::Voiced)
            .map(|f| f.rms)
            .collect();
        if voiced_rms.len() >= 25 {
            voiced_rms.sort_by(f32::total_cmp);
            let p90_rms = voiced_rms[(voiced_rms.len() * 90) / 100];
            if p90_rms >= 0.015 {
                let micro_island_ceil = (p90_rms * 0.025).min(0.0012);
                let mut idx = 0usize;
                while idx < frames.len() {
                    if frames[idx].state != VoiceFrameState::Voiced {
                        idx += 1;
                        continue;
                    }
                    let start = idx;
                    let mut island_peak = 0.0_f32;
                    while idx < frames.len() && frames[idx].state == VoiceFrameState::Voiced {
                        island_peak = island_peak.max(frames[idx].rms);
                        idx += 1;
                    }
                    if idx - start <= 8 && island_peak < micro_island_ceil {
                        for slot in &mut frames[start..idx] {
                            slot.state = VoiceFrameState::Uncertain;
                            slot.f0_hz = None;
                            slot.voicing_confidence = 0.0;
                        }
                    } else if idx - start > 8 {
                        let edge_ceil = (p90_rms * 0.022).min(0.0018);
                        let mut trim_hi = idx;
                        while trim_hi > start + 6
                            && idx - trim_hi < 6
                            && frames[trim_hi - 1].rms < edge_ceil
                        {
                            trim_hi -= 1;
                            frames[trim_hi].state = VoiceFrameState::Uncertain;
                            frames[trim_hi].f0_hz = None;
                            frames[trim_hi].voicing_confidence = 0.0;
                        }
                        let mut trim_lo = start;
                        while trim_lo + 6 < trim_hi
                            && trim_lo - start < 6
                            && frames[trim_lo].rms < edge_ceil
                        {
                            frames[trim_lo].state = VoiceFrameState::Uncertain;
                            frames[trim_lo].f0_hz = None;
                            frames[trim_lo].voicing_confidence = 0.0;
                            trim_lo += 1;
                        }
                    }
                }
            }
        }
    }

    // 3-frame median pitch stabilizer strictly across contiguous Voiced frames (never invents voicing).
    if frames.len() >= 3 {
        let orig_f0: Vec<Option<f32>> = frames.iter().map(|f| f.f0_hz).collect();
        let half_fft = fft_len / 2;
        let half_yin = yin_len / 2;
        for i in 1..(frames.len() - 1) {
            if frames[i].state == VoiceFrameState::Voiced
                && frames[i - 1].state == VoiceFrameState::Voiced
                && frames[i + 1].state == VoiceFrameState::Voiced
            {
                if let (Some(a), Some(b), Some(c)) = (orig_f0[i - 1], orig_f0[i], orig_f0[i + 1]) {
                    let mut trio = [a, b, c];
                    trio.sort_by(f32::total_cmp);
                    let stabilized = trio[1];
                    frames[i].f0_hz = Some(stabilized);
                    if compute_diagnostics && (stabilized - b).abs() > 1e-4 {
                        let center = (i * hop_samples).min(input.len());
                        for (k, slot) in fft_buf.iter_mut().enumerate() {
                            let s_idx = (center + k).checked_sub(half_fft);
                            let sample = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
                            *slot = Complex::new(sample * hann[k], 0.0);
                        }
                        fft.process(&mut fft_buf);
                        let mut total_e = 0.0_f64;
                        for (k, (m, c_val)) in mags.iter_mut().zip(&fft_buf).enumerate() {
                            let mag = c_val.norm();
                            *m = mag;
                            if k >= 1 {
                                total_e += mag * mag;
                            }
                        }
                        for (k, slot) in yin_scratch.iter_mut().enumerate() {
                            let s_idx = (center + k).checked_sub(half_yin);
                            *slot = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
                        }
                        diagnostics[i] = Some(measure_voice_harmonic_diagnostics(
                            &mags,
                            bin_hz,
                            rate,
                            total_e,
                            &yin_scratch,
                            f64::from(stabilized),
                        ));
                    }
                }
            }
        }
    }

    let track = VoiceTrack {
        version: VOICE_TRACK_VERSION,
        sample_rate: rate,
        original_frames: input.len(),
        hop_samples,
        seed: DEFAULT_VOICE_SEED,
        frames,
    };
    track.validate_source_free()?;
    Ok((track, diagnostics))
}

/// Analyze a mono solo-voice signal into a strictly source-free [`VoiceTrack`].
pub fn analyze_solo_voice(input: &[f32], rate: u32) -> Result<VoiceTrack> {
    analyze_solo_voice_cancellable(input, rate, None)
}

/// Cooperative-cancellable variant of [`analyze_solo_voice`] (`A15`).
pub fn analyze_solo_voice_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&CancellationToken>,
) -> Result<VoiceTrack> {
    let (track, _) = analyze_solo_voice_inner(input, rate, false, cancel)?;
    Ok(track)
}

/// Analyze a mono solo-voice signal into a [`Performance`] carrying both the full source-free
/// [`VoiceTrack`] and coherent note/frame evidence for qualification, region editing, and UI timelines.
pub fn analyze_solo_voice_performance(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_solo_voice_performance_cancellable(input, rate, None)
}

/// Cooperative-cancellable variant of [`analyze_solo_voice_performance`] (`A12`, `A15`).
pub fn analyze_solo_voice_performance_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&CancellationToken>,
) -> Result<Performance> {
    let (track, diagnostics) = analyze_solo_voice_inner(input, rate, true, cancel)?;
    let hop_s = track.hop_samples as f64 / f64::from(track.sample_rate);

    let frame_evidence: Vec<FrameEvidence> = track
        .frames
        .iter()
        .enumerate()
        .map(|(idx, fr)| {
            let status = match fr.state {
                VoiceFrameState::Voiced => EvidenceStatus::Supported,
                VoiceFrameState::Uncertain => EvidenceStatus::Uncertain,
                VoiceFrameState::Unvoiced => EvidenceStatus::OutOfTarget,
                VoiceFrameState::Silence => EvidenceStatus::Silence,
            };
            let diag = diagnostics.get(idx).and_then(|d| *d);
            let hypotheses = match (fr.f0_hz, diag) {
                (Some(hz), Some(d)) => vec![PitchHypothesis {
                    hz: f64::from(hz),
                    score: f64::from(fr.voicing_confidence),
                    explained_fraction: d.explained_fraction,
                    harmonic_count: d.harmonic_count,
                    odd_harmonic_ratio: d.odd_harmonic_ratio,
                    autocorr: d.autocorr,
                    yin_confidence: Some(f64::from(fr.voicing_confidence)),
                }],
                (Some(hz), None) => vec![PitchHypothesis {
                    hz: f64::from(hz),
                    score: f64::from(fr.voicing_confidence),
                    explained_fraction: (1.0 - f64::from(fr.aperiodicity[0])).clamp(0.0, 1.0),
                    harmonic_count: 1,
                    odd_harmonic_ratio: 1.0,
                    autocorr: 0.0,
                    yin_confidence: Some(f64::from(fr.voicing_confidence)),
                }],
                (None, _) => Vec::new(),
            };
            FrameEvidence {
                time_s: f64::from(fr.time_s),
                level_rms: f64::from(fr.rms),
                status,
                selected_hz: if fr.state == VoiceFrameState::Voiced {
                    fr.f0_hz.map(f64::from)
                } else {
                    None
                },
                tonal_fraction: diag
                    .map(|d| d.explained_fraction)
                    .unwrap_or_else(|| (1.0 - f64::from(fr.aperiodicity[0])).clamp(0.0, 1.0)),
                hypotheses,
            }
        })
        .collect();

    // Segment contiguous voiced stretches into coherent `Note` entries for timeline & Stage 2 tools.
    let mut notes = Vec::new();
    let mut i = 0;
    while i < track.frames.len() {
        if track.frames[i].state != VoiceFrameState::Voiced {
            i += 1;
            continue;
        }
        let start_idx = i;
        let mut prev_hz = f64::from(track.frames[i].f0_hz.unwrap_or(220.0));
        i += 1;
        while i < track.frames.len() && track.frames[i].state == VoiceFrameState::Voiced {
            let hz = f64::from(track.frames[i].f0_hz.unwrap_or(prev_hz as f32));
            let cents = (1200.0 * (hz / prev_hz).log2()).abs();
            if cents > 180.0 {
                break;
            }
            prev_hz = hz;
            i += 1;
        }
        let end_idx = i;
        if end_idx - start_idx >= 2 {
            let start_s = f64::from(track.frames[start_idx].time_s);
            let end_s = (f64::from(track.frames[end_idx - 1].time_s) + hop_s)
                .min(track.original_frames as f64 / f64::from(track.sample_rate));
            let hz: Vec<f64> = track.frames[start_idx..end_idx]
                .iter()
                .map(|f| f64::from(f.f0_hz.unwrap_or(220.0)))
                .collect();
            let level_steps: Vec<f64> = track.frames[start_idx..end_idx]
                .iter()
                .map(|f| f64::from(f.rms))
                .collect();
            notes.push(Note {
                string_id: Some(0),
                re_picks: None,
                start: start_s,
                end: end_s,
                hz,
                level_steps,
                _accent: None,
                shape: Shape {
                    mode_weights: BTreeMap::new(),
                    decay_per_second: BTreeMap::new(),
                    unpitched_transient: false,
                },
            });
        }
    }

    Ok(Performance {
        rate: track.sample_rate,
        samples: track.original_frames,
        hop_s,
        notes,
        frame_evidence,
        voice_track: Some(track),
        analysis_capability: Some(crate::reperform::SourceAnalysisCapability::SoloVoice),
    })
}

/// Derive a synthesis-ready [`VoiceTrack`] by applying non-destructive rendering instructions
/// (per-note `level_scale`) and `VoicingControls.straighten_mode` over exact frame bounds,
/// leaving measured evidence untouched (`A03`, `A04`).
pub fn derive_voice_track_for_render(
    track: &VoiceTrack,
    notes: &[Note],
    voicing: &VoicingControls,
    instructions: Option<&DryRenderInstructions>,
) -> VoiceTrack {
    derive_voice_track_for_render_with_context(track, notes, &[], voicing, instructions)
}

/// Derive a synthesis-ready [`VoiceTrack`] applying `A1` / `Note Consistency` contextual cents shifts
/// (strictly on already-`Voiced` frames, never fabricating pitch on `Uncertain`/`Unvoiced`/`Silence` frames)
/// followed by authoritative [`DryRenderInstructions`] overrides (`target_hz`/`target_midi`, `pitch_offset_cents`,
/// `pitch_center_blend`, `level_scale`, `damping_scale`, `muted`).
pub fn derive_voice_track_for_render_with_context(
    track: &VoiceTrack,
    notes: &[Note],
    contextual_shifts_cents: &[f64],
    voicing: &VoicingControls,
    instructions: Option<&DryRenderInstructions>,
) -> VoiceTrack {
    let mut derived = track.clone();
    if let Some(seed_override) = voicing.render_seed_override {
        derived.seed = seed_override;
    }

    let note_frame_matches = |t: f64, note: &Note, next_note_start: Option<f64>| -> bool {
        let touches_next = next_note_start.is_some_and(|ns| (ns - note.end).abs() <= 1e-3);
        if touches_next {
            t >= note.start - 1e-6 && t < note.end - 1e-6
        } else {
            t >= note.start - 1e-6 && t <= note.end + 1e-6
        }
    };

    let nyquist_guard = (f64::from(derived.sample_rate) * 0.44).max(SOLO_VOICE_MIN_F0_HZ);
    if contextual_shifts_cents
        .iter()
        .any(|c| c.is_finite() && c.abs() >= 1e-6)
    {
        for (note_idx, note) in notes.iter().enumerate() {
            let shift_c = contextual_shifts_cents
                .get(note_idx)
                .copied()
                .unwrap_or(0.0);
            if !shift_c.is_finite() || shift_c.abs() < 1e-6 {
                continue;
            }
            let ratio = 2.0_f64.powf(shift_c / 1200.0);
            let next_start = notes.get(note_idx + 1).map(|n| n.start);
            for fr in &mut derived.frames {
                let t = f64::from(fr.time_s);
                if note_frame_matches(t, note, next_start) && fr.state == VoiceFrameState::Voiced {
                    if let Some(f0) = fr.f0_hz {
                        let shifted = (f64::from(f0) * ratio)
                            .clamp(SOLO_VOICE_MIN_F0_HZ * 0.82, nyquist_guard);
                        fr.f0_hz = Some(shifted as f32);
                    }
                }
            }
        }
    }

    if let Some(instr) = instructions {
        for patch in &instr.note_patches {
            let Some(note) = notes.get(patch.index) else {
                continue;
            };
            let next_start = notes.get(patch.index + 1).map(|n| n.start);
            let span = (note.end - note.start).max(1e-3);

            if patch.muted == Some(true) {
                for fr in &mut derived.frames {
                    let t = f64::from(fr.time_s);
                    if note_frame_matches(t, note, next_start) {
                        fr.rms = 0.0;
                        fr.state = VoiceFrameState::Silence;
                        fr.f0_hz = None;
                        fr.voicing_confidence = 0.0;
                    }
                }
                continue;
            }

            let level_scale = patch
                .level_scale
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 2.0))
                .unwrap_or(1.0);
            let damping_scale = patch
                .damping_scale
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.25, 4.0))
                .unwrap_or(1.0);
            let explicit_target_hz = patch
                .resolved_explicit_target_hz()
                .filter(|v| v.is_finite() && *v > 0.0)
                .map(|v| v.clamp(SOLO_VOICE_MIN_F0_HZ * 0.82, nyquist_guard));
            let center_blend = patch
                .pitch_center_blend
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 1.0))
                .unwrap_or(0.0);
            let offset_cents = patch
                .pitch_offset_cents
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(-2400.0, 2400.0))
                .unwrap_or(0.0);
            let pitch_ratio = 2.0_f64.powf(offset_cents / 1200.0);

            let note_fallback_hz = note.hz.first().copied().unwrap_or(0.0);
            let note_median_f0 = if center_blend > 1e-6 || explicit_target_hz.is_some() {
                let mut voiced_f0s: Vec<f64> = derived
                    .frames
                    .iter()
                    .filter(|fr| {
                        let t = f64::from(fr.time_s);
                        note_frame_matches(t, note, next_start)
                            && fr.state == VoiceFrameState::Voiced
                    })
                    .filter_map(|fr| fr.f0_hz.map(f64::from))
                    .filter(|&hz| hz.is_finite() && hz > 0.0)
                    .collect();
                if voiced_f0s.is_empty() {
                    note_fallback_hz
                } else {
                    voiced_f0s.sort_by(|a, b| a.total_cmp(b));
                    voiced_f0s[voiced_f0s.len() / 2]
                }
            } else {
                note_fallback_hz
            };
            let target_ratio = match explicit_target_hz {
                Some(thz) if note_median_f0 > 0.0 => thz / note_median_f0,
                _ => 1.0,
            };

            for fr in &mut derived.frames {
                let t = f64::from(fr.time_s);
                if !note_frame_matches(t, note, next_start) {
                    continue;
                }
                let frac = ((t - note.start) / span).clamp(0.0, 1.0);
                let damp_env = if (damping_scale - 1.0).abs() > 1e-6 {
                    (1.0 - (damping_scale - 1.0) * 0.28 * frac).clamp(0.18, 1.55)
                } else {
                    1.0
                };
                let eff_scale = level_scale * damp_env;
                if (eff_scale - 1.0).abs() > 1e-6 {
                    let scaled = (f64::from(fr.rms) * eff_scale).clamp(0.0, 3.85) as f32;
                    if scaled <= 1e-7 {
                        fr.rms = 0.0;
                        fr.state = VoiceFrameState::Silence;
                        fr.f0_hz = None;
                        fr.voicing_confidence = 0.0;
                        continue;
                    }
                    fr.rms = scaled;
                }
                if let Some(raw_f0) = fr.f0_hz {
                    let mut hz = f64::from(raw_f0) * target_ratio;
                    let eff_med = note_median_f0 * target_ratio;
                    if center_blend > 1e-6 && eff_med > 0.0 && hz > 0.0 {
                        let dev_cents = 1200.0 * (hz / eff_med).log2().abs();
                        // Preserve wide expressive vocal slides (> 115 cents) while stabilizing wobble.
                        let eff_pull = if dev_cents > 115.0 {
                            center_blend * 0.20
                        } else {
                            center_blend
                        };
                        hz += (eff_med - hz) * eff_pull;
                    }
                    if offset_cents.abs() > 1e-6 {
                        hz *= pitch_ratio;
                    }
                    fr.f0_hz = Some(hz.clamp(SOLO_VOICE_MIN_F0_HZ * 0.82, nyquist_guard) as f32);
                }
            }
        }
    }

    if voicing.straighten_mode != StraightenMode::Off {
        apply_voice_straighten_runs(
            &mut derived.frames,
            voicing.straighten_mode,
            voicing.straighten_preserve_bends,
        );
    }

    derived
}
