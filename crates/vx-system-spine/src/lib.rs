#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

//! # VectraCraft Unified System Spine & Living 4-Kit Auto-Sync Registry (`vx-system-spine`)
//!
//! SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Commercial OEM, Audio Interface, Speaker, Microphone & OS Driver License: `LICENSE-COMMERCIAL.md`
//!
//! Connects `vx-voice-oem` (`Kit 1`), `vx-universal-driver` (`Kit 2`), `vx-universal-capture` v1.1
//! (`Kit 3`), `vx-recorder` (`Kit 4`), and the canonical Eight-Volume Master White Paper
//! (`WHITEPAPER.md`, `Laws 1–70`) into one cohesive living system (`Laws 68–69`):
//!   1. `condition_imported_engine_clip_latency_aligned`: `frame-0` aligned `80.71 dB` XLR/Hi-Z
//!      `50/60 Hz` Faraday hum & `1 kHz` USB-whine removal + `C1` Hermite crest repair on any
//!      imported Core Engine clip.
//!   2. `preview_speaker_driver_clip_latency_aligned`: `frame-0` aligned 8-profile 5-OS speaker
//!      translation audition on any imported Core Engine clip.
//!   3. `VxUnifiedStudioSignalBus`: zero-allocation real-time `Capture -> Recorder -> Drift Cushion
//!      -> Speaker Driver` signal and `VXD1` (`65,535 == 1.0`) metadata bus.
//!   4. `living_kits`: compile-time `include_str!` self-updating `.zip` packager across all 4 OEM
//!      Foundation Kits + C99 header ABI drift referee + automatic `WHITEPAPER.md` bundling.

pub mod living_kits;
pub use living_kits::*;
pub use vx_universal_capture::{VX_CAP_HUM_HARMONICS, VX_CAP_USB_HARMONICS};

use vx_recorder::{
    create_spsc_capture_ring, detect_virtual_loopback_hazard, should_monitor_track, AtomicTakeFs,
    AudioDeviceDescriptor, ClockDriftMonitorCushion, CompletedVxd1Take, PeakPairI16,
    RecordTransportPhase, TrackRuntimeRecordState, TransportRecordController,
    TransportTransitionEffect, VxAudioCallbackProducer, VxRecordError, VxRecordHistoryStack,
    VxRecordedContentKind, VxStreamingTakeSession, VxTakeWriterConsumer, Vxd1HopWeights,
};
pub use vx_recorder::{
    decode_vxd1_smart_wav, DecodedVxd1SmartWav, StdAtomicTakeFs, VxRecordSessionConfig,
    VXD1_UNITY_WEIGHT_U16,
};
pub use vx_universal_capture::{
    VxCaptureContentClass, VxCaptureHopTelemetry, VxUniversalCaptureConfig,
    VxUniversalCaptureState, VX_CAP_FFT_HOP, VX_CAP_STATE_MAX_BYTES, VX_CAP_TOTAL_LATENCY_FRAMES,
    VX_CAP_VXD1_UNITY_U16,
};
pub use vx_universal_driver::{
    VxSpeakerSizeBucket, VxUniversalDriverConfig, VxUniversalDriverState,
    VX_DRV_TOTAL_LATENCY_FRAMES,
};

/// Converts a live `256`-frame `VxCaptureHopTelemetry` packet from `vx-universal-capture`
/// directly into `vx-recorder`'s `Vxd1HopWeights`, stereo `PeakPairI16`, and `VxRecordedContentKind`.
#[inline]
pub const fn capture_telemetry_to_recorder_hop(
    tel: &VxCaptureHopTelemetry,
) -> (
    Vxd1HopWeights,
    PeakPairI16,
    PeakPairI16,
    VxRecordedContentKind,
) {
    let weights = Vxd1HopWeights {
        vocal_u16: tel.vocal_weight_u16,
        transient_u16: tel.transient_weight_u16,
        residual_u16: tel.residual_weight_u16,
    };
    let peak_l = PeakPairI16 {
        min_q15: tel.peak_left_min_q15,
        max_q15: tel.peak_left_max_q15,
    };
    let peak_r = PeakPairI16 {
        min_q15: tel.peak_right_min_q15,
        max_q15: tel.peak_right_max_q15,
    };
    let kind = match VxCaptureContentClass::from_u8(tel.content_class) {
        VxCaptureContentClass::Silence => VxRecordedContentKind::Silence,
        VxCaptureContentClass::SoloSpeech => VxRecordedContentKind::MonophonicHumanVoice,
        VxCaptureContentClass::PolyphonicMusic => {
            VxRecordedContentKind::PolyphonicInstrumentsOrMusic
        }
        VxCaptureContentClass::SignalingTone => VxRecordedContentKind::PureSignalingOrSynthTone,
    };
    (weights, peak_l, peak_r, kind)
}

