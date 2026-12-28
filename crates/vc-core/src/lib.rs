// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! VectraCraft core provenance, DSP, attack-guard, and modal continuation leaf crate.
//! Invariants: zero source PCM in packets; zero non-test `.unwrap()`/`.expect()`; `docs/MATH_SPEC.md` §0, Law 3, Law 18.

#![forbid(unsafe_code)]

pub mod dsp;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[inline]
pub fn valid_rate(rate: u32) -> bool {
    (8_000..=384_000).contains(&rate)
}

/// Cooperative cancellation token passed into cancellable DSP and analysis jobs.
#[derive(Clone, Debug, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Pure Rust SHA-256 provenance digest; zero subprocesses or panicking unwraps.
pub mod digest {
    pub fn sha256(bytes: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let len = bytes.len();
        let blocks = (len + 9).div_ceil(64);
        for block in 0..blocks {
            let mut raw = [0u8; 64];
            for (i, v) in raw.iter_mut().enumerate() {
                let pos = block * 64 + i;
                *v = if pos < len {
                    bytes[pos]
                } else if pos == len {
                    0x80
                } else {
                    0
                };
            }
            if block == blocks - 1 {
                raw[56..].copy_from_slice(&(len as u64 * 8).to_be_bytes());
            }
            let mut w = [0u32; 64];
            for (i, slot) in w.iter_mut().enumerate().take(16) {
                let base = 4 * i;
                *slot =
                    u32::from_be_bytes([raw[base], raw[base + 1], raw[base + 2], raw[base + 3]]);
            }
            for i in 16..64 {
                let a = w[i - 15];
                let b = w[i - 2];
                let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
                let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ (!e & g);
                let t1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            for (v, q) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
                *v = v.wrapping_add(q);
            }
        }
        h.iter().map(|v| format!("{v:08x}")).collect()
    }
}

/// Short-time energy evidence (never reference samples) for quiet entrances.
pub mod attack_guard {
    use crate::{valid_rate, Result};
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct AttackEvidence {
        start_sample: usize,
        samples_per_block: usize,
        pre_rms: Vec<f64>,
        entry_rms: Vec<f64>,
        peak_rms: f64,
    }

    fn sq(x: f32) -> f64 {
        f64::from(x).powi(2)
    }
    fn rms(x: &[f32]) -> f64 {
        if x.is_empty() {
            return 0.0;
        }
        let max_abs = x
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .map(|v| f64::from(v).abs())
            .fold(0.0_f64, f64::max);
        if max_abs == 0.0 {
            return 0.0;
        }
        let mean_sq = x
            .iter()
            .map(|&v| {
                if v.is_finite() {
                    (f64::from(v) / max_abs).powi(2)
                } else {
                    0.0
                }
            })
            .sum::<f64>()
            / (x.len() as f64);
        max_abs * mean_sq.sqrt()
    }
    fn peak(x: &[f64]) -> f64 {
        x.iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(0.0, f64::max)
    }
    fn norm2(x: &[f64]) -> f64 {
        x.iter()
            .map(|&v| if v.is_finite() { v * v } else { 0.0 })
            .sum()
    }

    pub fn measure_quiet_attacks(x: &[f32], rate: u32) -> Result<Vec<AttackEvidence>> {
        if !valid_rate(rate) || x.iter().any(|v| !v.is_finite()) {
            return Err("Invalid attack measurement input".into());
        }
        let h = (f64::from(rate) * 0.001).round_ties_even() as usize;
        let e: Vec<_> = x.chunks_exact(h).map(rms).collect();
        let mut out: Vec<AttackEvidence> = Vec::new();
        let global = peak(&e);
        if e.len() < 48 || global == 0. {
            return Ok(out);
        }
        for i in 24..e.len() - 24 {
            if out.last().is_some_and(|a| i * h - a.start_sample < 48 * h) {
                continue;
            }
            let now = peak(&e[i..i + 25]);
            if now < 0.015 * global || !(e[i - 1] < 0.05 * now && e[i] >= 0.05 * now) {
                continue;
            }
            if norm2(&e[i - 20..i]) > 0.16_f64.powi(2) * norm2(&e[i..i + 25])
                || peak(&e[i - 6..i]) > 0.06 * now
            {
                continue;
            }
            out.push(AttackEvidence {
                start_sample: i * h,
                samples_per_block: h,
                pre_rms: e[i - 20..i].to_vec(),
                entry_rms: e[i..(i + 48).min(e.len())].to_vec(),
                peak_rms: global,
            });
        }
        Ok(out)
    }

