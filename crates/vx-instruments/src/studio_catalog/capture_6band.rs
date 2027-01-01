// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Six-band image-source studio capture planning and rendering spoke.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// Align direct arrival to t = 0 for clean A/B comparison.
    AlignDirect,
    /// Preserve absolute physical propagation delay `dist / c`.
    Physical,
}

#[derive(Clone, Copy, Debug)]
pub struct CapturePath6 {
    pub order: u32,
    pub delay_s: f64,
    pub band_gains: [f64; 6],
}

#[derive(Clone, Debug)]
pub struct CapturePlan6 {
    pub speed_of_sound_mps: f64,
    pub distance_m: f64,
    pub direct_arrival_s: f64,
    pub direct_pickup_gain: f64,
    pub first_reflection_s: Option<f64>,
    pub last_path_s: f64,
    pub six_band_drr_db: [Option<f64>; 6],
    pub paths: Vec<CapturePath6>,
}

fn axis_image_f64(p: f64, l: f64, n: i32) -> f64 {
    if n % 2 == 0 {
        f64::from(n) * l + p
    } else {
        f64::from(n + 1) * l - p
    }
}

/// Count hits on negative vs positive face along one axis for image index `n`.
fn axis_hits(n: i32) -> (i32, i32) {
    let a = n.abs();
    let half = a / 2;
    let neg = half + if n < 0 { a % 2 } else { 0 };
    let pos = a - neg;
    (neg, pos)
}

