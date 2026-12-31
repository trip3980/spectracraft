// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Bounded universal multi-codec audio decoder spoke (`crates/vc-instruments/src/universal_audio_decoder_spoke.rs`).

use craft_audio::{decode_with, dsd, flac, peaks::Peaks, qoa, DecodeOptions};
use craft_sniff::{identify, Kind as SniffKind, HEAD as SNIFF_HEAD_BYTES};
use vc_codec::{probe_and_decode_any_dual_codec_container, DecodedVcs1Pocket};

use super::{flush_subnormal_f32, UniversalDecodedAudioAsset};

/// Decodes any supported audio file buffer (`WAV/BWF/RF64/BW64`, `AIFF/AIFF-C`, `FLAC`, `ALAC`,
/// `AAC/M4A`, `Opus`, `Ogg Vorbis`, `MP1/MP2/MP3`, `AC-3/E-AC-3`, `QOA`, `DSD DSF/DSDIFF`,
/// `Matroska/WebM/MP4` audio tracks, and `VCS1MSB1` Dual-Codec carriers) into subnormal-flushed
/// planar `f32` channels plus a `craft_audio::peaks::Peaks` waveform pyramid, enforcing
/// `max_samples` across every codec branch including QOA and DSD.
pub fn decode_any_supported_audio_bytes(
    bytes: &[u8],
    extension_hint: Option<&str>,
    max_samples: u64,
) -> Result<UniversalDecodedAudioAsset, String> {
    if bytes.is_empty() {
        return Err(String::from("audio payload is empty"));
    }
    let head_slice = &bytes[..bytes.len().min(SNIFF_HEAD_BYTES)];
    let sniffed_kind = identify(head_slice);
    let sniffed_mime = sniffed_kind.map(SniffKind::mime_type);
    let ext_lower = extension_hint
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .or_else(|| sniffed_kind.map(|k| String::from(k.extension())));

    let dual_codec_pocket = probe_and_decode_any_dual_codec_container(bytes)
        .ok()
        .flatten()
        .map(|(_kind, pocket)| pocket);
    let sample_cap = max_samples.clamp(1_024, 128 * 1024 * 1024);

    let is_flac = bytes.starts_with(b"fLaC")
        || sniffed_kind == Some(SniffKind::Flac)
        || ext_lower.as_deref() == Some("flac");
    if is_flac {
        let dec = flac::decode_with_limit(bytes, sample_cap)
            .map_err(|err| format!("FLAC decode failed: {err}"))?;
        let bps = u32::from(dec.info.bits_per_sample.clamp(4, 32));
        let scale = ((1_u64 << (bps - 1)) as f32).max(1.0);
        let mut planar: Vec<Vec<f32>> = Vec::with_capacity(dec.channels.len());
        for ch_i32 in &dec.channels {
            let ch_f32: Vec<f32> = ch_i32
                .iter()
                .map(|&v| flush_subnormal_f32((v as f32) / scale))
                .collect();
            planar.push(ch_f32);
        }
        return finalize_decoded_asset(
            "FLAC (RFC 9639)",
            sniffed_mime,
            dec.info.sample_rate,
            planar,
            dual_codec_pocket,
        );
    }

    if bytes.starts_with(b"qoaf") || ext_lower.as_deref() == Some("qoa") {
        let dec = qoa::decode(bytes).map_err(|err| format!("QOA decode failed: {err}"))?;
        let n_ch = (dec.channels.len().max(1)) as u64;
        let frame_cap = usize::try_from((sample_cap / n_ch).max(1)).unwrap_or(usize::MAX);
        let mut planar: Vec<Vec<f32>> = Vec::with_capacity(dec.channels.len());
        for ch_i16 in &dec.channels {
            let ch_f32: Vec<f32> = ch_i16
                .iter()
                .take(frame_cap)
                .map(|&v| flush_subnormal_f32(f32::from(v) / 32_768.0))
                .collect();
            planar.push(ch_f32);
        }
        return finalize_decoded_asset(
            "QOA (Quite OK Audio)",
            sniffed_mime,
            dec.sample_rate,
            planar,
            dual_codec_pocket,
        );
    }

    let is_dsd = bytes.starts_with(b"DSD ")
        || (bytes.len() >= 12 && &bytes[0..4] == b"FRM8" && &bytes[8..12] == b"DSD ")
        || matches!(ext_lower.as_deref(), Some("dsf" | "dff"));
    if is_dsd {
        let dec = dsd::decode(bytes).map_err(|err| format!("DSD decode failed: {err}"))?;
        let n_ch = (dec.channels.len().max(1)) as u64;
        let frame_cap = usize::try_from((sample_cap / n_ch).max(1)).unwrap_or(usize::MAX);
        let mut planar: Vec<Vec<f32>> = Vec::with_capacity(dec.channels.len());
        for ch in &dec.channels {
            planar.push(
                ch.iter()
                    .take(frame_cap)
                    .map(|&v| flush_subnormal_f32(v))
                    .collect(),
            );
        }
        return finalize_decoded_asset(
            "DSD 1-Bit Decimated PCM",
            sniffed_mime,
            dec.sample_rate,
            planar,
            dual_codec_pocket,
        );
    }

    let opts = DecodeOptions::default().with_max_samples(sample_cap);
    let (info, buf) = decode_with(bytes, ext_lower.as_deref(), &opts)
        .map_err(|err| format!("native craft-audio decode failed: {err}"))?;
    let mut planar: Vec<Vec<f32>> = Vec::with_capacity(buf.channels.len());
    for ch in &buf.channels {
        planar.push(ch.iter().map(|&v| flush_subnormal_f32(v)).collect());
    }
    let label = format!("{:?}/{:?}", info.container, info.codec);
    finalize_decoded_asset(
        &label,
        sniffed_mime,
        buf.sample_rate,
        planar,
        dual_codec_pocket,
    )
}