    pub fn validate_for_len(samples: usize, events: &[AttackEvidence]) -> Result<()> {
        let h = events.first().map(|ev| ev.samples_per_block);
        if events.iter().any(|ev| {
            let b = ev.samples_per_block;
            !(8..=384).contains(&b)
                || Some(b) != h
                || ev.start_sample > samples
                || !ev.start_sample.is_multiple_of(b)
                || ev.pre_rms.len() != 20
                || ev.pre_rms.len() * b > ev.start_sample
                || ev.entry_rms.len() > 48
                || !ev.peak_rms.is_finite()
                || ev.peak_rms < 0.
                || ev
                    .pre_rms
                    .iter()
                    .chain(&ev.entry_rms)
                    .any(|v| !v.is_finite() || *v < 0.)
        }) {
            return Err("Invalid quiet-attack evidence".into());
        }
        Ok(())
    }

    fn validate(input: &[f32], events: &[AttackEvidence]) -> Result<()> {
        if input.iter().any(|v| !v.is_finite()) {
            return Err("Invalid quiet-attack evidence".into());
        }
        validate_for_len(input.len(), events)
    }

    /// Unity-bounded pre-attack gain curve shared across all synthesized layers.
    pub fn pre_attack_gain(mix: &[f32], events: &[AttackEvidence]) -> Result<Vec<f32>> {
        validate(mix, events)?;
        let mut gain = vec![1_f32; mix.len()];
        for ev in events {
            let h = ev.samples_per_block;
            let len = ev.pre_rms.len() * h;
            let start = ev.start_sample - len;
            let knots: Vec<_> = mix[start..ev.start_sample]
                .chunks_exact(h)
                .zip(&ev.pre_rms)
                .enumerate()
                .map(|(k, (x, c))| {
                    (
                        (k as f64 + 0.5) * h as f64,
                        ((1.4 * c + 1e-7) / rms(x).max(1e-12)).min(1.),
                    )
                })
                .collect();
            let Some(&(_, last_gain)) = knots.last() else {
                continue;
            };
            let ramp = len as f64 - (0.25 * h as f64).min((0.15 * h as f64).max(1.));
            let mut points = vec![(0., 1.)];
            points.extend_from_slice(&knots);
            points.push((ramp, last_gain));
            points.push((len as f64, 1.));
            let mut k = 0;
            for (i, g) in gain[start..ev.start_sample].iter_mut().enumerate() {
                let t = i as f64;
                while t > points[k + 1].0 {
                    k += 1;
                }
                let (a, x) = points[k];
                let (b, y) = points[k + 1];
                let interp_g = if (b - a).abs() > 1.0e-12 {
                    x + (y - x) * (t - a) / (b - a)
                } else {
                    y
                };
                if interp_g.is_finite() {
                    *g = g.min(interp_g.clamp(0.0, 1.0) as f32);
                }
            }
        }
        Ok(gain)
    }