/// Compute exact 6-band image-source paths for a `StudioRig` (up to `max_order` reflections).
pub fn capture_paths_6band(
    rig: &StudioRig,
    sources: &[SourceEntry],
    mics: &[MicEntry],
    surfaces: &[SurfaceEntry],
    max_order: i32,
    timing: Timing,
) -> CapturePlan6 {
    let mut r = rig.clone();
    r.clamp_all();
    let c = speed_of_sound_celsius(f64::from(r.temperature_c));
    let src_rad = sources
        .get(r.source_index)
        .map_or(SourceRadiation::Omni, |s| s.radiation);
    let slot = r.active_mic();
    let mic_pat = slot.effective_pattern(mics);
    let directivity = Directivity::Ideal(mic_pat);

    let src = r.source_pos_m().map(f64::from);
    let off = slot.offset_m.map(f64::from);
    let at = [src[0] + off[0], src[1] + off[1], src[2] + off[2]];
    let size = r.dimensions_m.map(f64::from);
    let dist = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2])
        .sqrt()
        .max(0.20);
    let aim = slot.aim.direction().map(f64::from);
    let direct_arrival_s = dist / c;

    // Direct ray: source -> mic.
    // Under canonical `Timing::Physical`, direct pressure obeys calibrated 1/r spherical
    // spreading referenced to `DIRECT_REF_DISTANCE_M` (0.40 m -> 0.0 dB, 0.80 m -> -6.0206 dB)
    // and preserves physical acoustic propagation delay `dist / c`.
    // Under explicit `Timing::AlignDirect` monitoring, direct arrival is sample-aligned and
    // level-matched for instant audition comparisons.
    let active_mic_entry = mics.get(slot.catalog_index);
    let published_offaxis = if slot.pattern_override.is_none() {
        active_mic_entry.and_then(|m| m.published_offaxis.as_ref())
    } else {
        None
    };

    let dir_s2m = [off[0] / dist, off[1] / dist, off[2] / dist];
    let src_direct = src_rad.gain(dir_s2m[1]);
    let cos_mic_direct = -(dir_s2m[0] * aim[0] + dir_s2m[1] * aim[1] + dir_s2m[2] * aim[2]);
    let mic_direct = directivity.pressure(cos_mic_direct).unwrap_or(1.0);
    let direct_distance_scale = match timing {
        Timing::Physical => (DIRECT_REF_DISTANCE_M / dist).clamp(0.0, 2.0),
        Timing::AlignDirect => 1.0,
    };
    let direct_gain = (src_direct * mic_direct * direct_distance_scale).clamp(-2.0, 2.0);
    let mic_direct_6band = published_offaxis
        .and_then(|tbl| {
            crate::acoustics_physics::offaxis_6band_pressure(tbl, cos_mic_direct, mic_pat)
        })
        .unwrap_or([mic_direct; 6]);
    let direct_band_gains: [f64; 6] = std::array::from_fn(|b| {
        (src_direct * mic_direct_6band[b] * direct_distance_scale).clamp(-2.0, 2.0)
    });

    let direct_delay = match timing {
        Timing::AlignDirect => 0.0,
        Timing::Physical => direct_arrival_s,
    };

    if !slot.enabled {
        return CapturePlan6 {
            speed_of_sound_mps: c,
            distance_m: dist,
            direct_arrival_s,
            direct_pickup_gain: 0.0,
            first_reflection_s: None,
            last_path_s: direct_delay,
            six_band_drr_db: [None; 6],
            paths: vec![CapturePath6 {
                order: 0,
                delay_s: direct_delay,
                band_gains: [0.0; 6],
            }],
        };
    }

    let mut paths = vec![CapturePath6 {
        order: 0,
        delay_s: direct_delay,
        band_gains: direct_band_gains,
    }];

    // Fetch 6-face pressure reflectances [6 faces][6 bands]
    let face_r = |face_idx: usize| -> [f64; 6] {
        if r.room_preset == RoomPreset::Direct {
            return [0.0; 6];
        }
        if r.room_preset == RoomPreset::Open && face_idx != 4 {
            return [0.0; 6];
        }
        surfaces
            .get(r.surface_faces[face_idx])
            .map(SurfaceEntry::pressure_reflectance)
            .unwrap_or([0.0; 6])
    };
    let faces_r: [[f64; 6]; 6] = std::array::from_fn(face_r);
    let any_reflective = faces_r.iter().any(|bands| bands.iter().any(|&v| v > 1e-6));

    let mut refl_energy = [0.0_f64; 6];
    let mut first_refl = f64::INFINITY;
    let mut last_path = direct_delay;
    let order_lim = max_order.clamp(0, 5);

    if any_reflective && order_lim > 0 {
        for ix in -order_lim..=order_lim {
            for iy in -order_lim..=order_lim {
                for iz in -order_lim..=order_lim {
                    let order = ix.abs() + iy.abs() + iz.abs();
                    if !(1..=order_lim).contains(&order) {
                        continue;
                    }
                    if r.room_preset == RoomPreset::Open && (ix != 0 || iy != 0 || iz != -1) {
                        continue;
                    }
                    let img = [
                        axis_image_f64(src[0], size[0], ix),
                        axis_image_f64(src[1], size[1], iy),
                        axis_image_f64(src[2], size[2], iz),
                    ];
                    // Vector from mic toward image source
                    let to_img = [img[0] - at[0], img[1] - at[1], img[2] - at[2]];
                    let travel =
                        (to_img[0] * to_img[0] + to_img[1] * to_img[1] + to_img[2] * to_img[2])
                            .sqrt();
                    if travel <= dist + 1e-5 {
                        continue;
                    }
                    let delay_s = match timing {
                        Timing::AlignDirect => (travel - dist) / c,
                        Timing::Physical => travel / c,
                    };
                    if delay_s <= 0.0 && timing == Timing::AlignDirect {
                        continue;
                    }
                    let cos_mic =
                        (to_img[0] * aim[0] + to_img[1] * aim[1] + to_img[2] * aim[2]) / travel;
                    let mic_g_6band = published_offaxis
                        .and_then(|tbl| {
                            crate::acoustics_physics::offaxis_6band_pressure(tbl, cos_mic, mic_pat)
                        })
                        .unwrap_or_else(|| [directivity.pressure(cos_mic).unwrap_or(0.0); 6]);
                    // Reflection parity on source forward axis (+Y)
                    let y_parity = if iy % 2 == 0 { 1.0 } else { -1.0 };
                    let cos_src = ((-to_img[1]) / travel) * y_parity;
                    let src_g = src_rad.gain(cos_src);
                    let spread = match timing {
                        Timing::Physical => (DIRECT_REF_DISTANCE_M / travel).clamp(0.0, 2.0),
                        Timing::AlignDirect => dist / travel,
                    };
                    let base_scalar = spread * src_g;
                    if base_scalar.abs() < 1e-5 {
                        continue;
                    }
                    let air_6band = crate::acoustics_physics::air_absorption_amplitude_6band(
                        (travel - dist).max(0.0),
                        f64::from(r.temperature_c),
                        50.0,
                    );
                    let (nx, px) = axis_hits(ix);
                    let (ny, py) = axis_hits(iy);
                    let (nz, pz) = axis_hits(iz);
                    // Per-axis oblique incidence angles against wall normals (X, Y, Z) for JCA porous surfaces
                    let theta_x = (to_img[0].abs() / travel).clamp(0.05, 1.0).acos();
                    let theta_y = (to_img[1].abs() / travel).clamp(0.05, 1.0).acos();
                    let theta_z = (to_img[2].abs() / travel).clamp(0.05, 1.0).acos();
                    let face_oblique = |face_idx: usize, theta: f64| -> [f64; 6] {
                        if r.room_preset == RoomPreset::Direct
                            || (r.room_preset == RoomPreset::Open && face_idx != 4)
                        {
                            return [0.0; 6];
                        }
                        surfaces
                            .get(r.surface_faces[face_idx])
                            .map(|s| s.oblique_pressure_reflectance(theta))
                            .unwrap_or(faces_r[face_idx])
                    };
                    let rx_neg = if nx > 0 {
                        face_oblique(0, theta_x)
                    } else {
                        [1.0; 6]
                    };
                    let rx_pos = if px > 0 {
                        face_oblique(1, theta_x)
                    } else {
                        [1.0; 6]
                    };
                    let ry_neg = if ny > 0 {
                        face_oblique(2, theta_y)
                    } else {
                        [1.0; 6]
                    };
                    let ry_pos = if py > 0 {
                        face_oblique(3, theta_y)
                    } else {
                        [1.0; 6]
                    };
                    let rz_neg = if nz > 0 {
                        face_oblique(4, theta_z)
                    } else {
                        [1.0; 6]
                    };
                    let rz_pos = if pz > 0 {
                        face_oblique(5, theta_z)
                    } else {
                        [1.0; 6]
                    };

                    let mut band_gains = [0.0_f64; 6];
                    let mut max_abs = 0.0_f64;
                    for b in 0..6 {
                        let refl = rx_neg[b].powi(nx)
                            * rx_pos[b].powi(px)
                            * ry_neg[b].powi(ny)
                            * ry_pos[b].powi(py)
                            * rz_neg[b].powi(nz)
                            * rz_pos[b].powi(pz);
                        let g = base_scalar * mic_g_6band[b] * refl * air_6band[b];
                        band_gains[b] = g;
                        max_abs = max_abs.max(g.abs());
                    }
                    if max_abs < 1e-4 {
                        continue;
                    }
                    for b in 0..6 {
                        refl_energy[b] += band_gains[b] * band_gains[b];
                    }
                    let rel_s = (travel - dist) / c;
                    first_refl = first_refl.min(rel_s);
                    last_path = last_path.max(delay_s);
                    paths.push(CapturePath6 {
                        order: order as u32,
                        delay_s,
                        band_gains,
                    });
                }
            }
        }
    }

    let six_band_drr_db = std::array::from_fn(|b| {
        let direct_sq = direct_band_gains[b].abs().max(1e-6).powi(2);
        (refl_energy[b] > 1e-18).then(|| 10.0 * (direct_sq / refl_energy[b]).log10())
    });

    CapturePlan6 {
        speed_of_sound_mps: c,
        distance_m: dist,
        direct_arrival_s,
        direct_pickup_gain: direct_gain,
        first_reflection_s: first_refl.is_finite().then_some(first_refl),
        last_path_s: last_path,
        six_band_drr_db,
        paths,
    }
}

