// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! True 2-channel stereo `rodio` playback routing (`TrueStereo`, `SoloTargetToCenter` headphone-safe
//! soloing, `MonoSumCheck`, and 2-D `[hz_lo..hz_hi]` `Play Box Only` band-pass audition).

use crate::app_session::stereo_planes::{ChannelDomain, ChannelEditTarget, StereoMonitorRoute};
use crate::visualization_stereo::ORTHONORMAL_MS_SCALE;

#[inline]
fn sanitize_audio_sample(x: f32) -> f32 {
    if x.is_finite() && f64::from(x).abs() >= 1.0e-15 {
        x.clamp(-2.0, 2.0)
    } else {
        0.0
    }
}

/// Zero-allocation-per-sample 2-pole RBJ band-pass filter isolating `[min_hz..max_hz]` for `Play Box Only`.
pub fn isolate_band_slice_in_place(
    samples: &mut [f32],
    sample_rate: u32,
    min_hz: f64,
    max_hz: f64,
) {
    if samples.is_empty() || !min_hz.is_finite() || !max_hz.is_finite() {
        return;
    }
    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    let nyq = (sr * 0.48).max(40.0);
    let flo = min_hz.min(max_hz).clamp(20.0, nyq - 1.0);
    let fhi = max_hz.max(min_hz).clamp(flo + 1.0, nyq);
    if flo <= 25.0 && fhi >= nyq - 5.0 {
        return;
    }
    let f0 = (flo * fhi).sqrt().clamp(20.0, nyq);
    let bw_oct = (fhi / flo).log2().max(0.15);
    let w0 = std::f64::consts::TAU * f0 / sr;
    let sin_w0 = w0.sin();
    let cos_w0 = w0.cos();
    let alpha = if sin_w0.abs() > 1.0e-9 {
        let arg = (std::f64::consts::LN_2 * 0.5 * bw_oct * w0 / sin_w0).clamp(-20.0, 20.0);
        let a = sin_w0 * arg.sinh();
        if a.is_finite() {
            a
        } else {
            0.0
        }
    } else {
        0.0
    };
    let a0 = 1.0 + alpha;
    let b0 = alpha / a0;
    let b2 = -alpha / a0;
    let a1 = (-2.0 * cos_w0) / a0;
    let a2 = (1.0 - alpha) / a0;

    let (mut x1, mut x2, mut y1, mut y2) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for s in samples.iter_mut() {
        let x0 = f64::from(sanitize_audio_sample(*s));
        let y0 = b0 * x0 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = if y0.is_finite() && y0.abs() >= 1.0e-15 {
            y0.clamp(-2.0, 2.0)
        } else {
            0.0
        };
        *s = y1 as f32;
    }
}

