// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and integration tests for non-destructive batch mirror, `.vcpack` vault, and 6-container
//! bit-exact hybrid Dual-Codec pocket attachment and stripping.

use super::*;
use std::f64::consts::TAU;
use vc_codec::{
    build_minimal_mp3_with_xing_vbr_frame0, build_minimal_riff_wav_16bit,
    strip_vcs1_from_any_dual_codec_container, VCS1_MAGIC,
};

fn make_tone_wav(freq_hz: f64, sr: u32, frames: usize) -> Vec<u8> {
    let mut pcm = Vec::with_capacity(frames * 2);
    for n in 0..frames {
        let t = n as f64 / f64::from(sr);
        let s =
            (0.35 * (TAU * freq_hz * t).sin() + 0.12 * (TAU * 2.0 * freq_hz * t).sin()) * 32767.0;
        let q = s.round().clamp(-32767.0, 32767.0) as i16;
        pcm.push(q);
        pcm.push(q);
    }
    build_minimal_riff_wav_16bit(&pcm, sr, 2)
}

fn make_24bit_stereo_bw64(sr: u32, frames: usize) -> Vec<u8> {
    let channels = 2_u16;
    let bytes_per_sample = 3_usize;
    let block_align = channels * (bytes_per_sample as u16);
    let byte_rate = sr * u32::from(block_align);
    let mut pcm24 = Vec::with_capacity(frames * usize::from(block_align));
    for n in 0..frames {
        let t = (n as f64) / f64::from(sr);
        let l = (0.4 * (TAU * 220.0 * t).sin() * 8_388_607.0).round() as i32;
        let r = (0.35 * (TAU * 330.0 * t).cos() * 8_388_607.0).round() as i32;
        for sample in [l, r] {
            let le = sample.clamp(-8_388_608, 8_388_607).to_le_bytes();
            pcm24.extend_from_slice(&le[0..3]);
        }
    }
    let data_len64 = pcm24.len() as u64;
    let pad = (pcm24.len() & 1) as u64;
    let riff_size64 = 4_u64 + (8 + 28) + (8 + 16) + (8 + data_len64 + pad);

    let mut out = Vec::with_capacity((8 + riff_size64) as usize);
    out.extend_from_slice(b"BW64");
    out.extend_from_slice(&0xFFFF_FFFF_u32.to_le_bytes());
    out.extend_from_slice(b"WAVE");

    out.extend_from_slice(b"ds64");
    out.extend_from_slice(&28_u32.to_le_bytes());
    out.extend_from_slice(&riff_size64.to_le_bytes());
    out.extend_from_slice(&data_len64.to_le_bytes());
    out.extend_from_slice(&(frames as u64).to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&24_u16.to_le_bytes());

    out.extend_from_slice(b"data");
    out.extend_from_slice(&0xFFFF_FFFF_u32.to_le_bytes());
    out.extend_from_slice(&pcm24);
    if (pcm24.len() & 1) == 1 {
        out.push(0);
    }
    out
}

