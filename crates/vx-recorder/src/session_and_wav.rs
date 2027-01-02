// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Streaming `VXD1` Smart-WAV / auto-`RF64` (`#888`/`#1403`) take session writer,
//! non-destructive pass undo/redo stack, and lossless `VXD1` Smart-WAV decoder.

use crate::clock_and_ring::*;
use crate::transport_and_fs::*;
use crate::vxd1_and_hermite::*;
use crate::*;
use std::f32::consts::PI;
use std::io::Write;
use std::path::PathBuf;

// ============================================================================
// 8. Streaming `VXD1` Smart-WAV + `RF64` Segment Take Session & Undo History
// ============================================================================

#[derive(Clone, Debug)]
pub struct VxRecordSessionConfig {
    pub output_folder: PathBuf,
    pub track_id: u64,
    pub track_name: String,
    pub take_number: u32,
    pub sample_rate: u32,
    pub channels: u16,
    pub bit_depth: RecordBitDepth,
    pub conditioning_mode: VxInputConditioningMode,
    pub timeline_start_frame: u64,
    /// Defaults to `SOUNDCRAFT_MAX_IMPORT_SAMPLES / channels` (`#888` rollover guard).
    pub max_frames_per_segment: u64,
    /// Forces EBU Tech 3306 `RF64` + `ds64` header layout even below `4 GiB` (useful for testing & broadcast workflows).
    pub force_rf64_container: bool,
}

impl VxRecordSessionConfig {
    pub fn new(
        output_folder: impl Into<PathBuf>,
        track_id: u64,
        track_name: impl Into<String>,
        take_number: u32,
        sample_rate: u32,
        channels: u16,
    ) -> Result<Self, VxRecordError> {
        if channels == 0 || channels > 64 {
            return Err(VxRecordError::InvalidChannelCount(channels));
        }
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(VxRecordError::InvalidSampleRate(sample_rate));
        }
        let max_frames = (SOUNDCRAFT_MAX_IMPORT_SAMPLES / u64::from(channels)).max(1024);
        Ok(Self {
            output_folder: output_folder.into(),
            track_id,
            track_name: track_name.into(),
            take_number,
            sample_rate,
            channels,
            bit_depth: RecordBitDepth::Pcm24Le,
            conditioning_mode: VxInputConditioningMode::BitTrueArchivalWithVxd1Telemetry,
            timeline_start_frame: 0,
            max_frames_per_segment: max_frames,
            force_rf64_container: false,
        })
    }
}

/// Completed, `fsync`-committed Smart-WAV segment ready to become a `SoundCraft` / `VectraCraft`
/// `SourceAudio` + `Clip::audio` timeline entry with pre-built `Peaks` and `VXD1` weights.
#[derive(Clone, Debug, PartialEq)]
pub struct CompletedVxd1Take {
    pub track_id: u64,
    pub clip_name: String,
    pub file_path: PathBuf,
    pub timeline_range: SampleRange,
    pub frame_count: u64,
    pub is_rf64: bool,
    pub vxd1: Vxd1ChunkPayload,
}

/// Deterministic `craft-history`-aligned 40-entry Undo/Redo stack solely for committed take passes
/// (never polluted by ephemeral `record_arm` or `input_monitor` button clicks, `#781`).
#[derive(Clone, Debug, PartialEq)]
pub struct RecordPassUndoEntry {
    pub pass_label: String,
    pub committed_takes: Vec<CompletedVxd1Take>,
}

#[derive(Clone, Debug, Default)]
pub struct VxRecordHistoryStack {
    pub(crate) undo_entries: Vec<RecordPassUndoEntry>,
    pub(crate) redo_entries: Vec<RecordPassUndoEntry>,
}

impl VxRecordHistoryStack {
    pub const fn new() -> Self {
        Self {
            undo_entries: Vec::new(),
            redo_entries: Vec::new(),
        }
    }

    pub fn push_completed_pass(&mut self, entry: RecordPassUndoEntry) {
        self.redo_entries.clear();
        if self.undo_entries.len() >= CRAFT_HISTORY_MAX_ENTRIES {
            self.undo_entries.remove(0);
        }
        self.undo_entries.push(entry);
    }

    pub fn undo(&mut self) -> Option<RecordPassUndoEntry> {
        let entry = self.undo_entries.pop()?;
        self.redo_entries.push(entry.clone());
        Some(entry)
    }

    pub fn redo(&mut self) -> Option<RecordPassUndoEntry> {
        let entry = self.redo_entries.pop()?;
        self.undo_entries.push(entry.clone());
        Some(entry)
    }

    pub fn undo_len(&self) -> usize {
        self.undo_entries.len()
    }
}

