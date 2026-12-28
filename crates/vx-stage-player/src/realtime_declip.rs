// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

//! Optional real-time per-channel `VxUniversalHermiteDeclipper` bank (`128` samples = `2.67 ms`
//! @ `48 kHz`, up to `12.0` auditorium channels) for **VectraCraft VX Player**.
//!
//! Architectural Firewall A: operates strictly as a non-destructive downstream playback headroom
//! restorer inside `VX Player` (`0` sample mutations when bypassed or on unclipped full-scale
//! music; never alters `VXD1` lossless Partition-of-Unity container bytes).

use vx_voice_oem::{
    CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP, VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES,
    VxUniversalHermiteDeclipper,
};

/// Maximum multichannel speaker bus width in `VX Player` (`12.0` Large-Format Auditorium).
pub const MAX_PLAYER_DECLIP_CHANNELS: usize = 12;

/// Canonical command identifier mirrored between `VectraCraft VX Studio` and `VX Player`.
pub const PLAYER_CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP: &str = CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP;

/// Canonical menu label mirrored between `Audio` and `Tools` menus.
pub const PLAYER_LABEL_UNIVERSAL_HERMITE_DECLIP: &str =
    "Universal C1 Crest De-Clip (Music & Voice)";

#[derive(Clone, Debug)]
pub struct VxPlayerRealtimeDeclipBank {
    enabled: bool,
    channels: [VxUniversalHermiteDeclipper; MAX_PLAYER_DECLIP_CHANNELS],
}

impl Default for VxPlayerRealtimeDeclipBank {
    fn default() -> Self {
        Self::new()
    }
}

impl VxPlayerRealtimeDeclipBank {
    pub fn new() -> Self {
        Self {
            enabled: false,
            channels: std::array::from_fn(|_| VxUniversalHermiteDeclipper::new()),
        }
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            self.enabled = enabled;
            self.reset();
        }
    }

    pub fn toggle(&mut self) -> bool {
        let next = !self.enabled;
        self.set_enabled(next);
        self.enabled
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
    }

    pub fn total_repaired_plateaus(&self) -> u32 {
        let mut total = 0u32;
        for ch in &self.channels {
            total = total.saturating_add(ch.repaired_plateau_count());
        }
        total
    }

    pub fn peak_abs_output(&self) -> f32 {
        let mut peak = 0.0f32;
        for ch in &self.channels {
            if ch.peak_abs_output() > peak {
                peak = ch.peak_abs_output();
            }
        }
        peak
    }

    pub const fn lookahead_samples(&self) -> usize {
        if self.enabled {
            VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES
        } else {
            0
        }
    }

    /// Processes an interleaved PCM block in place when enabled (`2.67 ms` @ `48 kHz`).
    /// Leaves the block untouched with zero delay when bypassed, and performs zero sample
    /// mutations (exact delayed bit-identity) on unclipped full-scale audio when enabled.
    pub fn process_interleaved_in_place(&mut self, interleaved: &mut [f32], channel_count: usize) {
        if !self.enabled || channel_count == 0 {
            return;
        }
        let active_ch = channel_count.min(MAX_PLAYER_DECLIP_CHANNELS);
        for frame in interleaved.chunks_exact_mut(channel_count) {
            for (ch_idx, sample) in frame.iter_mut().enumerate().take(active_ch) {
                *sample = self.channels[ch_idx].tick(*sample);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn realtime_declip_bank_preserves_unclipped_stereo_bit_identity_and_restores_clipped_crests() {
        let mut bank = VxPlayerRealtimeDeclipBank::new();
        assert!(!bank.is_enabled());
        assert_eq!(bank.lookahead_samples(), 0);

        let frames = 2_400usize;
        let sr = 48_000.0f32;
        let mut clean_stereo = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let t = (n as f32) / sr;
            let l = 0.42 * (2.0 * PI * 110.0 * t).sin() + 0.31 * (2.0 * PI * 440.0 * t).sin();
            let r = 0.38 * (2.0 * PI * 220.0 * t).sin() + 0.27 * (2.0 * PI * 660.0 * t).cos();
            clean_stereo.push(l);
            clean_stereo.push(r);
        }

        // Bypassed path: immediate zero-latency bit-identity.
        let mut bypassed = clean_stereo.clone();
        bank.process_interleaved_in_place(&mut bypassed, 2);
        assert_eq!(bypassed, clean_stereo);

        // Enabled path on unclipped full-scale stereo: zero plateau repairs, exact delayed sample identity.
        assert!(bank.toggle());
        assert_eq!(
            bank.lookahead_samples(),
            VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES
        );
        let mut delayed_clean = clean_stereo.clone();
        bank.process_interleaved_in_place(&mut delayed_clean, 2);
        assert_eq!(bank.total_repaired_plateaus(), 0);
        for f in VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES..frames {
            let src_f = f - VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES;
            assert!((delayed_clean[f * 2] - clean_stereo[src_f * 2]).abs() < 1.0e-7);
            assert!((delayed_clean[f * 2 + 1] - clean_stereo[src_f * 2 + 1]).abs() < 1.0e-7);
        }

        // Enabled path on brick-wall-clipped stereo: repairs clipped plateaus and recovers crests > 1.05.
        bank.reset();
        let mut clipped_stereo = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let t = (n as f32) / sr;
            let l = (1.30 * (2.0 * PI * 196.0 * t).sin()).clamp(-0.98, 0.98);
            let r = (1.26 * (2.0 * PI * 261.63 * t).sin()).clamp(-0.98, 0.98);
            clipped_stereo.push(l);
            clipped_stereo.push(r);
        }
        bank.process_interleaved_in_place(&mut clipped_stereo, 2);
        assert!(bank.total_repaired_plateaus() >= 8);
        assert!(bank.peak_abs_output() > 1.05);
    }
}