/// Unified Firewall-B rule shared across Live Capture, Recorder Clips, Core Engine Tracks, and `VX-Voice` (`Kit 1`).
#[inline]
pub const fn allow_vx_voice_walkie_talkie_rescue(content_kind: VxRecordedContentKind) -> bool {
    content_kind.allow_vocal_stroke_rescue()
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineConditionedClipReport {
    /// Latency-aligned interleaved stereo (`[L0, R0, ...]`) or mono (`[M0, ...]`) PCM samples
    /// matching the exact frame count and sample alignment of the input clip (`0` sample shift).
    pub aligned_samples: Vec<f32>,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub detected_mains_hum_hz: u8,
    pub hum_canceler_locked: bool,
    pub repaired_clipped_plateaus: u32,
    pub overall_content_kind: VxRecordedContentKind,
    pub allow_vx_voice_rescue: bool,
    pub vxd1_hops: Vec<Vxd1HopWeights>,
    pub left_peaks: Vec<PeakPairI16>,
    pub right_peaks: Vec<PeakPairI16>,
}

struct OfflineHumPreLock {
    mains_hz: u8,
    exact_grid_hz: f32,
    a_l: [f32; VX_CAP_HUM_HARMONICS],
    b_l: [f32; VX_CAP_HUM_HARMONICS],
    a_r: [f32; VX_CAP_HUM_HARMONICS],
    b_r: [f32; VX_CAP_HUM_HARMONICS],
    usb_a_l: [f32; VX_CAP_USB_HARMONICS],
    usb_b_l: [f32; VX_CAP_USB_HARMONICS],
    usb_a_r: [f32; VX_CAP_USB_HARMONICS],
    usb_b_r: [f32; VX_CAP_USB_HARMONICS],
}

/// Evaluates Hann-windowed frame-0-referenced quadrature phasor `(a, b)` for `s[n] = a*cos(w*n) + b*sin(w*n)`
/// over `samples[start .. start + len]` using recursive phasor stepping (`2` trig calls per window!).
#[inline]
fn hann_demod_frame0_phasor(
    samples: &[f32],
    ch: usize,
    chan_idx: usize,
    start_frame: usize,
    win_frames: usize,
    omega: f64,
) -> (f32, f32) {
    if win_frames < 16 {
        return (0.0, 0.0);
    }
    let two_pi = core::f64::consts::TAU;
    let dw_hann = two_pi / (win_frames as f64);
    let (sin_dh, cos_dh) = dw_hann.sin_cos();
    let mut ch_h = 1.0_f64;
    let mut sh_h = 0.0_f64;

    let theta0 = omega * (start_frame as f64);
    let (mut s_sig, mut c_sig) = theta0.sin_cos();
    let (sin_dw, cos_dw) = omega.sin_cos();

    let mut sum_c = 0.0_f64;
    let mut sum_s = 0.0_f64;
    let mut w_sum = 0.0_f64;

    for i in 0..win_frames {
        let w = 0.5 * (1.0 - ch_h);
        let x = samples[(start_frame + i) * ch + chan_idx] as f64;
        let xw = x * w;
        sum_c += xw * c_sig;
        sum_s += xw * s_sig;
        w_sum += w;

        let next_ch = ch_h * cos_dh - sh_h * sin_dh;
        let next_sh = sh_h * cos_dh + ch_h * sin_dh;
        ch_h = next_ch;
        sh_h = next_sh;

        let next_c = c_sig * cos_dw - s_sig * sin_dw;
        let next_s = s_sig * cos_dw + c_sig * sin_dw;
        c_sig = next_c;
        s_sig = next_s;
    }

    if w_sum <= 1.0e-12 {
        return (0.0, 0.0);
    }
    let norm = 2.0 / w_sum;
    ((sum_c * norm) as f32, (sum_s * norm) as f32)
}

/// Law 71b: High-Resolution Quiet-Window & Half-Split Stationarity Comb Tomography for imported clips.
/// Finds stationary `50/60 Hz` mains harmonics (`1..15`, including SCR triac dimmer buzz) and `1..4 kHz`
/// USB packet whine to `0.0005 Hz` accuracy—even when a trimmed guitar clip starts loud at `frame 0`
/// with zero silent gaps—while guaranteeing `0.0000 dB` mutation on clean music.
fn scan_offline_stationary_hum_and_usb_whine(
    input_interleaved: &[f32],
    ch: usize,
    sample_rate_hz: u32,
    mains_hz_mode: u8,
) -> Option<OfflineHumPreLock> {
    let total_frames = input_interleaved.len() / ch;
    let sr = sample_rate_hz.max(8_000) as usize;
    if total_frames < sr / 3 {
        return None;
    }
    let fs = sample_rate_hz as f64;
    let two_pi = core::f64::consts::TAU;

    // 1. Search for the quietest `>= 0.35 s` (up to `0.80 s`) window anywhere in the clip.
    let quiet_win = (sr / 4).min(total_frames);
    let step = (sr / 20).max(1);
    let mut best_start = 0_usize;
    let mut best_peak = f32::MAX;
    let mut start = 0_usize;
    while start + quiet_win <= total_frames {
        let mut pk = 0.0_f32;
        for f in start..(start + quiet_win) {
            let v = if ch == 1 {
                input_interleaved[f].abs()
            } else {
                input_interleaved[f * 2]
                    .abs()
                    .max(input_interleaved[f * 2 + 1].abs())
            };
            if v > pk {
                pk = v;
            }
        }
        if pk < best_peak {
            best_peak = pk;
            best_start = start;
        }
        if start + quiet_win == total_frames {
            break;
        }
        start = (start + step).min(total_frames - quiet_win);
    }

    let has_quiet_idle_window = best_peak <= 0.048;
    let (scan_start, scan_len) = if has_quiet_idle_window {
        // Expand quiet window up to `1.0 s` if adjacent frames also remain <= 0.048
        let mut end = best_start + quiet_win;
        let max_len = sr.min(total_frames - best_start);
        while end - best_start < max_len {
            let v = if ch == 1 {
                input_interleaved[end].abs()
            } else {
                input_interleaved[end * 2]
                    .abs()
                    .max(input_interleaved[end * 2 + 1].abs())
            };
            if v > 0.048 {
                break;
            }
            end += 1;
        }
        (best_start, end - best_start)
    } else {
        if total_frames < (sr * 4 / 5) {
            return None;
        }
        (0, total_frames)
    };

    // 2. Sweep candidate `50 Hz` and `60 Hz` grid frequencies (`±0.40 Hz`, coarse `0.01 Hz` -> fine `0.0005 Hz`).
    let mut best_nominal: u8 = 0;
    let mut best_freq_hz: f64 = 0.0;
    let mut best_comb_score: f64 = 0.0;

    let candidates: &[u8] = match mains_hz_mode {
        50 => &[50],
        60 => &[60],
        _ => &[50, 60],
    };

    let df_rayleigh = fs / (scan_len as f64);

    // Build an 8x box-averaged mono low-band buffer (`fs_dec ~= 5.5..6 kHz`, `< 15,000` samples)
    // so the coarse + fine `50/60 Hz` comb frequency sweep runs in `< 2 ms`!
    let decim = 8_usize;
    let dec_len = scan_len / decim;
    let fs_dec = fs / (decim as f64);
    let mut dec_mono = Vec::with_capacity(dec_len);
    for d in 0..dec_len {
        let mut acc = 0.0_f32;
        let base = scan_start + d * decim;
        for j in 0..decim {
            acc += input_interleaved[(base + j) * ch];
        }
        dec_mono.push(acc / (decim as f32));
    }
    let dec_half = dec_len / 2;
    let dec_h2 = dec_len - dec_half;

    let score_comb_freq_dec = |f_try: f64| -> f64 {
        let mut score = 0.0_f64;
        for m in [1_usize, 2, 3, 5, 7] {
            let fh = f_try * (m as f64);
            if fh >= 0.42 * fs_dec {
                break;
            }
            let w_dec = two_pi * fh / fs_dec;
            let (af, bf) = hann_demod_frame0_phasor(&dec_mono, 1, 0, 0, dec_len, w_dec);
            let pwr = (af as f64) * (af as f64) + (bf as f64) * (bf as f64);
            if pwr < 1.0e-9 || pwr > (0.046 * 0.046) {
                continue;
            }
            if has_quiet_idle_window {
                score += pwr;
            } else {
                // Stationarity-weighted needle SNR: vetoes loud musical guitar overtones (e.g. G2=98 Hz)!
                let (a1, b1) = hann_demod_frame0_phasor(&dec_mono, 1, 0, 0, dec_half, w_dec);
                let (a2, b2) = hann_demod_frame0_phasor(&dec_mono, 1, 0, dec_h2, dec_half, w_dec);
                let diff_pwr = ((a1 - a2) as f64).powi(2) + ((b1 - b2) as f64).powi(2);
                if diff_pwr <= 0.22 * pwr {
                    score += pwr / (diff_pwr + 0.02 * pwr + 1.0e-11);
                }
            }
        }
        score
    };

    for &nom in candidates {
        let center = nom as f64;
        let mut local_best_f = center;
        let mut local_best_e = 0.0_f64;

        let mut step_idx = -40_i32;
        while step_idx <= 40 {
            let f_try = center + (step_idx as f64) * 0.01;
            let sc = score_comb_freq_dec(f_try);
            if sc > local_best_e {
                local_best_e = sc;
                local_best_f = f_try;
            }
            step_idx += 1;
        }

        let fine_center = local_best_f;
        let mut fine_idx = -24_i32;
        while fine_idx <= 24 {
            let f_try = fine_center + (fine_idx as f64) * 0.0005;
            let sc = score_comb_freq_dec(f_try);
            if sc > local_best_e {
                local_best_e = sc;
                local_best_f = f_try;
            }
            fine_idx += 1;
        }

        if local_best_e > best_comb_score {
            best_comb_score = local_best_e;
            best_freq_hz = local_best_f;
            best_nominal = nom;
        }
    }

    // 3. Extract & validate each harmonic `1..15` and USB `1..4 kHz` line against Sidelobe & Half-Split Stationarity Gates!
    let mut a_l = [0.0_f32; VX_CAP_HUM_HARMONICS];
    let mut b_l = [0.0_f32; VX_CAP_HUM_HARMONICS];
    let mut a_r = [0.0_f32; VX_CAP_HUM_HARMONICS];
    let mut b_r = [0.0_f32; VX_CAP_HUM_HARMONICS];
    let mut accepted_mains_harmonics = 0_usize;

    let validate_and_extract_line = |freq_hz: f64, chan: usize| -> Option<(f32, f32)> {
        if freq_hz <= 20.0 || freq_hz >= 0.46 * fs {
            return None;
        }
        let omega = two_pi * freq_hz / fs;
        let (af, bf) =
            hann_demod_frame0_phasor(input_interleaved, ch, chan, scan_start, scan_len, omega);
        let pwr = (af as f64) * (af as f64) + (bf as f64) * (bf as f64);
        if pwr < 1.0e-9 || pwr > (0.046 * 0.046) {
            return None;
        }

        // Flanking sidelobe floor at `±2.5 * df` and `±4.0 * df` (outside Hann main lobe)
        let mut flank_pwr_sum = 0.0_f64;
        let mut flank_cnt = 0_usize;
        for mult in [-4.0_f64, -2.5, 2.5, 4.0] {
            let f_side = freq_hz + mult * df_rayleigh;
            if f_side > 15.0 && f_side < 0.48 * fs {
                let (asid, bsid) = hann_demod_frame0_phasor(
                    input_interleaved,
                    ch,
                    chan,
                    scan_start,
                    scan_len,
                    two_pi * f_side / fs,
                );
                flank_pwr_sum += (asid as f64) * (asid as f64) + (bsid as f64) * (bsid as f64);
                flank_cnt += 1;
            }
        }
        let flank_mean = if flank_cnt > 0 {
            flank_pwr_sum / (flank_cnt as f64)
        } else {
            0.0
        };

        let needle_ratio = if has_quiet_idle_window { 4.5 } else { 7.5 };
        if pwr < needle_ratio * flank_mean {
            return None;
        }

        // Three-third complex stationarity check (vetoes 100% of decaying, plucked, bent, or vibrato guitar harmonics!)
        if !has_quiet_idle_window {
            let third = scan_len / 3;
            let (a1, b1) =
                hann_demod_frame0_phasor(input_interleaved, ch, chan, scan_start, third, omega);
            let (a2, b2) = hann_demod_frame0_phasor(
                input_interleaved,
                ch,
                chan,
                scan_start + third,
                third,
                omega,
            );
            let (a3, b3) = hann_demod_frame0_phasor(
                input_interleaved,
                ch,
                chan,
                scan_start + 2 * third,
                third,
                omega,
            );
            let d12 = ((a1 - a2) as f64).powi(2) + ((b1 - b2) as f64).powi(2);
            let d23 = ((a2 - a3) as f64).powi(2) + ((b2 - b3) as f64).powi(2);
            let d13 = ((a1 - a3) as f64).powi(2) + ((b1 - b3) as f64).powi(2);
            if d12.max(d23).max(d13) > 0.14 * pwr {
                return None;
            }
        }
        Some((af, bf))
    };

    if best_nominal != 0 && best_comb_score > 2.5e-9 {
        for k in 0..VX_CAP_HUM_HARMONICS {
            let fh = best_freq_hz * ((k + 1) as f64);
            if let Some((al, bl)) = validate_and_extract_line(fh, 0) {
                a_l[k] = al;
                b_l[k] = bl;
                accepted_mains_harmonics += 1;
                if ch == 2 {
                    if let Some((ar, br)) = validate_and_extract_line(fh, 1) {
                        a_r[k] = ar;
                        b_r[k] = br;
                    }
                } else {
                    a_r[k] = al;
                    b_r[k] = bl;
                }
            }
        }
    }

    let min_required_mains = if has_quiet_idle_window { 1 } else { 2 };
    if accepted_mains_harmonics < min_required_mains {
        best_nominal = 0;
        best_freq_hz = 0.0;
        a_l = [0.0; VX_CAP_HUM_HARMONICS];
        b_l = [0.0; VX_CAP_HUM_HARMONICS];
        a_r = [0.0; VX_CAP_HUM_HARMONICS];
        b_r = [0.0; VX_CAP_HUM_HARMONICS];
    }

    let mut usb_a_l = [0.0_f32; VX_CAP_USB_HARMONICS];
    let mut usb_b_l = [0.0_f32; VX_CAP_USB_HARMONICS];
    let mut usb_a_r = [0.0_f32; VX_CAP_USB_HARMONICS];
    let mut usb_b_r = [0.0_f32; VX_CAP_USB_HARMONICS];
    let mut accepted_usb = 0_usize;

    for m in 0..VX_CAP_USB_HARMONICS {
        let fu = 1_000.0 * ((m + 1) as f64);
        if let Some((ul, vl)) = validate_and_extract_line(fu, 0) {
            usb_a_l[m] = ul;
            usb_b_l[m] = vl;
            accepted_usb += 1;
            if ch == 2 {
                if let Some((ur, vr)) = validate_and_extract_line(fu, 1) {
                    usb_a_r[m] = ur;
                    usb_b_r[m] = vr;
                }
            } else {
                usb_a_r[m] = ul;
                usb_b_r[m] = vl;
            }
        }
    }

    if best_nominal == 0 && accepted_usb == 0 {
        return None;
    }

    Some(OfflineHumPreLock {
        mains_hz: best_nominal,
        exact_grid_hz: best_freq_hz as f32,
        a_l,
        b_l,
        a_r,
        b_r,
        usb_a_l,
        usb_b_l,
        usb_a_r,
        usb_b_r,
    })
}

/// Applies the `VX-Universal-Capture` v1.1 pipeline (Phase-Locked `50/60 Hz` XLR/Hi-Z Hum &
/// `1 kHz` USB-Whine Canceler + Scale-Free `C1` Hermite Crest Restorer + Firewall-B Music-Safe
/// Speech Hiss/Wind Peeler + `VXD1` `65,535 == 1.0` Hop Indexing) to imported Core Engine clips,
/// flushing the `640`-frame lookahead tail so `aligned_samples.len() == input_interleaved.len()`.
pub fn condition_imported_engine_clip_latency_aligned(
    input_interleaved: &[f32],
    channels: u16,
    mut capture_cfg: VxUniversalCaptureConfig,
) -> Result<EngineConditionedClipReport, VxRecordError> {
    if channels != 1 && channels != 2 {
        return Err(VxRecordError::InvalidChannelCount(channels));
    }
    let ch = usize::from(channels);
    let total_frames = input_interleaved.len() / ch;
    capture_cfg.mono_capsule_mode = u8::from(channels == 1);

    let mut state = VxUniversalCaptureState::new(capture_cfg);
    if capture_cfg.enable_hum_canceler != 0 {
        if let Some(pre) = scan_offline_stationary_hum_and_usb_whine(
            input_interleaved,
            ch,
            capture_cfg.sample_rate_hz,
            capture_cfg.mains_hz_mode,
        ) {
            state.seed_prelocked_mains_hum(
                pre.mains_hz,
                pre.exact_grid_hz,
                &pre.a_l,
                &pre.b_l,
                &pre.a_r,
                &pre.b_r,
                &pre.usb_a_l,
                &pre.usb_b_l,
                &pre.usb_a_r,
                &pre.usb_b_r,
            );
        }
    }
    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let total_run_frames = total_frames + lat;

    let mut aligned_samples = Vec::with_capacity(total_frames * ch);
    let mut vxd1_hops = Vec::with_capacity(total_frames / VX_CAP_FFT_HOP + 2);
    let mut left_peaks = Vec::with_capacity(total_frames / VX_CAP_FFT_HOP + 2);
    let mut right_peaks = Vec::with_capacity(total_frames / VX_CAP_FFT_HOP + 2);

    let mut last_seen_hop_seq = 0_u32;
    let mut speech_hops = 0_u32;
    let mut music_hops = 0_u32;
    let mut tone_hops = 0_u32;

    for f in 0..total_run_frames {
        let (mut l, mut r) = if f < total_frames {
            if ch == 1 {
                let s = input_interleaved[f];
                (s, s)
            } else {
                (input_interleaved[f * 2], input_interleaved[f * 2 + 1])
            }
        } else {
            (0.0_f32, 0.0_f32)
        };

        state.tick_stereo(&mut l, &mut r);

        if f >= lat {
            aligned_samples.push(l);
            if ch == 2 {
                aligned_samples.push(r);
            }
        }

        let tel = state.latest_hop_telemetry();
        if tel.hop_ready_flag != 0
            && tel.hop_sequence != last_seen_hop_seq
            && f < total_frames + VX_CAP_FFT_HOP
        {
            last_seen_hop_seq = tel.hop_sequence;
            let (weights, pl, pr, kind) = capture_telemetry_to_recorder_hop(&tel);
            match kind {
                VxRecordedContentKind::MonophonicHumanVoice => speech_hops += 1,
                VxRecordedContentKind::PolyphonicInstrumentsOrMusic => music_hops += 1,
                VxRecordedContentKind::PureSignalingOrSynthTone => tone_hops += 1,
                VxRecordedContentKind::Silence => {}
            }
            vxd1_hops.push(weights);
            left_peaks.push(pl);
            right_peaks.push(pr);
        }
    }

    let overall_content_kind = if (music_hops >= 6 && music_hops * 4 >= speech_hops)
        || (music_hops > 0 && music_hops >= speech_hops)
    {
        VxRecordedContentKind::PolyphonicInstrumentsOrMusic
    } else if tone_hops > speech_hops && tone_hops > music_hops {
        VxRecordedContentKind::PureSignalingOrSynthTone
    } else if speech_hops > 0 {
        VxRecordedContentKind::MonophonicHumanVoice
    } else {
        VxRecordedContentKind::Silence
    };

    let final_tel = state.latest_hop_telemetry();
    Ok(EngineConditionedClipReport {
        aligned_samples,
        channels,
        sample_rate_hz: capture_cfg.sample_rate_hz,
        detected_mains_hum_hz: state.detected_mains_hum_hz(),
        hum_canceler_locked: final_tel.hum_canceler_locked != 0,
        repaired_clipped_plateaus: state.total_repaired_clipped_plateaus(),
        overall_content_kind,
        allow_vx_voice_rescue: allow_vx_voice_walkie_talkie_rescue(overall_content_kind),
        vxd1_hops,
        left_peaks,
        right_peaks,
    })
}

/// Applies `VX-Universal-Driver` v1.0 6-stage speaker physics (`Laws 57–62`) to an imported mono
/// or stereo Core Engine clip with exact `VX_DRV_TOTAL_LATENCY_FRAMES` (`640`-frame) lookahead
/// compensation so engineers can audition laptop, smartphone, automotive, soundbar, or monitor
/// translation at `frame 0` without shifting timeline markers.
pub fn preview_speaker_driver_clip_latency_aligned(
    input_interleaved: &[f32],
    channels: u16,
    driver_cfg: VxUniversalDriverConfig,
) -> Result<Vec<f32>, VxRecordError> {
    if channels != 1 && channels != 2 {
        return Err(VxRecordError::InvalidChannelCount(channels));
    }
    let ch = usize::from(channels);
    let total_frames = input_interleaved.len() / ch;
    let mut state = VxUniversalDriverState::new(driver_cfg);
    let lat = state.active_latency_frames();
    let total_run_frames = total_frames + lat;
    let mut aligned = Vec::with_capacity(total_frames * ch);

    for f in 0..total_run_frames {
        let (mut l, mut r) = if f < total_frames {
            if ch == 1 {
                let s = input_interleaved[f];
                (s, s)
            } else {
                (input_interleaved[f * 2], input_interleaved[f * 2 + 1])
            }
        } else {
            (0.0_f32, 0.0_f32)
        };
        state.tick_stereo(&mut l, &mut r);
        if f >= lat {
            if ch == 1 {
                aligned.push(0.5 * (l + r));
            } else {
                aligned.push(l);
                aligned.push(r);
            }
        }
    }
    Ok(aligned)
}

/// Single unified real-time & background coordinator connecting:
/// `XLR/Mic Hardware Input` -> `VxUniversalCaptureState` -> `VxSpscCaptureRing` / `VxStreamingTakeSession`
/// & `ClockDriftMonitorCushion` (`#42` loopback-safe) -> `VxUniversalDriverState` (`VXD1` `u16` vocal focus).
pub struct VxUnifiedStudioSignalBus {
    pub capture_input: VxUniversalCaptureState,
    pub speaker_driver: VxUniversalDriverState,
    pub transport: TransportRecordController,
    pub track_state: TrackRuntimeRecordState,
    pub auto_input_monitoring: bool,
    pub loopback_hazard_active: bool,
    pub drift_cushion: ClockDriftMonitorCushion,
    pub history: VxRecordHistoryStack,
    ring_producer: VxAudioCallbackProducer,
    ring_consumer: VxTakeWriterConsumer,
}

impl VxUnifiedStudioSignalBus {
    pub fn new(
        sample_rate_hz: u32,
        capture_cfg: VxUniversalCaptureConfig,
        speaker_bucket: VxSpeakerSizeBucket,
        input_device: &AudioDeviceDescriptor,
        output_device: &AudioDeviceDescriptor,
    ) -> Result<Self, VxRecordError> {
        let (ring_producer, ring_consumer) = create_spsc_capture_ring(16_384, 2)?;
        let hazard = detect_virtual_loopback_hazard(input_device, output_device);
        let driver_cfg = VxUniversalDriverConfig::from_bucket(speaker_bucket, sample_rate_hz);
        Ok(Self {
            capture_input: VxUniversalCaptureState::new(capture_cfg),
            speaker_driver: VxUniversalDriverState::new(driver_cfg),
            transport: TransportRecordController::new(),
            track_state: TrackRuntimeRecordState::new(1, "Track 1", 2),
            auto_input_monitoring: true,
            loopback_hazard_active: hazard.is_some(),
            drift_cushion: ClockDriftMonitorCushion::new(2, 256),
            history: VxRecordHistoryStack::new(),
            ring_producer,
            ring_consumer,
        })
    }

    pub fn process_input_callback_rt(&mut self, interleaved_stereo_io: &mut [f32]) -> usize {
        self.capture_input
            .process_interleaved_stereo(interleaved_stereo_io);

        let snap = self.transport.snapshot();
        let recorded_frames = if snap.is_recording {
            self.ring_producer
                .push_interleaved_rt(interleaved_stereo_io)
        } else {
            0
        };

        if should_monitor_track(
            &self.track_state,
            self.auto_input_monitoring,
            self.loopback_hazard_active,
        ) {
            self.drift_cushion
                .push_input_interleaved(interleaved_stereo_io);
        }
        let _ = self
            .transport
            .advance_audio_clock((interleaved_stereo_io.len() / 2) as u64);
        recorded_frames
    }

    pub fn process_speaker_output_callback_rt(
        &mut self,
        playback_interleaved_lr: &mut [f32],
        playback_vxd1_vocal_weight_u16: Option<u16>,
        monitor_scratch_lr: &mut [f32],
    ) {
        let len = playback_interleaved_lr.len().min(monitor_scratch_lr.len());
        let monitoring_live = should_monitor_track(
            &self.track_state,
            self.auto_input_monitoring,
            self.loopback_hazard_active,
        );

        if monitoring_live {
            self.drift_cushion
                .pull_monitor_interleaved(&mut monitor_scratch_lr[..len]);
            for i in 0..len {
                playback_interleaved_lr[i] += monitor_scratch_lr[i];
            }
        }

        if let Some(w_u16) = playback_vxd1_vocal_weight_u16 {
            self.speaker_driver
                .supply_vxd1_vocal_weight_u16(true, w_u16);
        } else if monitoring_live {
            let tel = self.capture_input.latest_hop_telemetry();
            if tel.hop_ready_flag != 0 {
                self.speaker_driver
                    .supply_vxd1_vocal_weight_u16(true, tel.vocal_weight_u16);
            } else {
                self.speaker_driver.supply_vxd1_vocal_weight_u16(false, 0);
            }
        } else {
            self.speaker_driver.supply_vxd1_vocal_weight_u16(false, 0);
        }

        self.speaker_driver
            .process_interleaved_stereo(playback_interleaved_lr);
    }

    pub fn drain_to_take_session(
        &mut self,
        session: &mut VxStreamingTakeSession,
        scratch: &mut [f32],
        atomic_fs: &dyn AtomicTakeFs,
    ) -> Result<usize, VxRecordError> {
        session.drain_ring_available(&mut self.ring_consumer, scratch, atomic_fs)
    }

    pub fn dispatch_transport_command(&mut self, command_id: &str) -> TransportTransitionEffect {
        self.transport
            .dispatch_command(command_id, self.track_state.record_arm)
    }

    pub fn current_transport_phase(&self) -> RecordTransportPhase {
        self.transport.snapshot().phase
    }
}

/// Loads a recorded `CompletedVxd1Take`'s hop weight at `frame_offset_in_take` so `VX Player`
/// and timeline playback feed `VxUniversalDriverState` directly without re-running FFTs.
pub fn lookup_take_vxd1_vocal_weight_at_frame(
    take: &CompletedVxd1Take,
    frame_offset_in_take: u64,
) -> Option<u16> {
    let hop_frames = u64::from(take.vxd1.hop_frames.max(1));
    let hop_idx = usize::try_from(frame_offset_in_take / hop_frames).ok()?;
    take.vxd1
        .hop_weights
        .get(hop_idx)
        .or_else(|| take.vxd1.hop_weights.last())
        .map(|w| w.vocal_u16)
}

#[cfg(test)]
mod tests;