    /// Restores low-level entry detail with one gain curve shared by all layers.
    pub fn quiet_entry_gain(mix: &[f32], events: &[AttackEvidence]) -> Result<Vec<f32>> {
        validate(mix, events)?;
        let mut gain = vec![1_f32; mix.len()];
        let Some(first) = events.first() else {
            return Ok(gain);
        };
        let h = first.samples_per_block;
        let scale = mix.chunks_exact(h).map(rms).fold(0., f64::max);
        let ramp = (0.12 * h as f64).round_ties_even().max(1.) as usize;
        let ramp_position = |i: usize| (i as f64 / ramp as f64).min(1.);
        for ev in events {
            let n = ev.entry_rms.len();
            if n == 0 || ev.peak_rms == 0. || n * h > mix.len() - ev.start_sample {
                continue;
            }
            let tail = n.min(8);
            let mut prev = 1.;
            for (k, &reference) in ev.entry_rms.iter().enumerate() {
                let start = ev.start_sample + k * h;
                let block = &mix[start..start + h];
                let frac = reference / ev.peak_rms;
                let mut strength = ((0.20 - frac) / 0.08).clamp(0., 1.);
                if k >= n - tail && tail > 1 {
                    strength *= (n - 1 - k) as f64 / (tail - 1) as f64;
                }
                let desired = h as f64
                    * ((1. - strength) * rms(block).powi(2) + strength * (frac * scale).powi(2));
                let (mut a, mut b, mut c) = (0., 0., 0.);
                for (i, &y) in block.iter().enumerate() {
                    let u = ramp_position(i);
                    let p = (1. - u) * prev;
                    a += sq(y) * u * u;
                    b += sq(y) * u * p;
                    c += sq(y) * p * p;
                }
                let end = if !a.is_finite()
                    || !b.is_finite()
                    || !c.is_finite()
                    || !desired.is_finite()
                    || a < 1e-14
                    || strength == 0.
                {
                    1.
                } else {
                    let cand = ((b * b + a * (desired - c)).max(0.).sqrt() - b) / a;
                    if cand.is_finite() {
                        cand.clamp(0.22, 5.)
                    } else {
                        1.
                    }
                };
                for (j, g) in gain[start..start + h].iter_mut().enumerate() {
                    let u = ramp_position(j);
                    *g = (prev * (1. - u) + end * u) as f32;
                }
                prev = end;
            }
        }
        Ok(gain)
    }
}

/// Prefix-only modal release prediction; hidden future samples never enter fit (`docs/MATH_SPEC.md` Law 18).
pub mod continuation {
    use crate::{dsp, Result};
    use serde::{Deserialize, Serialize};
    use std::f64::consts::TAU;

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Mode {
        pub hz: f64,
        pub amplitude_at_cut: f64,
        pub decay_time_s: f64,
        pub fit_db: f64,
    }

    pub fn extract(prefix: &[f32], rate: u32) -> Result<Vec<Mode>> {
        if !crate::valid_rate(rate) || prefix.iter().any(|v| !v.is_finite()) {
            return Err("Invalid continuation prefix".into());
        }
        let l = (0.064 * rate as f64).round() as usize;
        let w = (0.016 * rate as f64).round() as usize;
        if l == 0 || w == 0 || prefix.len() < 2 * l {
            return Ok(vec![]);
        }
        let prev: Vec<_> = prefix[prefix.len() - l..]
            .iter()
            .map(|v| *v as f64)
            .collect();
        if prev.iter().map(|v| v.abs()).fold(0., f64::max) < 2e-5
            || dsp::rms(&prev[l - w..]) > 0.85 * dsp::rms(&prev[..w])
        {
            return Ok(vec![]);
        }
        let window = dsp::hann(l);
        let sum: f64 = window.iter().sum();
        let fft = 4 * l.next_power_of_two();
        let mut spectrum = dsp::spectrum(&prev, &window, fft);
        for v in &mut spectrum {
            *v *= 2. / sum;
        }
        let max_hz = (0.48 * f64::from(rate)).min(12_000.0);
        let mut peaks: Vec<_> = dsp::peaks(&spectrum)
            .into_iter()
            .filter(|&k| (125.0..=max_hz).contains(&(k as f64 * rate as f64 / fft as f64)))
            .collect();
        peaks.sort_by(|&i, &j| spectrum[j].total_cmp(&spectrum[i]));
        if peaks.is_empty() {
            return Ok(vec![]);
        }
        let taper = dsp::hann(w);
        let taper_sum: f64 = taper.iter().sum();
        let times: Vec<_> = (0..9).map(|i| -0.048 + 0.005 * i as f64).collect();
        let Some(&last_time) = times.last() else {
            return Ok(vec![]);
        };
        let mut modes: Vec<Mode> = Vec::new();
        for &k in &peaks {
            if modes.len() >= 10 || spectrum[k] < 2.5e-5_f64.max(spectrum[peaks[0]] * 0.018) {
                break;
            }
            if spectrum[k]
                < 4. * dsp::median(&spectrum[k.saturating_sub(75)..(k + 76).min(spectrum.len())])
            {
                continue;
            }
            let hz = dsp::refined_bin(&spectrum, k) * rate as f64 / fft as f64;
            if modes.iter().any(|m| (hz - m.hz).abs() < 150.) {
                continue;
            }
            let mut amps = Vec::new();
            for &time in &times {
                let end = (prefix.len() as isize
                    + (time * rate as f64).round() as isize
                    + w as isize / 2)
                    .min(prefix.len() as isize) as usize;
                let (re, im) = (0..w).fold((0., 0.), |(re, im), i| {
                    let phase = TAU * hz * i as f64 / rate as f64;
                    let v = prefix[end - w + i] as f64 * taper[i];
                    (re + v * phase.cos(), im - v * phase.sin())
                });
                amps.push(re.hypot(im) * 2. / taper_sum);
            }
            let Some(&last_amp) = amps.last() else {
                continue;
            };
            let max = amps.iter().copied().fold(0., f64::max);
            let good: Vec<_> = (0..amps.len())
                .filter(|&i| amps[i] > (max * 0.03).max(1.5e-5))
                .collect();
            if good.len() < 6 || !good.contains(&(amps.len() - 1)) {
                continue;
            }
            let levels: Vec<_> = amps.iter().map(|v| 20. * v.max(1e-12).log10()).collect();
            let mut slopes = Vec::new();
            for (a, &i) in good.iter().enumerate() {
                for &j in good.iter().skip(a + 1) {
                    slopes.push((levels[j] - levels[i]) / (times[j] - times[i]));
                }
            }
            let slope = dsp::median(&slopes);
            let offset = dsp::median(
                &good
                    .iter()
                    .map(|&i| levels[i] - slope * times[i])
                    .collect::<Vec<_>>(),
            );
            let err = (good
                .iter()
                .map(|&i| (levels[i] - offset - slope * times[i]).powi(2))
                .sum::<f64>()
                / good.len() as f64)
                .sqrt();
            if !(-1900. ..-32.).contains(&slope)
                || err > 5.5
                || slope * (last_time - times[0]) > -3.
            {
                continue;
            }
            let amplitude = 10_f64.powf(offset / 20.);
            if amplitude > 1.45 * last_amp {
                continue;
            }
            modes.push(Mode {
                hz,
                amplitude_at_cut: amplitude,
                decay_time_s: -20. / (slope * 10_f64.ln()),
                fit_db: err,
            });
        }
        Ok(modes)
    }