pub(crate) fn finalize_decoded_asset(
    label: &str,
    sniffed_mime: Option<&'static str>,
    sample_rate: u32,
    mut planar: Vec<Vec<f32>>,
    dual_codec_pocket: Option<DecodedVcs1Pocket>,
) -> Result<UniversalDecodedAudioAsset, String> {
    if sample_rate == 0 || planar.is_empty() {
        return Err(String::from(
            "decoded audio stream contained zero channels or zero sample rate",
        ));
    }
    let frames = planar.iter().map(Vec::len).min().unwrap_or(0);
    if frames == 0 {
        return Err(String::from("decoded audio stream contained zero frames"));
    }
    let safe_rate = sample_rate.clamp(8_000, 384_000);
    let channels = u16::try_from(planar.len()).unwrap_or(u16::MAX);
    let mut peak = 0.0_f32;
    for ch in &mut planar {
        ch.truncate(frames);
        for s in ch.iter_mut() {
            let finite = if s.is_finite() { *s } else { 0.0 };
            *s = flush_subnormal_f32(finite);
            peak = peak.max(s.abs());
        }
    }
    let overview = Peaks::build(&planar[0]);
    Ok(UniversalDecodedAudioAsset {
        detected_codec_label: String::from(label),
        sniffed_mime,
        sample_rate: safe_rate,
        channels,
        frames,
        planar_channels: planar,
        overview_peak_levels: overview.num_levels(),
        global_peak_linear: peak,
        dual_codec_pocket_present: dual_codec_pocket.is_some(),
        dual_codec_pocket,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qoa_and_dsd_decoders_enforce_max_samples_cap() {
        let qoa_ch = vec![vec![6_000_i16; 2_048], vec![-6_000_i16; 2_048]];
        let qoa_bytes = qoa::encode(48_000, &qoa_ch).expect("QOA encode succeeds");
        let qoa_capped = decode_any_supported_audio_bytes(&qoa_bytes, Some("qoa"), 1_024)
            .expect("capped QOA decode succeeds");
        assert_eq!(qoa_capped.channels, 2);
        assert_eq!(qoa_capped.frames, 512);

        let pdm = vec![0x69_u8; 16_384];
        let dsf_bytes = dsd::encode_dsf(2_822_400, &[&pdm], (pdm.len() as u64) * 8, 4_096)
            .expect("DSF encode succeeds");
        let dsd_capped = decode_any_supported_audio_bytes(&dsf_bytes, Some("dsf"), 1_024)
            .expect("capped DSD decode succeeds");
        assert_eq!(dsd_capped.channels, 1);
        assert!(dsd_capped.frames <= 1_024);
    }

    #[test]
    fn decode_ieee_float32_wav_sanitizes_nan_and_infinity_samples() {
        let raw_words: [u32; 4] = [0x7FC0_0000, 0x7F80_0000, 0xFF80_0000, 0.5_f32.to_bits()];
        let data_bytes: Vec<u8> = raw_words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let riff_size = 4_u32 + (8 + 16) + (8 + data_bytes.len() as u32);
        let mut wav = Vec::with_capacity(8 + riff_size as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_size.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&3_u16.to_le_bytes()); // WAVE_FORMAT_IEEE_FLOAT
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&48_000_u32.to_le_bytes());
        wav.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4_u16.to_le_bytes());
        wav.extend_from_slice(&32_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data_bytes.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data_bytes);

        let decoded = decode_any_supported_audio_bytes(&wav, Some("wav"), 4_096)
            .expect("IEEE Float32 WAV decode succeeds");
        assert!(decoded.global_peak_linear.is_finite());
        assert!((decoded.global_peak_linear - 0.5).abs() < 1.0e-6);
        assert!(decoded.planar_channels[0].iter().all(|s| s.is_finite()));
    }
}