/// Exact complementary 6-band 1-pole crossover splitter:
/// `band[0] = lp(c0)`, `band[k] = lp(ck) - lp(c_{k-1})`, `band[5] = x - lp(c4)`.
/// Summing all 6 bands equals `x` identically at every sample!
#[cfg(test)]
pub(super) struct SixBandSplit {
    cutoffs_hz: [f64; 5],
    alphas: [f64; 5],
    state: [f64; 5],
}

#[cfg(test)]
impl SixBandSplit {
    pub(super) fn new(sample_rate: u32) -> Self {
        // Geometric midpoints between [125, 250, 500, 1000, 2000, 4000] Hz
        let cutoffs_hz = [
            (125.0_f64 * 250.0).sqrt(),
            (250.0_f64 * 500.0).sqrt(),
            (500.0_f64 * 1000.0).sqrt(),
            (1000.0_f64 * 2000.0).sqrt(),
            (2000.0_f64 * 4000.0).sqrt(),
        ];
        let fs = f64::from(sample_rate.max(1));
        let alphas = cutoffs_hz.map(|fc| {
            let clamped = fc.min(fs * 0.45);
            1.0 - (-std::f64::consts::TAU * clamped / fs).exp()
        });
        Self {
            cutoffs_hz,
            alphas,
            state: [0.0; 5],
        }
    }
    #[inline]
    pub(super) fn split(&mut self, x: f64) -> [f64; 6] {
        for (st, &alpha) in self.state.iter_mut().zip(&self.alphas) {
            *st += alpha * (x - *st);
        }
        let lp = self.state;
        let _ = self.cutoffs_hz;
        [
            lp[0],
            lp[1] - lp[0],
            lp[2] - lp[1],
            lp[3] - lp[2],
            lp[4] - lp[3],
            x - lp[4],
        ]
    }
}