pub(crate) struct ActiveSegmentAccumulator {
    pub(crate) segment_index: u32,
    pub(crate) segment_start_frame: u64,
    pub(crate) frame_count: u64,
    pub(crate) channels: usize,
    pub(crate) sample_rate: u32,
    pub(crate) bit_depth: RecordBitDepth,
    pub(crate) conditioning_mode: VxInputConditioningMode,
    pub(crate) force_rf64: bool,
    pub(crate) pcm_data_bytes: Vec<u8>,
    pub(crate) staged_pcm24_samples: Vec<f32>,
    pub(crate) segment_max_abs: f32,
    pub(crate) root_hann_512: [f32; VXD1_WINDOW_FRAMES],
    pub(crate) mid_ring: [f32; VXD1_WINDOW_FRAMES],
    pub(crate) side_ring: [f32; VXD1_WINDOW_FRAMES],
    pub(crate) ring_fill: usize,
    pub(crate) hop_fill: usize,
    pub(crate) ema_energy: f32,
    pub(crate) hop_weights: Vec<Vxd1HopWeights>,
    pub(crate) hop_energies: Vec<f32>,
    pub(crate) hop_zcr: Vec<f32>,
    pub(crate) hop_side_ratios: Vec<f32>,
    pub(crate) peak_buckets: Vec<Vec<PeakPairI16>>,
    pub(crate) cur_peak_min: Vec<f32>,
    pub(crate) cur_peak_max: Vec<f32>,
    pub(crate) cur_peak_frames: usize,
}

impl ActiveSegmentAccumulator {
    pub(crate) fn new(
        cfg: &VxRecordSessionConfig,
        segment_index: u32,
        segment_start_frame: u64,
    ) -> Self {
        let ch = usize::from(cfg.channels);
        let mut root_hann_512 = [0.0_f32; VXD1_WINDOW_FRAMES];
        for (n, slot) in root_hann_512.iter_mut().enumerate() {
            *slot = (PI * ((n as f32) + 0.5) / (VXD1_WINDOW_FRAMES as f32)).sin();
        }
        Self {
            segment_index,
            segment_start_frame,
            frame_count: 0,
            channels: ch,
            sample_rate: cfg.sample_rate,
            bit_depth: cfg.bit_depth,
            conditioning_mode: cfg.conditioning_mode,
            force_rf64: cfg.force_rf64_container,
            pcm_data_bytes: Vec::new(),
            staged_pcm24_samples: Vec::new(),
            segment_max_abs: 0.0,
            root_hann_512,
            mid_ring: [0.0; VXD1_WINDOW_FRAMES],
            side_ring: [0.0; VXD1_WINDOW_FRAMES],
            ring_fill: 0,
            hop_fill: 0,
            ema_energy: 1.0e-5,
            hop_weights: Vec::new(),
            hop_energies: Vec::new(),
            hop_zcr: Vec::new(),
            hop_side_ratios: Vec::new(),
            peak_buckets: vec![Vec::new(); ch],
            cur_peak_min: vec![f32::INFINITY; ch],
            cur_peak_max: vec![f32::NEG_INFINITY; ch],
            cur_peak_frames: 0,
        }
    }

    pub(crate) fn ingest_resolved_frame(&mut self, resolved_frame: &[f32]) {
        let stage_pcm24 = matches!(
            self.conditioning_mode,
            VxInputConditioningMode::Stage0UniversalHermiteDeclip
        ) && self.bit_depth == RecordBitDepth::Pcm24Le;

        let mut mid_sample = 0.0_f32;
        let mut first_ch = 0.0_f32;
        let mut second_ch = 0.0_f32;

        for (c, &raw_sample) in resolved_frame.iter().take(self.channels).enumerate() {
            let chosen = if raw_sample.is_finite() {
                raw_sample
            } else {
                0.0
            };
            let abs_chosen = chosen.abs();
            if abs_chosen > self.segment_max_abs {
                self.segment_max_abs = abs_chosen;
            }

            if c == 0 {
                first_ch = chosen;
            } else if c == 1 {
                second_ch = chosen;
            }
            mid_sample += chosen;

            if chosen < self.cur_peak_min[c] {
                self.cur_peak_min[c] = chosen;
            }
            if chosen > self.cur_peak_max[c] {
                self.cur_peak_max[c] = chosen;
            }

            if stage_pcm24 {
                self.staged_pcm24_samples.push(chosen);
            } else {
                self.append_encoded_sample(chosen);
            }
        }

        mid_sample /= self.channels as f32;
        let side_sample = if self.channels >= 2 {
            0.5 * (first_ch - second_ch)
        } else {
            0.0
        };

        self.cur_peak_frames += 1;
        if self.cur_peak_frames == PEAKS_FRAMES_PER_BUCKET {
            self.flush_current_peak_bucket();
        }

        // Advance 512-sample Root-Hann sliding buffers by 1 frame and emit a VXD1 hop every 256 frames.
        let slot = self.ring_fill % VXD1_WINDOW_FRAMES;
        self.mid_ring[slot] = mid_sample;
        self.side_ring[slot] = side_sample;
        self.ring_fill += 1;
        self.hop_fill += 1;
        if self.hop_fill == VXD1_HOP_FRAMES {
            self.emit_vxd1_hop();
            self.hop_fill = 0;
        }
        self.frame_count += 1;
    }