/// Build an interleaved 2-channel `[L0, R0, L1, R1, ...]` `rodio` playback buffer honoring
/// `StereoMonitorRoute` and optional `[hz_lo, hz_hi]` band-pass box audition + `4 ms` edge fades.
#[allow(clippy::too_many_arguments)]
pub fn build_routed_interleaved_stereo_slice(
    sample_rate: u32,
    left_full: &[f32],
    right_full: Option<&[f32]>,
    start_sample: usize,
    end_sample: Option<usize>,
    domain: ChannelDomain,
    target: ChannelEditTarget,
    route: StereoMonitorRoute,
    band_hz: Option<[f64; 2]>,
) -> Vec<f32> {
    let total = right_full.map_or(left_full.len(), |r| left_full.len().min(r.len()));
    if total == 0 {
        return vec![0.0_f32; 2];
    }
    let s0 = start_sample.min(total.saturating_sub(1));
    let s1 = end_sample.unwrap_or(total).clamp(s0 + 1, total);
    let len = s1 - s0;

    let mut ch_l: Vec<f32> = left_full[s0..s1]
        .iter()
        .map(|&v| sanitize_audio_sample(v))
        .collect();
    let mut ch_r: Vec<f32> = match right_full {
        Some(r) => r[s0..s1]
            .iter()
            .map(|&v| sanitize_audio_sample(v))
            .collect(),
        None => ch_l.clone(),
    };

    if let Some([f0, f1]) = band_hz {
        isolate_band_slice_in_place(&mut ch_l, sample_rate, f0, f1);
        isolate_band_slice_in_place(&mut ch_r, sample_rate, f0, f1);
    }

    let fade =
        ((f64::from(sample_rate.clamp(8_000, 384_000)) * 0.004).round() as usize).min(len / 3);
    let mut interleaved = Vec::with_capacity(len.saturating_mul(2));
    for i in 0..len {
        let l = f64::from(ch_l[i]);
        let r = f64::from(ch_r[i]);
        let (out_l, out_r) = match route {
            StereoMonitorRoute::MonoSumCheck => {
                let mono = (l + r) * ORTHONORMAL_MS_SCALE;
                (mono, mono)
            }
            StereoMonitorRoute::SoloTargetToCenter => match (domain, target) {
                (ChannelDomain::LeftRight, ChannelEditTarget::LeftOrMidOnly) => (l, l),
                (ChannelDomain::LeftRight, ChannelEditTarget::RightOrSideOnly) => (r, r),
                (ChannelDomain::MidSideOrthonormal, ChannelEditTarget::LeftOrMidOnly) => {
                    let mid = (l + r) * ORTHONORMAL_MS_SCALE;
                    (mid, mid)
                }
                (ChannelDomain::MidSideOrthonormal, ChannelEditTarget::RightOrSideOnly) => {
                    let side = (l - r) * ORTHONORMAL_MS_SCALE;
                    (side, side)
                }
                (ChannelDomain::MonoSum, _) => {
                    let mono = (l + r) * ORTHONORMAL_MS_SCALE;
                    (mono, mono)
                }
                _ => (l, r),
            },
            StereoMonitorRoute::TrueStereo => match domain {
                ChannelDomain::MonoSum => {
                    let mono = (l + r) * ORTHONORMAL_MS_SCALE;
                    (mono, mono)
                }
                _ => (l, r),
            },
        };
        let env = if fade > 0 && i < fade {
            (i as f64) / (fade as f64)
        } else if fade > 0 && (len - 1 - i) < fade {
            ((len - 1 - i) as f64) / (fade as f64)
        } else {
            1.0
        };
        interleaved.push((out_l * env) as f32);
        interleaved.push((out_r * env) as f32);
    }
    interleaved
}

#[cfg(feature = "playback")]
impl crate::platform::AudioPlayback {
    /// Starts true 2-channel stereo (`L/R`, headphone-safe `Center Solo`, `Mono Check`, and optional
    /// 2-D `[hz_lo..hz_hi]` `Play Box Only` band-isolated) `rodio` playback.
    #[allow(clippy::too_many_arguments)]
    pub fn play_routed_stereo_slice(
        sample_rate: u32,
        left_samples: &[f32],
        right_samples: Option<&[f32]>,
        start_sample: usize,
        end_sample: Option<usize>,
        started_at: f64,
        domain: ChannelDomain,
        target: ChannelEditTarget,
        route: StereoMonitorRoute,
        band_hz: Option<[f64; 2]>,
    ) -> std::result::Result<Self, String> {
        let safe_rate = sample_rate.clamp(8_000, 384_000);
        let interleaved = build_routed_interleaved_stereo_slice(
            safe_rate,
            left_samples,
            right_samples,
            start_sample,
            end_sample,
            domain,
            target,
            route,
            band_hz,
        );
        let safe_started_at = if started_at.is_finite() {
            started_at.max(0.0)
        } else {
            0.0
        };
        let (sink, shutdown_tx, owner) = spawn_stereo_rodio_sink(safe_rate, interleaved)?;
        Ok(Self {
            sink: Some(sink),
            shutdown_tx: Some(shutdown_tx),
            stream_owner: Some(owner),
            started_at: safe_started_at,
        })
    }
}