/// Render a mono dry signal through a 6-band `CapturePlan6` with 4-tap cubic Lagrange
/// fractional-delay taps (Laakso et al. 1996) and exact complementary 6-band splitting.
/// Output matches `input.len()` for real-time/in-place buffer compatibility.
pub fn render_capture_6band(input: &[f32], rate: u32, plan: &CapturePlan6) -> Vec<f32> {
    render_capture_6band_len(input, rate, plan, input.len())
}

/// Render a mono dry signal through a 6-band `CapturePlan6` preserving the complete
/// geometric reflection tail plus stateful crossover/fractional-delay drainage and optional
/// `extra_tail_s` (for offline WAV export; Audit R08).
pub fn render_capture_6band_with_tail(
    input: &[f32],
    rate: u32,
    plan: &CapturePlan6,
    extra_tail_s: f64,
) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }
    let safe_rate = rate.clamp(8_000, 384_000);
    let fs = f64::from(safe_rate);
    // Always reserve >= 80 ms of zero-excitation drainage past the last reflection so LR4
    // crossover IIRs, fractional-delay kernels, and downstream mic FIR/proximity filters drain cleanly.
    let filter_drain_s = 0.08_f64;
    let safe_last = if plan.last_path_s.is_finite() {
        plan.last_path_s.clamp(0.0, 12.0)
    } else {
        0.0
    };
    let safe_extra = if extra_tail_s.is_finite() {
        extra_tail_s.clamp(0.0, 12.0)
    } else {
        0.0
    };
    let max_tail = (safe_rate as usize).saturating_mul(12);
    let tail_samples = (((safe_last + safe_extra + filter_drain_s) * fs).ceil() as usize)
        .saturating_add(16)
        .min(max_tail);
    let out_len = input.len().saturating_add(tail_samples);
    render_capture_6band_len(input, safe_rate, plan, out_len)
}