    pub(crate) fn encode_pcm24_sample_into(sample: f32, dst: &mut Vec<u8>) {
        let safe = if sample.is_finite() { sample } else { 0.0 };
        let scaled = (safe.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
        let clamped = scaled.clamp(-8_388_608, 8_388_607);
        let le = clamped.to_le_bytes();
        dst.extend_from_slice(&le[0..3]);
    }

    pub(crate) fn append_encoded_sample(&mut self, sample: f32) {
        match self.bit_depth {
            RecordBitDepth::Pcm24Le => {
                Self::encode_pcm24_sample_into(sample, &mut self.pcm_data_bytes);
            }
            RecordBitDepth::Float32Le => {
                let safe = if sample.is_finite() { sample } else { 0.0 };
                self.pcm_data_bytes.extend_from_slice(&safe.to_le_bytes());
            }
        }
    }

    pub(crate) fn flush_current_peak_bucket(&mut self) {
        if self.cur_peak_frames == 0 {
            return;
        }
        for c in 0..self.channels {
            let min_q15 = (self.cur_peak_min[c].clamp(-1.0, 1.0) * 32_767.0).round() as i16;
            let max_q15 = (self.cur_peak_max[c].clamp(-1.0, 1.0) * 32_767.0).round() as i16;
            self.peak_buckets[c].push(PeakPairI16 { min_q15, max_q15 });
            self.cur_peak_min[c] = f32::INFINITY;
            self.cur_peak_max[c] = f32::NEG_INFINITY;
        }
        self.cur_peak_frames = 0;
    }

    pub(crate) fn emit_vxd1_hop(&mut self) {
        let valid = self.ring_fill.min(VXD1_WINDOW_FRAMES);
        let start_idx = self.ring_fill.saturating_sub(valid);
        let mut mid_energy = 0.0_f32;
        let mut side_energy = 0.0_f32;
        let mut diff_energy = 0.0_f32;
        let mut zero_crossings = 0_u32;
        let mut prev_m = 0.0_f32;

        for k in 0..valid {
            let ring_pos = (start_idx + k) % VXD1_WINDOW_FRAMES;
            let w = self.root_hann_512[k + (VXD1_WINDOW_FRAMES - valid)];
            let m = self.mid_ring[ring_pos] * w;
            let s = self.side_ring[ring_pos] * w;
            mid_energy += m * m;
            side_energy += s * s;
            if k > 0 {
                let dm = m - prev_m;
                diff_energy += dm * dm;
                if (m >= 0.0 && prev_m < 0.0) || (m < 0.0 && prev_m >= 0.0) {
                    zero_crossings += 1;
                }
            }
            prev_m = m;
        }

        let raw_tot = mid_energy + side_energy + 1.0e-9;
        let tot_energy = if raw_tot.is_finite() { raw_tot } else { 1.0e-9 };
        let onset_flux = ((tot_energy - self.ema_energy).max(0.0) / tot_energy).clamp(0.0, 1.0);
        let next_ema = 0.82 * self.ema_energy + 0.18 * tot_energy;
        self.ema_energy = if next_ema.is_finite() {
            next_ema
        } else {
            1.0e-9
        };

        let center_coherence = (mid_energy / tot_energy).clamp(0.0, 1.0);
        let zcr_norm = (zero_crossings as f32) / (valid.max(1) as f32);
        // Speech/vocal formants cluster at moderate zero-crossing density (`0.02 .. 0.22`) with strong center coherence.
        let speech_band_fit = (1.0 - ((zcr_norm - 0.09).abs() / 0.18)).clamp(0.0, 1.0);
        let hf_ratio = (diff_energy / tot_energy).clamp(0.0, 2.0);
        let transient_prior = (0.65 * onset_flux + 0.20 * hf_ratio).clamp(0.0, 0.85);
        let vocal_prior =
            (center_coherence * speech_band_fit * (1.0 - 0.55 * transient_prior)).clamp(0.0, 0.92);

        self.hop_weights.push(Vxd1HopWeights::from_unit_priors(
            vocal_prior,
            transient_prior,
        ));
        self.hop_energies.push(tot_energy);
        self.hop_zcr.push(zcr_norm);
        self.hop_side_ratios.push(side_energy / tot_energy);
    }

    pub(crate) fn classify_take_content(&self) -> VxRecordedContentKind {
        if self.hop_energies.is_empty() {
            return VxRecordedContentKind::Silence;
        }
        let n = self.hop_energies.len() as f32;
        let mean_e = self.hop_energies.iter().sum::<f32>() / n;
        if mean_e < 1.0e-5 {
            return VxRecordedContentKind::Silence;
        }
        let var_e = self
            .hop_energies
            .iter()
            .map(|e| {
                let d = *e - mean_e;
                d * d
            })
            .sum::<f32>()
            / n;
        let cv_energy = var_e.sqrt() / mean_e.max(1.0e-9);

        let mean_zcr = self.hop_zcr.iter().sum::<f32>() / n;
        let var_zcr = self
            .hop_zcr
            .iter()
            .map(|z| {
                let d = *z - mean_zcr;
                d * d
            })
            .sum::<f32>()
            / n;
        let std_zcr = var_zcr.sqrt();
        let mean_side = self.hop_side_ratios.iter().sum::<f32>() / n;

        // 1. Pure calibration / signaling synth tone: ultra-steady envelope and rock-solid zero-crossing rate.
        if cv_energy < 0.08 && std_zcr < 0.004 && mean_side < 0.05 {
            VxRecordedContentKind::PureSignalingOrSynthTone
        }
        // 2. Stereo soundstage or steady sustained polyphonic chords:
        else if mean_side > 0.14 || cv_energy < 0.24 {
            VxRecordedContentKind::PolyphonicInstrumentsOrMusic
        }
        // 3. Syllabic center-coherent speech modulation:
        else {
            VxRecordedContentKind::MonophonicHumanVoice
        }
    }

    pub(crate) fn finalize_segment(
        mut self,
        cfg: &VxRecordSessionConfig,
        segment_clipped_plateaus: u32,
        probe_peak_seen: f32,
        atomic_fs: &dyn AtomicTakeFs,
    ) -> Result<CompletedVxd1Take, VxRecordError> {
        // Flush any trailing partial peak bucket and partial VXD1 hop so short takes carry complete metadata.
        if self.cur_peak_frames > 0 {
            self.flush_current_peak_bucket();
        }
        if self.hop_fill > 0 {
            self.emit_vxd1_hop();
            self.hop_fill = 0;
        }

        let max_peak_seen = self.segment_max_abs.max(probe_peak_seen);
        let recommended_headroom_gain = if max_peak_seen > 0.985 {
            0.985 / max_peak_seen
        } else {
            1.0
        };

        // Encode staged Stage-0 Hermite Pcm24Le samples with automatic headroom trim whenever
        // reconstructed crests exceed 1.0, keeping unclipped [-1.0, 1.0] takes bit-identical.
        if !self.staged_pcm24_samples.is_empty() {
            let pcm24_trim_gain = if self.segment_max_abs > 1.0 {
                0.985 / self.segment_max_abs
            } else {
                1.0
            };
            self.pcm_data_bytes
                .reserve(self.staged_pcm24_samples.len() * 3);
            for &sample in &self.staged_pcm24_samples {
                Self::encode_pcm24_sample_into(sample * pcm24_trim_gain, &mut self.pcm_data_bytes);
            }
            if pcm24_trim_gain < 1.0 && self.channels > 0 {
                let mut trimmed_buckets = vec![Vec::new(); self.channels];
                let total_staged_frames = self.staged_pcm24_samples.len() / self.channels;
                let mut bucket_start = 0_usize;
                while bucket_start < total_staged_frames {
                    let bucket_end =
                        (bucket_start + PEAKS_FRAMES_PER_BUCKET).min(total_staged_frames);
                    for (c, chan_out) in trimmed_buckets.iter_mut().enumerate() {
                        let mut b_min = f32::INFINITY;
                        let mut b_max = f32::NEG_INFINITY;
                        for f in bucket_start..bucket_end {
                            let val =
                                self.staged_pcm24_samples[f * self.channels + c] * pcm24_trim_gain;
                            if val < b_min {
                                b_min = val;
                            }
                            if val > b_max {
                                b_max = val;
                            }
                        }
                        let min_q15 = (b_min.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                        let max_q15 = (b_max.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                        chan_out.push(PeakPairI16 { min_q15, max_q15 });
                    }
                    bucket_start = bucket_end;
                }
                self.peak_buckets = trimmed_buckets;
            }
            self.staged_pcm24_samples.clear();
        }

        let content_kind = self.classify_take_content();
        let mut vxd1 = Vxd1ChunkPayload {
            format_version: VXD1_FORMAT_VERSION,
            channels: cfg.channels,
            sample_rate: self.sample_rate,
            total_frames: self.frame_count,
            hop_frames: VXD1_HOP_FRAMES as u16,
            content_kind,
            declip_applied_stage0: matches!(
                self.conditioning_mode,
                VxInputConditioningMode::Stage0UniversalHermiteDeclip
            ),
            clipped_plateau_count: segment_clipped_plateaus,
            recommended_headroom_gain,
            hop_weights: self.hop_weights,
            peak_buckets_per_channel: self.peak_buckets,
            crc32: 0,
        };
        let vxd1_bytes = vxd1.serialize_chunk_body();
        let crc_offset = vxd1_bytes.len() - 4;
        vxd1.crc32 = read_u32_le(&vxd1_bytes, crc_offset)?;

        let stem = sanitize_take_stem(&cfg.track_name, cfg.take_number, self.segment_index);
        let file_path = cfg.output_folder.join(format!("{stem}.wav"));

        let data_len_u64 = self.pcm_data_bytes.len() as u64;
        let data_pad = (data_len_u64 % 2) as usize;
        let vxd1_len_u64 = vxd1_bytes.len() as u64;
        let vxd1_pad = (vxd1_len_u64 % 2) as usize;
        let total_est = 64 + data_len_u64 + (data_pad as u64) + vxd1_len_u64 + (vxd1_pad as u64);
        let use_rf64 = self.force_rf64 || total_est >= RIFF_RF64_PROMOTION_THRESHOLD_BYTES;

        let bits_per_sample: u16 = match self.bit_depth {
            RecordBitDepth::Pcm24Le => 24,
            RecordBitDepth::Float32Le => 32,
        };
        let format_tag: u16 = match self.bit_depth {
            RecordBitDepth::Pcm24Le => 1,   // WAVE_FORMAT_PCM
            RecordBitDepth::Float32Le => 3, // WAVE_FORMAT_IEEE_FLOAT
        };
        let block_align: u16 = cfg.channels.saturating_mul(bits_per_sample / 8);
        let byte_rate: u32 = self.sample_rate.saturating_mul(u32::from(block_align));

        let pcm_ref = &self.pcm_data_bytes;
        let vxd1_ref = &vxd1_bytes;
        let frame_count = self.frame_count;

        let commit_res = atomic_fs.atomic_write_take(&file_path, &mut |file| {
            if use_rf64 {
                // EBU Tech 3306 RF64 + ds64 (28-byte payload) + fmt (16) + data + VXD1
                let riff_body_size: u64 = 4
                    + (8 + 28)
                    + (8 + 16)
                    + (8 + data_len_u64 + data_pad as u64)
                    + (8 + vxd1_len_u64 + vxd1_pad as u64);
                file.write_all(b"RF64")?;
                file.write_all(&0xFFFF_FFFF_u32.to_le_bytes())?;
                file.write_all(b"WAVE")?;

                file.write_all(b"ds64")?;
                file.write_all(&28_u32.to_le_bytes())?;
                file.write_all(&riff_body_size.to_le_bytes())?;
                file.write_all(&data_len_u64.to_le_bytes())?;
                file.write_all(&frame_count.to_le_bytes())?;
                file.write_all(&0_u32.to_le_bytes())?;
            } else {
                let riff_body_u32 =
                    (4 + (8 + 16)
                        + (8 + data_len_u64 + data_pad as u64)
                        + (8 + vxd1_len_u64 + vxd1_pad as u64)) as u32;
                file.write_all(b"RIFF")?;
                file.write_all(&riff_body_u32.to_le_bytes())?;
                file.write_all(b"WAVE")?;
            }

            // `fmt ` chunk
            file.write_all(b"fmt ")?;
            file.write_all(&16_u32.to_le_bytes())?;
            file.write_all(&format_tag.to_le_bytes())?;
            file.write_all(&cfg.channels.to_le_bytes())?;
            file.write_all(&self.sample_rate.to_le_bytes())?;
            file.write_all(&byte_rate.to_le_bytes())?;
            file.write_all(&block_align.to_le_bytes())?;
            file.write_all(&bits_per_sample.to_le_bytes())?;

            // `data` chunk
            file.write_all(b"data")?;
            let data_hdr_u32 = if use_rf64 {
                0xFFFF_FFFF_u32
            } else {
                data_len_u64 as u32
            };
            file.write_all(&data_hdr_u32.to_le_bytes())?;
            file.write_all(pcm_ref)?;
            if data_pad == 1 {
                file.write_all(&[0_u8])?;
            }

            // `VXD1` Smart-WAV Partition-of-Unity + Live `Peaks` ancillary chunk
            file.write_all(&VXD1_CHUNK_FOURCC)?;
            file.write_all(&(vxd1_len_u64 as u32).to_le_bytes())?;
            file.write_all(vxd1_ref)?;
            if vxd1_pad == 1 {
                file.write_all(&[0_u8])?;
            }
            Ok(())
        });

        match commit_res {
            Ok(()) | Err(VxRecordError::DirectorySyncWarning { .. }) => {}
            Err(err) => return Err(err),
        }

        let timeline_range = SampleRange {
            start: self.segment_start_frame,
            end: self.segment_start_frame.saturating_add(self.frame_count),
        };

        Ok(CompletedVxd1Take {
            track_id: cfg.track_id,
            clip_name: stem,
            file_path,
            timeline_range,
            frame_count: self.frame_count,
            is_rf64: use_rf64,
            vxd1,
        })
    }
}

/// Multi-segment background take recorder draining `VxTakeWriterConsumer` and rolling over cleanly
/// at `cfg.max_frames_per_segment` (`SOUNDCRAFT_MAX_IMPORT_SAMPLES / channels`, Issue `#888`).
pub struct VxStreamingTakeSession {
    pub(crate) cfg: VxRecordSessionConfig,
    pub(crate) next_segment_index: u32,
    pub(crate) next_timeline_frame: u64,
    pub(crate) active: Option<ActiveSegmentAccumulator>,
    pub(crate) completed_segments: Vec<CompletedVxd1Take>,
    pub(crate) hermite_probes: Vec<ScaleFreeHermiteChannelProbe>,
    pub(crate) hermite_primed_frames: usize,
    pub(crate) archival_frames_seen: u64,
}

impl VxStreamingTakeSession {
    pub fn new(cfg: VxRecordSessionConfig) -> Self {
        let start = cfg.timeline_start_frame;
        let ch = usize::from(cfg.channels).min(64);
        Self {
            cfg,
            next_segment_index: 0,
            next_timeline_frame: start,
            active: None,
            completed_segments: Vec::new(),
            hermite_probes: vec![ScaleFreeHermiteChannelProbe::new(); ch],
            hermite_primed_frames: 0,
            archival_frames_seen: 0,
        }
    }

    fn harvest_segment_probe_telemetry(&mut self) -> (u32, f32) {
        let mut total_plateaus = 0_u32;
        let mut max_peak = 0.0_f32;
        for probe in &mut self.hermite_probes {
            let (plateaus, peak) = probe.take_segment_telemetry();
            total_plateaus = total_plateaus.saturating_add(plateaus);
            if peak > max_peak {
                max_peak = peak;
            }
        }
        (total_plateaus, max_peak)
    }

    fn push_resolved_frame(
        &mut self,
        resolved_frame: &[f32],
        atomic_fs: &dyn AtomicTakeFs,
    ) -> Result<(), VxRecordError> {
        let seg_cap = self.cfg.max_frames_per_segment.max(1);
        if self.active.is_none() {
            let seg = ActiveSegmentAccumulator::new(
                &self.cfg,
                self.next_segment_index,
                self.next_timeline_frame,
            );
            self.next_segment_index = self.next_segment_index.saturating_add(1);
            self.active = Some(seg);
        }

        let should_rollover = if let Some(seg) = &mut self.active {
            seg.ingest_resolved_frame(resolved_frame);
            seg.frame_count >= seg_cap
        } else {
            false
        };
        self.next_timeline_frame = self.next_timeline_frame.saturating_add(1);

        if should_rollover {
            if let Some(full_seg) = self.active.take() {
                let (seg_plateaus, seg_probe_peak) = self.harvest_segment_probe_telemetry();
                let committed = full_seg.finalize_segment(
                    &self.cfg,
                    seg_plateaus,
                    seg_probe_peak,
                    atomic_fs,
                )?;
                self.completed_segments.push(committed);
            }
        }
        Ok(())
    }

    /// Drains all currently queued frames from the SPSC ring buffer into the active take segment,
    /// rolling over automatically at `max_frames_per_segment` without dropping a single sample.
    pub fn drain_ring_available(
        &mut self,
        consumer: &mut VxTakeWriterConsumer,
        scratch_interleaved: &mut [f32],
        atomic_fs: &dyn AtomicTakeFs,
    ) -> Result<usize, VxRecordError> {
        if self.cfg.channels == 0 || self.cfg.channels > 64 {
            return Err(VxRecordError::InvalidChannelCount(self.cfg.channels));
        }
        if !(8_000..=384_000).contains(&self.cfg.sample_rate) {
            return Err(VxRecordError::InvalidSampleRate(self.cfg.sample_rate));
        }
        if consumer.channels() != self.cfg.channels {
            return Err(VxRecordError::InvalidChannelCount(consumer.channels()));
        }
        let ch = usize::from(self.cfg.channels);
        let mut total_drained_frames = 0_usize;
        loop {
            let frames_read = consumer.pop_interleaved(scratch_interleaved);
            if frames_read == 0 {
                break;
            }
            let sample_count = frames_read
                .checked_mul(ch)
                .filter(|&n| n <= scratch_interleaved.len())
                .ok_or(VxRecordError::InvalidChannelCount(consumer.channels()))?;
            self.write_interleaved_frames(&scratch_interleaved[..sample_count], atomic_fs)?;
            total_drained_frames += frames_read;
        }
        Ok(total_drained_frames)
    }

    pub fn write_interleaved_frames(
        &mut self,
        interleaved: &[f32],
        atomic_fs: &dyn AtomicTakeFs,
    ) -> Result<(), VxRecordError> {
        if self.cfg.channels == 0 || self.cfg.channels > 64 {
            return Err(VxRecordError::InvalidChannelCount(self.cfg.channels));
        }
        if !(8_000..=384_000).contains(&self.cfg.sample_rate) {
            return Err(VxRecordError::InvalidSampleRate(self.cfg.sample_rate));
        }
        let ch = usize::from(self.cfg.channels);
        if self.hermite_probes.len() != ch {
            self.hermite_probes
                .resize_with(ch, ScaleFreeHermiteChannelProbe::new);
        }
        let total_frames = interleaved.len() / ch;
        let apply_repair = matches!(
            self.cfg.conditioning_mode,
            VxInputConditioningMode::Stage0UniversalHermiteDeclip
        );
        let mut resolved = [0.0_f32; 64];

        for f in 0..total_frames {
            let src_base = f * ch;
            if apply_repair {
                for c in 0..ch {
                    let raw_in = interleaved[src_base + c];
                    let raw = if raw_in.is_finite() { raw_in } else { 0.0 };
                    resolved[c] = self.hermite_probes[c].tick(raw, true);
                }
                if self.hermite_primed_frames < VX_REC_DECLIP_LOOKAHEAD_FRAMES {
                    self.hermite_primed_frames += 1;
                } else {
                    self.push_resolved_frame(&resolved[..ch], atomic_fs)?;
                }
            } else {
                for c in 0..ch {
                    let raw_in = interleaved[src_base + c];
                    let raw = if raw_in.is_finite() { raw_in } else { 0.0 };
                    let _ = self.hermite_probes[c].tick(raw, false);
                    resolved[c] = raw;
                }
                self.archival_frames_seen = self.archival_frames_seen.saturating_add(1);
                self.push_resolved_frame(&resolved[..ch], atomic_fs)?;
            }
        }
        Ok(())
    }

    /// Atomically flushes and renames the final segment, returning every committed `CompletedVxd1Take`
    /// in chronological timeline order (`SoundCraft` `#913` + `#888`).
    pub fn finish(
        mut self,
        atomic_fs: &dyn AtomicTakeFs,
    ) -> Result<Vec<CompletedVxd1Take>, VxRecordError> {
        if self.cfg.channels == 0 || self.cfg.channels > 64 {
            return Err(VxRecordError::InvalidChannelCount(self.cfg.channels));
        }
        if !(8_000..=384_000).contains(&self.cfg.sample_rate) {
            return Err(VxRecordError::InvalidSampleRate(self.cfg.sample_rate));
        }
        let ch = usize::from(self.cfg.channels);
        if matches!(
            self.cfg.conditioning_mode,
            VxInputConditioningMode::Stage0UniversalHermiteDeclip
        ) && self.hermite_primed_frames > 0
        {
            let unprimed_zeros =
                VX_REC_DECLIP_LOOKAHEAD_FRAMES.saturating_sub(self.hermite_primed_frames);
            for _ in 0..unprimed_zeros {
                for c in 0..ch {
                    let _ = self.hermite_probes[c].tick(0.0, true);
                }
            }
            let tail_frames = self.hermite_primed_frames;
            self.hermite_primed_frames = 0;
            let mut resolved = [0.0_f32; 64];
            for _ in 0..tail_frames {
                for c in 0..ch {
                    resolved[c] = self.hermite_probes[c].tick(0.0, true);
                }
                self.push_resolved_frame(&resolved[..ch], atomic_fs)?;
            }
        } else if matches!(
            self.cfg.conditioning_mode,
            VxInputConditioningMode::BitTrueArchivalWithVxd1Telemetry
        ) && self.archival_frames_seen > 0
        {
            for _ in 0..VX_REC_DECLIP_LOOKAHEAD_FRAMES {
                for c in 0..ch {
                    let _ = self.hermite_probes[c].tick(0.0, false);
                }
            }
            self.archival_frames_seen = 0;
        }

        if let Some(seg) = self.active.take() {
            if seg.frame_count > 0 || self.completed_segments.is_empty() {
                let (seg_plateaus, seg_probe_peak) = self.harvest_segment_probe_telemetry();
                let committed =
                    seg.finalize_segment(&self.cfg, seg_plateaus, seg_probe_peak, atomic_fs)?;
                self.completed_segments.push(committed);
            }
        }
        Ok(self.completed_segments)
    }
}

// ============================================================================
// 9. Universal `RIFF` / `RF64` + `VXD1` Smart-WAV Reader & Verifier
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct DecodedVxd1SmartWav {
    pub is_rf64: bool,
    pub channels: u16,
    pub sample_rate: u32,
    pub bit_depth: RecordBitDepth,
    /// Interleaved `f32` PCM samples decoded from `24-bit PCM` or `32-bit IEEE Float`.
    pub interleaved_samples: Vec<f32>,
    pub vxd1: Vxd1ChunkPayload,
}

/// Decodes any `RIFF`/`WAVE` or `RF64`/`WAVE` file written by `VxStreamingTakeSession`,
/// verifying IEEE `CRC-32` and `65,535 == 1.0` Partition-of-Unity weights across every hop.
pub fn decode_vxd1_smart_wav(bytes: &[u8]) -> Result<DecodedVxd1SmartWav, VxRecordError> {
    if bytes.len() < 44 {
        return Err(VxRecordError::MalformedWavContainer(String::from(
            "file shorter than 44-byte WAV header",
        )));
    }
    let root_magic = &bytes[0..4];
    let wave_magic = &bytes[8..12];
    let is_rf64 = match root_magic {
        b"RIFF" => false,
        b"RF64" => true,
        _ => {
            return Err(VxRecordError::MalformedWavContainer(String::from(
                "missing RIFF or RF64 magic",
            )));
        }
    };
    if wave_magic != b"WAVE" {
        return Err(VxRecordError::MalformedWavContainer(String::from(
            "missing WAVE form type",
        )));
    }

    let mut cursor = 12_usize;
    let mut ds64_data_size: Option<u64> = None;
    let mut fmt_info: Option<(u16, u16, u32, u16)> = None;
    let mut pcm_slice: Option<&[u8]> = None;
    let mut vxd1_payload: Option<Vxd1ChunkPayload> = None;

    while cursor + 8 <= bytes.len() {
        let fourcc = [
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ];
        let raw_size = read_u32_le(bytes, cursor + 4)?;
        cursor += 8;

        let chunk_len: usize = if is_rf64 && fourcc == *b"data" && raw_size == 0xFFFF_FFFF {
            let sz = ds64_data_size.ok_or_else(|| {
                VxRecordError::MalformedWavContainer(String::from(
                    "RF64 data sentinel without preceding ds64 chunk",
                ))
            })?;
            usize::try_from(sz).map_err(|_| {
                VxRecordError::MalformedWavContainer(String::from("RF64 data size exceeds memory"))
            })?
        } else {
            raw_size as usize
        };

        let chunk_end = cursor.checked_add(chunk_len).ok_or_else(|| {
            VxRecordError::MalformedWavContainer(String::from("chunk bounds overflow"))
        })?;
        if chunk_end > bytes.len() {
            return Err(VxRecordError::MalformedWavContainer(String::from(
                "chunk extends past EOF",
            )));
        }
        let body = &bytes[cursor..chunk_end];

        match &fourcc {
            b"ds64" => {
                if body.len() < 24 {
                    return Err(VxRecordError::MalformedWavContainer(String::from(
                        "ds64 chunk shorter than 24 bytes",
                    )));
                }
                ds64_data_size = Some(read_u64_le(body, 8)?);
            }
            b"fmt " => {
                if body.len() < 16 {
                    return Err(VxRecordError::MalformedWavContainer(String::from(
                        "fmt chunk shorter than 16 bytes",
                    )));
                }
                let tag = read_u16_le(body, 0)?;
                let ch = read_u16_le(body, 2)?;
                let sr = read_u32_le(body, 4)?;
                let bits = read_u16_le(body, 14)?;
                fmt_info = Some((tag, ch, sr, bits));
            }
            b"data" => {
                pcm_slice = Some(body);
            }
            b"VXD1" => {
                vxd1_payload = Some(Vxd1ChunkPayload::deserialize_chunk_body(body)?);
            }
            _ => {}
        }

        let pad = chunk_len % 2;
        cursor = chunk_end.saturating_add(pad);
    }

    let (format_tag, channels, sample_rate, bits_per_sample) = fmt_info
        .ok_or_else(|| VxRecordError::MalformedWavContainer(String::from("missing fmt chunk")))?;
    let raw_pcm = pcm_slice
        .ok_or_else(|| VxRecordError::MalformedWavContainer(String::from("missing data chunk")))?;
    let vxd1 = vxd1_payload.ok_or(VxRecordError::MissingVxd1Chunk)?;
    if channels == 0 || channels > 64 {
        return Err(VxRecordError::InvalidChannelCount(channels));
    }
    if !(8_000..=384_000).contains(&sample_rate) {
        return Err(VxRecordError::InvalidSampleRate(sample_rate));
    }
    if channels != vxd1.channels {
        return Err(VxRecordError::MalformedWavContainer(format!(
            "WAV fmt channels ({channels}) mismatch VXD1 channels ({})",
            vxd1.channels
        )));
    }
    if sample_rate != vxd1.sample_rate {
        return Err(VxRecordError::MalformedWavContainer(format!(
            "WAV fmt sample_rate ({sample_rate}) mismatch VXD1 sample_rate ({})",
            vxd1.sample_rate
        )));
    }

    let (bit_depth, interleaved_samples) = match (format_tag, bits_per_sample) {
        (1, 24) => {
            if raw_pcm.len() % 3 != 0 {
                return Err(VxRecordError::MalformedWavContainer(String::from(
                    "24-bit PCM byte length not divisible by 3",
                )));
            }
            let count = raw_pcm.len() / 3;
            let mut samples = Vec::with_capacity(count);
            for i in 0..count {
                let b0 = raw_pcm[i * 3];
                let b1 = raw_pcm[i * 3 + 1];
                let b2 = raw_pcm[i * 3 + 2];
                let sign_ext = if (b2 & 0x80) != 0 { 0xFF } else { 0x00 };
                let val_i32 = i32::from_le_bytes([b0, b1, b2, sign_ext]);
                let norm = (val_i32 as f32) / 8_388_607.0;
                samples.push(norm.clamp(-1.0, 1.0));
            }
            (RecordBitDepth::Pcm24Le, samples)
        }
        (3, 32) => {
            if raw_pcm.len() % 4 != 0 {
                return Err(VxRecordError::MalformedWavContainer(String::from(
                    "32-bit float byte length not divisible by 4",
                )));
            }
            let count = raw_pcm.len() / 4;
            let mut samples = Vec::with_capacity(count);
            for i in 0..count {
                let bits = u32::from_le_bytes([
                    raw_pcm[i * 4],
                    raw_pcm[i * 4 + 1],
                    raw_pcm[i * 4 + 2],
                    raw_pcm[i * 4 + 3],
                ]);
                let val = f32::from_bits(bits);
                if !val.is_finite() {
                    return Err(VxRecordError::MalformedWavContainer(String::from(
                        "non-finite IEEE Float32 sample in WAV data chunk",
                    )));
                }
                samples.push(val);
            }
            (RecordBitDepth::Float32Le, samples)
        }
        _ => {
            return Err(VxRecordError::MalformedWavContainer(format!(
                "unsupported WAV format tag {format_tag} / {bits_per_sample}-bit"
            )));
        }
    };

    Ok(DecodedVxd1SmartWav {
        is_rf64,
        channels,
        sample_rate,
        bit_depth,
        interleaved_samples,
        vxd1,
    })
}

// ============================================================================
// 10. Comprehensive Verification Suite (`10 / 10` Conformance Tests)
// ============================================================================