/// Spawn a 2-channel stereo `rodio` output thread returning `(Sink, SyncSender<()>, JoinHandle<()>)`.
#[cfg(feature = "playback")]
pub fn spawn_stereo_rodio_sink(
    safe_rate: u32,
    interleaved: Vec<f32>,
) -> Result<
    (
        rodio::Sink,
        std::sync::mpsc::SyncSender<()>,
        std::thread::JoinHandle<()>,
    ),
    String,
> {
    let (init_tx, init_rx) =
        std::sync::mpsc::sync_channel::<std::result::Result<rodio::Sink, String>>(1);
    let (shutdown_tx, shutdown_rx) = std::sync::mpsc::sync_channel::<()>(1);
    let owner = std::thread::Builder::new()
        .name("vectracraft-stereo-stream".to_owned())
        .spawn(move || {
            let init_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let (stream, handle) =
                    rodio::OutputStream::try_default().map_err(|e| format!("{e}"))?;
                let sink = rodio::Sink::try_new(&handle).map_err(|e| format!("{e}"))?;
                sink.append(rodio::buffer::SamplesBuffer::new(2, safe_rate, interleaved));
                Ok::<(rodio::OutputStream, rodio::Sink), String>((stream, sink))
            }));
            match init_result {
                Ok(Ok((stream, sink))) => {
                    if init_tx.send(Ok(sink)).is_ok() {
                        let _ = shutdown_rx.recv();
                    }
                    drop(stream);
                }
                Ok(Err(err)) => {
                    let _ = init_tx.send(Err(err));
                }
                Err(_) => {
                    let _ = init_tx.send(Err(
                        "Stereo audio output driver panicked during initialization".to_owned(),
                    ));
                }
            }
        })
        .map_err(|e| format!("failed to spawn stereo stream thread: {e}"))?;

    match init_rx.recv() {
        Ok(Ok(sink)) => Ok((sink, shutdown_tx, owner)),
        Ok(Err(err)) => {
            let _ = owner.join();
            Err(err)
        }
        Err(_) => {
            let _ = owner.join();
            Err("Stereo audio output stream thread exited unexpectedly".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_solo_routes_targeted_channel_to_both_ears_and_band_isolates_marquee() {
        let sr = 48_000_u32;
        let n = 4_800_usize;
        let left: Vec<f32> = (0..n)
            .map(|i| 0.5 * (std::f32::consts::TAU * 200.0 * i as f32 / sr as f32).sin())
            .collect();
        let right: Vec<f32> = (0..n)
            .map(|i| 0.5 * (std::f32::consts::TAU * 4_000.0 * i as f32 / sr as f32).sin())
            .collect();

        let solo_r = build_routed_interleaved_stereo_slice(
            sr,
            &left,
            Some(&right),
            0,
            Some(n),
            ChannelDomain::LeftRight,
            ChannelEditTarget::RightOrSideOnly,
            StereoMonitorRoute::SoloTargetToCenter,
            None,
        );
        assert_eq!(solo_r.len(), n * 2);
        for pair in solo_r.as_chunks::<2>().0 {
            assert!((pair[0] - pair[1]).abs() < 1.0e-7);
        }

        let band_true = build_routed_interleaved_stereo_slice(
            sr,
            &left,
            Some(&right),
            0,
            Some(n),
            ChannelDomain::LeftRight,
            ChannelEditTarget::StereoLinked,
            StereoMonitorRoute::TrueStereo,
            Some([3_000.0, 5_000.0]),
        );
        let (mut e_l, mut e_r) = (0.0_f64, 0.0_f64);
        for pair in band_true.as_chunks::<2>().0.iter().skip(400) {
            e_l += f64::from(pair[0]).powi(2);
            e_r += f64::from(pair[1]).powi(2);
        }
        assert!(e_r > e_l * 25.0);
    }
}
