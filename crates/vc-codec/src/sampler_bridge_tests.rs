// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Adversarial unit tests for `crates/vc-codec/src/sampler_bridge.rs`.

use super::*;

#[test]
fn decode_wav_rejects_truncated_wave_format_extensible_header() {
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&44_u32.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&0xFFFE_u16.to_le_bytes()); // WAVE_FORMAT_EXTENSIBLE with only 16 bytes
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&48_000_u32.to_le_bytes());
    wav.extend_from_slice(&96_000_u32.to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&8_u32.to_le_bytes());
    wav.extend_from_slice(&[0_u8; 8]);
    assert!(
        decode_any_pcm_wav_and_smpl(&wav).is_err(),
        "Truncated 16-byte WAVE_FORMAT_EXTENSIBLE fmt chunk must be rejected"
    );
}

#[test]
fn apply_loop_crossfade_sanitizes_nan_inf_and_subnormal_values() {
    let mut buf = vec![0.25_f64; 64];
    buf[20] = f64::NAN;
    buf[44] = f64::INFINITY;
    buf[21] = 1.0e-22;
    buf[45] = 1.0e-22;
    apply_loop_crossfade(&mut buf, 24, 48, 8, true);
    assert!(buf[40..48]
        .iter()
        .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
}

#[test]
fn dspreset_passthrough_handles_preceding_stray_close_tag_and_vector_zone_clamps_384khz() {
    let xml = r#"<DecentSampler minVersion="1.0.0"><!-- </effects> --><effects><effect type="reverb"/></effects><groups><group><sample path="a.wav" rootNote="60" loNote="60" hiNote="60" loVel="1" hiVel="127"/></group></groups></DecentSampler>"#;
    let vocab = DsEngineVocabulary::default_embedded();
    let cat = import_and_validate_dspreset(xml, &vocab).expect("valid dspreset");
    assert!(
        cat.passthrough_blocks
            .iter()
            .any(|b| b == "<effects><effect type=\"reverb\"/></effects>"),
        "Passthrough extraction must pair open tag with subsequent closing tag"
    );

    let zone = VectorSampleZone {
        rel_sample_path: String::from("a.wav"),
        root_midi: 60,
        lo_midi: 60,
        hi_midi: 60,
        lo_vel: 1,
        hi_vel: 127,
        tuning_semitones: 0.0,
        seq_mode: String::from("always"),
        seq_position: 1,
        sample_rate: u32::MAX,
        duration_frames: 64,
        f0_hz: 440.0,
        harm_init_amp: [0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        harm_decay_per_s: [1.0; 10],
    };
    let pcm_extreme = zone.render_clean_pcm16();
    let mut zone_384 = zone;
    zone_384.sample_rate = 384_000;
    let pcm_384 = zone_384.render_clean_pcm16();
    assert_eq!(pcm_extreme, pcm_384);
}

#[test]
fn decode_wav_rejects_missing_fmt_zero_channels_16bit_float_and_flushes_subnormals() {
    // Breaking input 1: RIFF WAVE with data chunk before any fmt chunk
    let mut no_fmt_wav = Vec::new();
    no_fmt_wav.extend_from_slice(b"RIFF");
    no_fmt_wav.extend_from_slice(&40_u32.to_le_bytes());
    no_fmt_wav.extend_from_slice(b"WAVE");
    no_fmt_wav.extend_from_slice(b"data");
    no_fmt_wav.extend_from_slice(&32_u32.to_le_bytes());
    no_fmt_wav.extend_from_slice(&[0x10_u8; 32]);
    assert!(
        decode_any_pcm_wav_and_smpl(&no_fmt_wav).is_err(),
        "WAV without preceding fmt chunk must be rejected"
    );

    // Breaking input 2: WAVE_FORMAT_IEEE_FLOAT (tag 3) with 16-bit sample width
    let mut float16_wav = Vec::new();
    float16_wav.extend_from_slice(b"RIFF");
    float16_wav.extend_from_slice(&44_u32.to_le_bytes());
    float16_wav.extend_from_slice(b"WAVEfmt ");
    float16_wav.extend_from_slice(&16_u32.to_le_bytes());
    float16_wav.extend_from_slice(&3_u16.to_le_bytes()); // IEEE_FLOAT
    float16_wav.extend_from_slice(&1_u16.to_le_bytes()); // 1 channel
    float16_wav.extend_from_slice(&48_000_u32.to_le_bytes());
    float16_wav.extend_from_slice(&96_000_u32.to_le_bytes());
    float16_wav.extend_from_slice(&2_u16.to_le_bytes());
    float16_wav.extend_from_slice(&16_u16.to_le_bytes()); // 16-bit float (unsupported)
    float16_wav.extend_from_slice(b"data");
    float16_wav.extend_from_slice(&8_u32.to_le_bytes());
    float16_wav.extend_from_slice(&[0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C]);
    assert!(
        decode_any_pcm_wav_and_smpl(&float16_wav).is_err(),
        "16-bit WAVE_FORMAT_IEEE_FLOAT must not be misdecoded as signed 16-bit PCM"
    );

    // Breaking input 3: zero-channel fmt header
    let mut zero_ch_wav = float16_wav.clone();
    zero_ch_wav[20..22].copy_from_slice(&1_u16.to_le_bytes()); // PCM
    zero_ch_wav[22..24].copy_from_slice(&0_u16.to_le_bytes()); // 0 channels
    assert!(
        decode_any_pcm_wav_and_smpl(&zero_ch_wav).is_err(),
        "0-channel RIFF WAVE header must be rejected"
    );

    // Breaking input 4: 32-bit float WAV containing subnormal 1.0e-38_f32 and NaN samples
    let mut subnormal_wav = Vec::new();
    subnormal_wav.extend_from_slice(b"RIFF");
    subnormal_wav.extend_from_slice(&44_u32.to_le_bytes());
    subnormal_wav.extend_from_slice(b"WAVEfmt ");
    subnormal_wav.extend_from_slice(&16_u32.to_le_bytes());
    subnormal_wav.extend_from_slice(&3_u16.to_le_bytes());
    subnormal_wav.extend_from_slice(&1_u16.to_le_bytes());
    subnormal_wav.extend_from_slice(&48_000_u32.to_le_bytes());
    subnormal_wav.extend_from_slice(&192_000_u32.to_le_bytes());
    subnormal_wav.extend_from_slice(&4_u16.to_le_bytes());
    subnormal_wav.extend_from_slice(&32_u16.to_le_bytes());
    subnormal_wav.extend_from_slice(b"data");
    subnormal_wav.extend_from_slice(&8_u32.to_le_bytes());
    subnormal_wav.extend_from_slice(&1.0e-38_f32.to_le_bytes());
    subnormal_wav.extend_from_slice(&0.25_f32.to_le_bytes());
    let (_, mono, _) = decode_any_pcm_wav_and_smpl(&subnormal_wav).expect("valid 32f WAV");
    assert_eq!(mono.len(), 2);
    assert_eq!(
        mono[0], 0.0,
        "Subnormal IEEE float sample must flush to 0.0"
    );
    assert!((mono[1] - 0.25).abs() < 1.0e-6);
}

#[test]
fn dspreset_preflight_and_importer_ignore_commented_out_samples_and_bindings() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DecentSampler minVersion="1.15.0">
  <!-- <sample path="Samples/missing_draft.wav" rootNote="60"/> -->
  <!-- <binding level="nonexistent_level" type="nonexistent_type" parameter="NONEXISTENT_PARAM"/> -->
  <groups>
<group>
  <sample path="samples/piano_c4.wav" rootNote="60" loNote="60" hiNote="60"/>
</group>
  </groups>
</DecentSampler>"#;
    let archive_files = vec![String::from("Samples/Piano_C4.wav")];
    let (healed_xml, fixes) =
        preflight_and_heal_dspreset_paths(xml, &archive_files).expect("commented path ignored");
    assert_eq!(fixes.len(), 1);
    let vocab = DsEngineVocabulary::default_embedded();
    let catalog =
        import_and_validate_dspreset(&healed_xml, &vocab).expect("commented tags ignored");
    assert_eq!(catalog.zones.len(), 1);
    assert_eq!(catalog.zones[0].sample_path, "Samples/Piano_C4.wav");
    assert!(catalog.bindings.is_empty());
}

#[test]
fn pkzip_eocd_validation_xml_entity_healing_and_multiline_dspreset_sanitization() {
    assert!(
        read_pkzip_store(&[]).is_err(),
        "empty 0-byte buffer must fail PKZIP EOCD validation"
    );
    assert!(
        read_pkzip_store(&[0x50, 0x4B, 0x03]).is_err(),
        "truncated 3-byte archive must fail PKZIP EOCD validation"
    );
    let valid_zip = write_pkzip_store(&[("Samples/R&B_Kick.wav", b"RIFF")]);
    assert!(
        read_pkzip_store(&valid_zip[..valid_zip.len() - 10]).is_err(),
        "archive with truncated EOCD trailer must fail read_pkzip_store"
    );

    let (healed_amp, fixes_amp) = preflight_and_heal_dspreset_paths(
        "<sample path=\"samples/r&amp;b_kick.wav\"/>",
        &[String::from("Samples/R&B_Kick.wav")],
    )
    .expect("XML entity path should unescape during archive comparison and re-escape on heal");
    assert_eq!(fixes_amp.len(), 1);
    assert!(healed_amp.contains("path=\"Samples/R&amp;B_Kick.wav\""));

    let vocab = DsEngineVocabulary::default_embedded();
    let cat = import_and_validate_dspreset(
        "<DecentSampler><groups><group><sample\n path=\"../../escape.wav\" rootNote=\"60\"/></group></groups></DecentSampler>",
        &vocab,
    )
    .expect("multiline <sample\\n tag must parse");
    assert_eq!(cat.zones.len(), 1);
    assert_eq!(cat.zones[0].sample_path, "escape.wav");
}