#[test]
fn non_destructive_mirrored_shadow_folder_vault_and_mp3_hybrid_batch_roundtrip() {
    let base = std::env::temp_dir().join(format!("sc_batch_mirror_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let src_root = base.join("Source_Archive_1000");
    let mirror_root = base.join("Vector_Shadow_Mirror");
    let vault_path = base.join("Vault/Consolidated_Library.vcpack");
    let hybrid_copy_root = base.join("Hybrid_Carrier_Copy");

    fs::create_dir_all(src_root.join("Strings/Cello")).unwrap();
    fs::create_dir_all(src_root.join("Keys/Steinway")).unwrap();
    fs::create_dir_all(src_root.join("Drums")).unwrap();

    let mut orig_digests: BTreeMap<PathBuf, (usize, u32)> = BTreeMap::new();
    for k in 0..30 {
        let p1 = src_root
            .join("Strings/Cello")
            .join(format!("Cello_Note_{k:03}.wav"));
        let b1 = make_tone_wav(110.0 + (k as f64) * 5.0, 44_100, 1_024);
        fs::write(&p1, &b1).unwrap();
        orig_digests.insert(p1, (b1.len(), crc32_ieee(&b1)));

        let p2 = src_root
            .join("Keys/Steinway")
            .join(format!("Grand_Vel_{k:03}.wav"));
        let b2 = make_tone_wav(220.0 + (k as f64) * 9.0, 44_100, 1_024);
        fs::write(&p2, &b2).unwrap();
        orig_digests.insert(p2, (b2.len(), crc32_ieee(&b2)));
    }

    let kick_wav_path = src_root.join("Drums/Kick.wav");
    let kick_wav_bytes = make_tone_wav(58.0, 44_100, 1_024);
    fs::write(&kick_wav_path, &kick_wav_bytes).unwrap();
    orig_digests.insert(
        kick_wav_path.clone(),
        (kick_wav_bytes.len(), crc32_ieee(&kick_wav_bytes)),
    );

    let aux_wav_path = src_root.join("Drums/AUX.wav");
    let aux_wav_bytes = make_tone_wav(196.0, 44_100, 1_024);
    fs::write(&aux_wav_path, &aux_wav_bytes).unwrap();
    orig_digests.insert(
        aux_wav_path.clone(),
        (aux_wav_bytes.len(), crc32_ieee(&aux_wav_bytes)),
    );

    let mp3_samples: Vec<f32> = (0..2_304)
        .map(|n| 0.3 * (TAU * 65.0 * (n as f64) / 44_100.0).sin() as f32)
        .collect();
    let mp3_buf = craft_audio::AudioBuffer {
        sample_rate: 44_100,
        channels: vec![mp3_samples.clone(), mp3_samples],
    };
    let mp3_opts = craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Mp3)
        .with_bit_depth(craft_audio::BitDepth::Int16);
    let kick_mp3_bytes = craft_audio::encode(&mp3_buf, &mp3_opts)
        .unwrap_or_else(|_| build_minimal_mp3_with_xing_vbr_frame0(3));
    let kick_mp3_path = src_root.join("Drums/Kick.mp3");
    fs::write(&kick_mp3_path, &kick_mp3_bytes).unwrap();
    orig_digests.insert(
        kick_mp3_path.clone(),
        (kick_mp3_bytes.len(), crc32_ieee(&kick_mp3_bytes)),
    );

    let bank = materialize_rosetta_204_signature_bank();

    // 1. Mode 1: Mirrored Vector Shadow Folder
    let mut cfg =
        BatchMirrorConfig::mirrored_folder_archival(src_root.clone(), mirror_root.clone());
    cfg.upward_body_lift_amount = 0.55;
    let rep1 = run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
    assert_eq!(rep1.discovered_audio_files, 63);
    assert_eq!(rep1.newly_processed_files, 63);
    assert_eq!(rep1.incremental_skipped_files, 0);
    assert_eq!(rep1.collision_disambiguated_files, 1);

    assert!(mirror_root
        .join("Strings/Cello/Cello_Note_000.vcs1")
        .is_file());
    assert!(mirror_root
        .join("Keys/Steinway/Grand_Vel_029.vcs1")
        .is_file());
    assert!(mirror_root.join("Drums/Kick.vcs1").is_file());
    assert!(mirror_root.join("Drums/Kick__mp3.vcs1").is_file());
    assert!(mirror_root.join("Drums/_AUX.vcs1").is_file());

    for (p, (exp_len, exp_crc)) in &orig_digests {
        let cur = fs::read(p).unwrap();
        assert_eq!(cur.len(), *exp_len);
        assert_eq!(crc32_ieee(&cur), *exp_crc);
    }

    let rep_resume = run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
    assert_eq!(rep_resume.newly_processed_files, 0);
    assert_eq!(rep_resume.incremental_skipped_files, 63);

    let moved_dir = base.join("Moved_Artist_Drive/Strings/Cello");
    fs::create_dir_all(&moved_dir).unwrap();
    let moved_cello = moved_dir.join("Cello_Note_007.wav");
    fs::copy(
        src_root.join("Strings/Cello/Cello_Note_007.wav"),
        &moved_cello,
    )
    .unwrap();
    let (matched_rec, decoded_pocket) =
        lookup_mirrored_vector_for_source_file(&mirror_root, &moved_cello).unwrap();
    assert_eq!(
        matched_rec.source_rel_path,
        "Strings/Cello/Cello_Note_007.wav"
    );
    assert!(matches!(
        decoded_pocket,
        DecodedVcs1Pocket::MultiSignalBundle(_)
    ));

    // 2. Mode 2: Single Consolidated .vcpack Catalog Vault
    let mut vault_cfg = cfg.clone();
    vault_cfg.output_mode = BatchOutputMode::ConsolidatedVcpackVault {
        vault_path: vault_path.clone(),
    };
    let rep_vault = run_non_destructive_batch_mirror(&vault_cfg, Some(&bank)).unwrap();
    assert_eq!(rep_vault.newly_processed_files, 63);
    assert!(vault_path.is_file());
    let (vault_rec, _) = lookup_vector_in_consolidated_vcpack_vault(
        &vault_path,
        Some("Keys/Steinway/Grand_Vel_012.wav"),
        None,
    )
    .unwrap();
    assert_eq!(
        vault_rec.vector_rel_path,
        "Keys/Steinway/Grand_Vel_012.vcs1"
    );
    assert!(lookup_vector_in_consolidated_vcpack_vault(
        &vault_path,
        Some("Drums/Kick.wav"),
        Some(vault_rec.pcm24_crc32),
    )
    .is_err());

    // 3. Mode 3: 6-Container Hybrid Dual-Codec Attach (including WAV + MP3 ID3v2.4 PRIV) + Strip
    let mut hybrid_cfg = cfg.clone();
    hybrid_cfg.output_mode = BatchOutputMode::AtomicHybridContainerAttach {
        copy_output_root: Some(hybrid_copy_root.clone()),
    };
    let rep_hybrid = run_non_destructive_batch_mirror(&hybrid_cfg, Some(&bank)).unwrap();
    assert_eq!(rep_hybrid.newly_processed_files, 63);

    let hybrid_mp3_bytes = fs::read(hybrid_copy_root.join("Drums/Kick.mp3")).unwrap();
    assert!(probe_any_dual_codec_container(&hybrid_mp3_bytes).is_some());

    let stripped_total = strip_hybrid_pockets_from_tree(&hybrid_copy_root).unwrap();
    assert_eq!(stripped_total, 63);
    let stripped_wav = fs::read(hybrid_copy_root.join("Drums/Kick.wav")).unwrap();
    assert_eq!(stripped_wav, kick_wav_bytes);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn attach_pocket_by_extension_sanitizes_non_finite_samples_and_extreme_rates() {
    let nan_l = [f32::NAN, f32::INFINITY, -0.5, 0.5];
    let nan_r = [f32::NEG_INFINITY, 0.25];
    let dummy_pocket = [1_u8, 2, 3, 4, 5, 6, 7, 8];
    let bw64_header = b"BW64\x00\x00\x00\x00WAVE";
    let (bw64_out, _) =
        attach_pocket_by_extension("bw64", bw64_header, &nan_l, &nan_r, u32::MAX, &dummy_pocket)
            .expect("BW64 attach sanitizes non-finite samples and clamps u32::MAX rate");
    assert!(!bw64_out.is_empty());

    let (aiff_out, _) = attach_pocket_by_extension("aiff", b"", &nan_l, &nan_r, 0, &dummy_pocket)
        .expect("AIFF attach sanitizes non-finite samples and clamps 0 Hz rate");
    assert!(!aiff_out.is_empty());
    assert!(
        attach_pocket_by_extension("ogg", b"OggS", &nan_l, &nan_r, 48_000, &dummy_pocket).is_err()
    );
}

#[test]
fn attach_pocket_by_extension_preserves_24bit_stereo_aiff_and_bw64_bit_exact_on_strip() {
    let mut pocket = Vec::from(&VCS1_MAGIC[..]);
    pocket.extend_from_slice(b"MSB1_BIT_EXACT_POCKET_PAYLOAD");

    let left: Vec<f32> = (0..129).map(|i| (i as f32 - 64.0) / 128.0).collect();
    let right: Vec<f32> = (0..129).map(|i| (64.0 - i as f32) / 128.0).collect();
    let aiff_buf = craft_audio::AudioBuffer {
        sample_rate: 96_000,
        channels: vec![left.clone(), right.clone()],
    };
    let aiff_24bit = craft_audio::encode(
        &aiff_buf,
        &craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Aiff)
            .with_bit_depth(craft_audio::BitDepth::Int24),
    )
    .expect("24-bit stereo AIFF encode succeeds");

    let (aiff_hybrid, _) =
        attach_pocket_by_extension("aiff", &aiff_24bit, &left, &right, 96_000, &pocket)
            .expect("24-bit stereo AIFF pocket attach succeeds");
    let (_, recovered_aiff_pocket) =
        probe_any_dual_codec_container(&aiff_hybrid).expect("AIFF Dual-Codec pocket probes");
    assert_eq!(recovered_aiff_pocket, pocket);
    let stripped_aiff =
        strip_vcs1_from_any_dual_codec_container(&aiff_hybrid).expect("AIFF pocket strip succeeds");
    assert_eq!(stripped_aiff, aiff_24bit);

    let bw64_24bit = make_24bit_stereo_bw64(96_000, 129);
    let (bw64_hybrid, _) =
        attach_pocket_by_extension("bw64", &bw64_24bit, &left, &right, 96_000, &pocket)
            .expect("24-bit stereo BW64 pocket attach succeeds");
    let (_, recovered_bw64_pocket) =
        probe_any_dual_codec_container(&bw64_hybrid).expect("BW64 Dual-Codec pocket probes");
    assert_eq!(recovered_bw64_pocket, pocket);
    let stripped_bw64 =
        strip_vcs1_from_any_dual_codec_container(&bw64_hybrid).expect("BW64 pocket strip succeeds");
    assert_eq!(stripped_bw64, bw64_24bit);
}

#[test]
fn lookup_mirrored_vector_rejects_parent_escape_and_absolute_vector_rel_path() {
    let base = std::env::temp_dir().join(format!(
        "sc_batch_mirror_traversal_guard_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let src_root = base.join("src");
    let mirror_root = base.join("mirror");
    fs::create_dir_all(&src_root).expect("create src dir");
    fs::create_dir_all(&mirror_root).expect("create mirror dir");

    let wav_path = src_root.join("Tone.wav");
    let wav_bytes = make_tone_wav(220.0, 48_000, 1_024);
    fs::write(&wav_path, &wav_bytes).expect("write source wav");

    let cfg = BatchMirrorConfig::mirrored_folder_archival(src_root.clone(), mirror_root.clone());
    run_non_destructive_batch_mirror(&cfg, None).expect("initial mirror succeeds");

    let idx_path = mirror_root.join(VECTOR_MIRROR_INDEX_FILENAME);
    let orig_json = fs::read_to_string(&idx_path).expect("read mirror index");

    for bad_rel in ["../../outside_mirror.vcs1", "/etc/hostname"] {
        let mut tampered: VectorMirrorCatalogIndex =
            serde_json::from_str(&orig_json).expect("parse index");
        tampered.records[0].vector_rel_path = String::from(bad_rel);
        fs::write(
            &idx_path,
            serde_json::to_string_pretty(&tampered).expect("serialize tampered index"),
        )
        .expect("write tampered index");
        assert!(
            lookup_mirrored_vector_for_source_file(&mirror_root, &wav_path).is_err(),
            "lookup_mirrored_vector_for_source_file must reject unsafe vector_rel_path {bad_rel}"
        );
    }

    let _ = fs::remove_dir_all(&base);
}