fn render_capture_6band_len(
    input: &[f32],
    rate: u32,
    plan: &CapturePlan6,
    out_len: usize,
) -> Vec<f32> {
    if input.is_empty() || out_len == 0 {
        return Vec::new();
    }
    let n = input.len();
    let safe_rate = rate.clamp(8_000, 384_000);
    let clean_in: Vec<f64> = input
        .iter()
        .map(|&s| {
            if s.is_finite() {
                crate::acoustics_physics::flush_subnormal(f64::from(s))
            } else {
                0.0
            }
        })
        .collect();
    // 24 dB/oct Linkwitz-Riley 4th-order crossover isolates octave-band room reflections cleanly,
    // while order==0 direct arrival bypasses crossover splitting for zero-lag sample alignment.
    // When out_len > n (tail-preserving mode), feed zero excitation through the LR4 filter bank
    // for n..out_len so crossover impulse responses never truncate at buffer end (Audit R08).
    let mut splitter = crate::acoustics_physics::Lr4SixBandSplit::new(safe_rate);
    let band_len = out_len.max(n);
    let mut bands = vec![[0.0_f64; 6]; band_len];
    for (i, slot) in bands.iter_mut().enumerate() {
        let clean = clean_in.get(i).copied().unwrap_or(0.0);
        *slot = splitter.split(clean);
    }

    let mut out = vec![0.0_f64; out_len];
    let fs = f64::from(safe_rate);
    for path in &plan.paths {
        let d_samp = path.delay_s * fs;
        if !d_samp.is_finite() || d_samp < 0.0 {
            continue;
        }
        let d0 = d_samp.floor() as usize;
        if d0 >= out_len {
            continue;
        }
        let g = path.band_gains;
        if !g.iter().all(|v| v.is_finite()) {
            continue;
        }
        let frac = d_samp - d0 as f64;
        let direct_flat = path.order == 0
            && g.iter()
                .skip(1)
                .all(|&band_g| (band_g - g[0]).abs() <= 1.0e-6);
        let sinc16 = if direct_flat && frac > 1e-12 {
            Some(crate::acoustics_physics::sinc16_weights_phase(frac))
        } else {
            None
        };
        let lag = crate::acoustics_physics::lagrange4_weights(frac);
        let max_src = if direct_flat {
            n.min(out_len - d0)
        } else {
            band_len.min(out_len - d0)
        };
        for src_i in 0..max_src {
            let v = if direct_flat {
                clean_in[src_i] * g[0]
            } else {
                let b = bands[src_i];
                b[0] * g[0] + b[1] * g[1] + b[2] * g[2] + b[3] * g[3] + b[4] * g[4] + b[5] * g[5]
            };
            let dst = src_i + d0;
            if frac <= 1e-12 {
                out[dst] += v;
            } else if let (Some(w16), true) = (sinc16, dst >= 7 && dst + 8 < out_len) {
                for (t, &wt) in w16.iter().enumerate() {
                    out[dst + t - 7] += v * wt;
                }
            } else if dst >= 1 && dst + 2 < out_len {
                out[dst - 1] += v * lag[0];
                out[dst] += v * lag[1];
                out[dst + 1] += v * lag[2];
                out[dst + 2] += v * lag[3];
            } else {
                out[dst] += v * (1.0 - frac);
                if dst + 1 < out_len {
                    out[dst + 1] += v * frac;
                }
            }
        }
    }
    out.into_iter()
        .map(|v| {
            if v.is_finite() {
                let bounded = v.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32;
                if bounded.is_finite() {
                    crate::acoustics_physics::flush_subnormal_f32(bounded)
                } else {
                    0.0
                }
            } else {
                0.0
            }
        })
        .collect()
}