    pub fn generate(
        modes: &[Mode],
        rate: u32,
        seconds: f64,
        seed: u64,
        decay: bool,
    ) -> Result<Vec<f32>> {
        if !crate::valid_rate(rate)
            || !seconds.is_finite()
            || !(0. ..=1.).contains(&seconds)
            || modes.len() > 10
            || modes.iter().any(|m| {
                !m.hz.is_finite()
                    || !(0. ..rate as f64 / 2.).contains(&m.hz)
                    || !m.amplitude_at_cut.is_finite()
                    || !(0. ..=4.).contains(&m.amplitude_at_cut)
                    || !m.decay_time_s.is_finite()
                    || !(0.0001..=10.).contains(&m.decay_time_s)
                    || !m.fit_db.is_finite()
                    || m.fit_db < 0.0
            })
        {
            return Err("Invalid continuation model".into());
        }
        let mut rng = dsp::ReferenceRandom::new(seed);
        let mut y = vec![0.; (seconds * rate as f64).round() as usize];
        for mode in modes {
            let phase = rng.uniform() * TAU;
            for (i, v) in y.iter_mut().enumerate() {
                let t = i as f64 / rate as f64;
                let amp = mode.amplitude_at_cut
                    * if decay {
                        (-t / mode.decay_time_s).exp()
                    } else {
                        1.
                    };
                *v += (amp * (TAU * mode.hz * t + phase).sin()) as f32;
            }
        }
        for v in &mut y {
            if !v.is_finite() || v.abs() < 1.0e-15 {
                *v = 0.0;
            }
        }
        Ok(y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_standard_vectors() {
        assert_eq!(
            digest::sha256(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            digest::sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn attack_guard_shapes_quiet_entries_without_touching_sustain() {
        let mut reference = vec![0.; 48_000];
        reference[4800..9600].fill(0.3);
        reference[24000..27000].fill(0.2);
        let evidence = attack_guard::measure_quiet_attacks(&reference, 48_000).unwrap();
        let mut render = reference;
        render[4000..4800].fill(0.1);
        let gain = attack_guard::pre_attack_gain(&render, &evidence).unwrap();
        assert!(gain[4200] < 0.001);
        assert!(gain[4800..9600].iter().all(|&g| g == 1.));
        assert!(gain.iter().all(|&g| (0. ..=1.).contains(&g)));
    }

    #[test]
    fn attack_guard_supports_8k_to_384k_and_validates_event_bounds() {
        for rate in [8_000_u32, 384_000_u32] {
            let n = (rate as usize) / 10; // 100 ms => 100 blocks >= 48
            let mut reference = vec![0.0_f32; n];
            let onset = (rate as usize) / 25; // 40 ms
            let end = (rate as usize) / 14;
            reference[onset..end].fill(0.25);
            let ev = attack_guard::measure_quiet_attacks(&reference, rate).unwrap();
            assert!(
                !ev.is_empty(),
                "expected quiet attack detection at {rate} Hz"
            );
            attack_guard::validate_for_len(n, &ev).unwrap();
            assert!(attack_guard::validate_for_len(onset - 1, &ev).is_err());
        }
        assert!(attack_guard::measure_quiet_attacks(&[0.0; 64], 0).is_err());
        assert!(attack_guard::measure_quiet_attacks(&[0.0; 64], 384_001).is_err());
    }

    #[test]
    fn adversarial_continuation_and_attack_guard_support_8k_to_384k_reject_nan_fit_and_flush_subnormals(
    ) {
        use std::f64::consts::TAU;

        // Concrete breaking input 1 (>= 12 chars): 8 kHz and 384 kHz decaying modal prefixes
        for rate in [8_000_u32, 384_000_u32] {
            let n = (rate as usize) / 4; // 250 ms > 2 * 64 ms = 128 ms
            let prefix: Vec<f32> = (0..n)
                .map(|i| {
                    let t = (i as f64) / f64::from(rate);
                    let env = if t >= 0.12 {
                        (-(t - 0.12) / 0.045).exp()
                    } else {
                        1.0
                    };
                    (env * 0.18 * (TAU * 440.0 * t).sin()) as f32
                })
                .collect();
            let modes = continuation::extract(&prefix, rate)
                .expect("continuation::extract must accept 8 kHz..=384 kHz valid_rate");
            assert!(
                !modes.is_empty(),
                "expected extracted 440 Hz decay mode at {rate} Hz"
            );
            let tail = continuation::generate(&modes, rate, 0.05, 714, true)
                .expect("continuation::generate must accept 8 kHz..=384 kHz valid_rate");
            assert!(tail
                .iter()
                .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
        }

        // Concrete breaking input 2 (>= 12 chars): Mode with fit_db = NaN must be rejected
        let poisoned_mode = continuation::Mode {
            hz: 440.0,
            amplitude_at_cut: 0.2,
            decay_time_s: 0.05,
            fit_db: f64::NAN,
        };
        assert!(
            continuation::generate(&[poisoned_mode], 48_000, 0.05, 42, true).is_err(),
            "continuation::generate must reject Mode with non-finite fit_db"
        );

        // Concrete breaking input 3 (>= 12 chars): Fast decay_time_s = 0.0005 over 0.25s must flush subnormals
        let fast_mode = continuation::Mode {
            hz: 880.0,
            amplitude_at_cut: 0.25,
            decay_time_s: 0.0005,
            fit_db: 0.5,
        };
        let fast_tail =
            continuation::generate(&[fast_mode], 48_000, 0.25, 99, true).expect("fast decay tail");
        assert!(
            fast_tail
                .iter()
                .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)),
            "continuation::generate must flush subnormal release tail samples below 1.0e-15 to 0.0"
        );

        // Concrete breaking input 4 (>= 12 chars): Extreme finite f32::MAX buffer in attack_guard
        let mut extreme = vec![0.0_f32; 4_800];
        extreme[2_400..3_600].fill(f32::MAX);
        let ev = attack_guard::measure_quiet_attacks(&extreme, 48_000)
            .expect("finite f32::MAX buffer must not fail measure_quiet_attacks");
        let pre_g = attack_guard::pre_attack_gain(&extreme, &ev).expect("pre_attack_gain finite");
        let ent_g = attack_guard::quiet_entry_gain(&extreme, &ev).expect("quiet_entry_gain finite");
        assert!(pre_g.iter().chain(ent_g.iter()).all(|&g| g.is_finite()));
    }
}
