// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial container tests for `crates/vc-codec/src/containers.rs`.

use super::*;

#[test]
fn verify_id3v24_synchsafe_bijection_and_mpeg_sync_escape_morphism() {
    for &v in &[0_u32, 1, 127, 128, 16_383, 16_384, 2_097_151, 0x0FFF_FFFF] {
        let enc = encode_id3v24_synchsafe_u28(v).unwrap();
        assert!(enc.iter().all(|b| (b & 0x80) == 0));
        assert_eq!(decode_id3v24_synchsafe_u28(enc).unwrap(), v);
    }
    assert!(encode_id3v24_synchsafe_u28(0x1000_0000).is_err());
    assert!(decode_id3v24_synchsafe_u28([0x80, 0x00, 0x00, 0x01]).is_err());

    let adversarial = vec![
        0x56, 0x43, 0x53, 0x31, 0xFF, 0xFB, 0x90, 0xFF, 0xE0, 0xFF, 0x00, 0x12, 0xFF, 0x7F, 0xFF,
    ];
    let unsynced = unsynchronise_id3v24_payload(&adversarial);
    for win in unsynced.windows(2) {
        assert!(
            !(win[0] == 0xFF && win[1] >= 0xE0),
            "Forbidden 11-bit MPEG sync survived unsynchronisation!"
        );
    }
    assert_ne!(unsynced.last().copied(), Some(0xFF));
    let recovered = deunsynchronise_id3v24_payload(&unsynced);
    assert_eq!(recovered, adversarial);
}

#[test]
fn verify_mp3_id3v24_xing_frame0_preservation_and_all_6_container_bit_exact_strip() {
    let mut pocket = b"VCS1MSB1_TEST_POCKET_".to_vec();
    pocket.extend_from_slice(&[0xFF, 0xFB, 0xFF, 0x00, 0xFF, 0xFA, 0x42, 0xFF]);

    // 1. MP3 with Frame-0 Info/LAME gapless VBR header
    let orig_mp3 = build_minimal_mp3_with_xing_vbr_frame0(4);
    let hybrid_mp3 = embed_vcs1_in_mp3_id3v24(&orig_mp3, &pocket).unwrap();
    let (kind, probed_mp3) = probe_any_dual_codec_container(&hybrid_mp3).unwrap();
    assert_eq!(kind, DualCodecContainerKind::Id3v24Mp3);
    assert_eq!(probed_mp3, pocket);

    // Verify zero false 0xFFE MPEG sync bytes inside the ID3v2.4 tag prefix
    let tag_body_len =
        decode_id3v24_synchsafe_u28([hybrid_mp3[6], hybrid_mp3[7], hybrid_mp3[8], hybrid_mp3[9]])
            .unwrap() as usize;
    let id3_slice = &hybrid_mp3[..10 + tag_body_len];
    for win in id3_slice.windows(2) {
        assert!(!(win[0] == 0xFF && win[1] >= 0xE0));
    }
    // Frame 0 immediately after ID3v2.4 tag MUST still be the untouched Info/LAME frame!
    assert_eq!(&hybrid_mp3[10 + tag_body_len..], orig_mp3.as_slice());

    let stripped_mp3 = strip_vcs1_from_any_dual_codec_container(&hybrid_mp3).unwrap();
    assert_eq!(stripped_mp3, orig_mp3);

    // 2. RIFF WAV bit-exact strip
    let pcm16: Vec<i16> = (0..256).map(|k| ((k * 97) % 12000 - 6000) as i16).collect();
    let orig_wav = build_minimal_riff_wav_16bit(&pcm16, 48_000, 2);
    let hybrid_wav = embed_vcs1_in_riff_or_promote_bw64(&orig_wav, &pocket).unwrap();
    assert_eq!(
        probe_any_dual_codec_container(&hybrid_wav).unwrap(),
        (DualCodecContainerKind::RiffWav, pocket.clone())
    );
    let stripped_wav = strip_vcs1_from_any_dual_codec_container(&hybrid_wav).unwrap();
    assert_eq!(stripped_wav, orig_wav);

    // 3. FLAC PADDING zero-shift in-place reuse + strip
    let mut padded_flac = build_minimal_flac_header(48_000, 2, 1_024);
    padded_flac[4] &= 0x7F; // clear is_last on STREAMINFO
    let pad_len = 256_usize;
    padded_flac.push(0x80 | 1); // last metadata block = PADDING (type 1)
    padded_flac.push(0);
    padded_flac.push(((pad_len >> 8) & 0xFF) as u8);
    padded_flac.push((pad_len & 0xFF) as u8);
    padded_flac.extend_from_slice(&vec![0_u8; pad_len]);
    let frame0_off_before = padded_flac.len();
    padded_flac.extend_from_slice(&[0xFF, 0xF8, 0x69, 0x18, 0x00, 0xAA, 0x55]); // mock FLAC frame 0

    let (hybrid_flac, reused_pad) =
        embed_vcs1_in_flac_reusing_padding(&padded_flac, &pocket).unwrap();
    assert!(reused_pad, "Expected zero-shift FLAC PADDING reuse!");
    assert_eq!(
        hybrid_flac.len(),
        padded_flac.len(),
        "Zero-shift FLAC PADDING reuse must preserve exact file length and Frame-0 offset!"
    );
    assert_eq!(
        &hybrid_flac[frame0_off_before..],
        &padded_flac[frame0_off_before..]
    );
    assert_eq!(
        probe_any_dual_codec_container(&hybrid_flac).unwrap(),
        (DualCodecContainerKind::Rfc9639Flac, pocket.clone())
    );
    let stripped_flac = strip_vcs1_from_any_dual_codec_container(&hybrid_flac).unwrap();
    assert!(probe_any_dual_codec_container(&stripped_flac).is_none());
    assert_eq!(
        &stripped_flac[stripped_flac.len() - 7..],
        &[0xFF, 0xF8, 0x69, 0x18, 0x00, 0xAA, 0x55]
    );

    // 4. M4A trailing uuid post-mdat strip
    let orig_m4a = build_minimal_m4a_header();
    let hybrid_m4a = inject_m4a_uuid_vcs1_pocket(&orig_m4a, &pocket);
    assert_eq!(
        probe_any_dual_codec_container(&hybrid_m4a).unwrap(),
        (DualCodecContainerKind::IsoBmffM4a, pocket.clone())
    );
    let stripped_m4a = strip_vcs1_from_any_dual_codec_container(&hybrid_m4a).unwrap();
    assert_eq!(stripped_m4a, orig_m4a);

    // 5. BW64 & AIFF strip
    let hybrid_bw64 = write_dual_codec_bw64(&pcm16, 48_000, 2, &pocket);
    let stripped_bw64 = strip_vcs1_from_any_dual_codec_container(&hybrid_bw64).unwrap();
    assert!(probe_any_dual_codec_container(&stripped_bw64).is_none());

    let hybrid_aiff = write_dual_codec_aiff(&pcm16, 48_000, &pocket);
    let stripped_aiff = strip_vcs1_from_any_dual_codec_container(&hybrid_aiff).unwrap();
    assert!(probe_any_dual_codec_container(&stripped_aiff).is_none());
}

#[test]
fn bw64_strip_preserves_ds64_sentinel_audio_data_chunk() {
    let pcm16: Vec<i16> = (0..256).map(|i| ((i * 257) % 16_000) as i16).collect();
    let pocket = b"VCS1_BW64_ADVERSARIAL_PAYLOAD_CHECK_0123456789".to_vec();
    let hybrid_bw64 = write_dual_codec_bw64(&pcm16, 48_000, 2, &pocket);
    let stripped = strip_vcs1_from_any_dual_codec_container(&hybrid_bw64).unwrap();
    assert!(probe_any_dual_codec_container(&stripped).is_none());
    let expected_pcm_bytes: Vec<u8> = pcm16.iter().flat_map(|s| s.to_le_bytes()).collect();
    assert!(
        stripped.windows(4).any(|w| w == b"data"),
        "BW64 strip must preserve the ds64-sized data chunk header"
    );
    assert!(
        stripped
            .windows(expected_pcm_bytes.len())
            .any(|w| w == expected_pcm_bytes.as_slice()),
        "BW64 strip must preserve 100% of PCM audio payload bytes intact"
    );
}

#[test]
fn flac_strip_and_padding_reuse_remove_vcrc_blocks() {
    let mut flac = Vec::new();
    flac.extend_from_slice(b"fLaC");
    flac.push(0x00); // STREAMINFO (not last)
    flac.extend_from_slice(&[0x00, 0x00, 34]);
    flac.extend_from_slice(&[0_u8; 34]);
    // Orphan 8-byte APPLICATION("vcrc") block with mismatched CRC-32
    let stale_vcrc_body = *b"vcrc\xDE\xAD\xBE\xEF";
    flac.push(0x02); // APPLICATION (not last)
    flac.push(0x00);
    flac.push(0x00);
    flac.push(stale_vcrc_body.len() as u8);
    flac.extend_from_slice(&stale_vcrc_body);
    // Trailing PADDING block (last)
    let pad_len = 256_usize;
    flac.push(0x81);
    flac.push(((pad_len >> 16) & 0xFF) as u8);
    flac.push(((pad_len >> 8) & 0xFF) as u8);
    flac.push((pad_len & 0xFF) as u8);
    flac.extend_from_slice(&vec![0_u8; pad_len]);
    let audio_tail = [0xFF, 0xF8, 0x69, 0x18, 0xDE, 0xAD, 0xBE, 0xEF];
    flac.extend_from_slice(&audio_tail);

    let stripped = strip_vcs1_from_any_dual_codec_container(&flac).unwrap();
    assert!(
        !stripped.windows(4).any(|w| w == b"vcrc"),
        "FLAC strip must remove orphan vcrc APPLICATION blocks"
    );
    assert_eq!(&stripped[stripped.len() - audio_tail.len()..], &audio_tail);

    let pocket = b"VCS1_FLAC_VCRC_REUSE_PAYLOAD_0123456789".to_vec();
    let (re_embedded, reused) = embed_vcs1_in_flac_reusing_padding(&flac, &pocket).unwrap();
    assert!(
        !reused,
        "Prior vcrc block must trigger full sharded rebuild rather than leaving stale vcrc"
    );
    assert!(
        !re_embedded
            .windows(stale_vcrc_body.len())
            .any(|w| w == stale_vcrc_body.as_slice()),
        "Re-embedded FLAC must not retain stale vcrc APPLICATION block"
    );
    assert_eq!(
        probe_any_dual_codec_container(&re_embedded),
        Some((DualCodecContainerKind::Rfc9639Flac, pocket))
    );
}

#[test]
fn flac_padding_reuse_emits_vcrc_and_rejects_corrupted_vcs1_payload() {
    let mut padded_flac = build_minimal_flac_header(48_000, 2, 512);
    padded_flac[4] &= 0x7F;
    let pad_len = 256_usize;
    padded_flac.push(0x81);
    padded_flac.push(0x00);
    padded_flac.push(((pad_len >> 8) & 0xFF) as u8);
    padded_flac.push((pad_len & 0xFF) as u8);
    padded_flac.extend_from_slice(&vec![0_u8; pad_len]);
    padded_flac.extend_from_slice(&[0xFF, 0xF8, 0x69, 0x18]);

    let (mut flac, reused) =
        embed_vcs1_in_flac_reusing_padding(&padded_flac, b"VCS1_TEST").expect("padding reuse");
    assert!(reused, "expected zero-shift FLAC PADDING partition");
    assert_eq!(
        decode_flac_chained_vcs1_blocks(&flac).expect("clean payload"),
        b"VCS1_TEST"
    );

    // Corrupt one byte inside the embedded VCS1 payload (offset 4 + 38 + 4 + 8 = 54 -> byte 54)
    flac[54] ^= 0xFF;
    assert!(
        decode_flac_chained_vcs1_blocks(&flac).is_err(),
        "corrupted VCS1 payload in PADDING-reused FLAC must fail CRC-32 verification"
    );
    assert!(
        probe_any_dual_codec_container(&flac).is_none(),
        "dual-codec probe must reject CRC-corrupted FLAC pocket"
    );
}

#[test]
fn mp3_strip_handles_tag_level_unsync_and_dli_without_corrupting_kept_frames() {
    let orig_mp3 = build_minimal_mp3_with_xing_vbr_frame0(2);
    let pocket = vec![0x56, 0x43, 0x53, 0x31, 0xFF, 0xFB, 0x90, 0x00, 0x42];

    // Build an ID3v2.4 tag with header flags = 0x80 (tag-level unsync):
    // 1) Kept TXXX frame whose payload uses tag-level unsynchronisation (f_format = 0x00)
    let kept_raw = b"\x03kept\x00\xFF\xE0value";
    let kept_unsync = unsynchronise_id3v24_payload(kept_raw);
    let mut tag_frames = Vec::new();
    tag_frames.extend_from_slice(b"TXXX");
    tag_frames.extend_from_slice(
        &encode_id3v24_synchsafe_u28(kept_unsync.len() as u32).expect("synchsafe kept len"),
    );
    tag_frames.extend_from_slice(&[0x00, 0x00]);
    tag_frames.extend_from_slice(&kept_unsync);

    // 2) VCS1 PRIV frame with f_format = 0x01 (DLI only, relying on tag-level 0x80 unsync)
    let mut vcs1_raw = VCS1_MP3_PRIV_OWNER.to_vec();
    vcs1_raw.extend_from_slice(&pocket);
    let vcs1_dli = encode_id3v24_synchsafe_u28(vcs1_raw.len() as u32).expect("synchsafe dli");
    let vcs1_unsync = unsynchronise_id3v24_payload(&vcs1_raw);
    tag_frames.extend_from_slice(b"PRIV");
    tag_frames.extend_from_slice(
        &encode_id3v24_synchsafe_u28((4 + vcs1_unsync.len()) as u32).expect("synchsafe priv"),
    );
    tag_frames.extend_from_slice(&[0x00, 0x01]);
    tag_frames.extend_from_slice(&vcs1_dli);
    tag_frames.extend_from_slice(&vcs1_unsync);

    let mut tagged_mp3 = Vec::new();
    tagged_mp3.extend_from_slice(b"ID3\x04\x00\x80");
    tagged_mp3.extend_from_slice(
        &encode_id3v24_synchsafe_u28(tag_frames.len() as u32).expect("synchsafe tag"),
    );
    tagged_mp3.extend_from_slice(&tag_frames);
    tagged_mp3.extend_from_slice(&orig_mp3);

    assert_eq!(fast_probe_mp3_vcs1_pocket(&tagged_mp3), Some(pocket));
    let stripped = strip_vcs1_from_mp3(&tagged_mp3).expect("strip tag-unsynced mp3");
    assert!(
        fast_probe_mp3_vcs1_pocket(&stripped).is_none(),
        "strip_vcs1_from_mp3 must remove tag-unsynchronised DLI VCS1 PRIV frames"
    );
    // Kept TXXX frame must now carry per-frame unsync flag 0x02 since tag header flag 0x80 was cleared
    assert_eq!(&stripped[10..14], b"TXXX");
    assert_eq!(stripped[19] & 0x02, 0x02);
}

#[test]
fn bw64_reembed_preserves_pcm_length_without_swallowing_trailing_chunks() {
    let orig_pcm = vec![0_i16; 128];
    let first_bw64 = write_dual_codec_bw64(&orig_pcm, 48_000, 1, b"OLD_VCS1_POCKET");
    let reembedded =
        embed_vcs1_in_riff_or_promote_bw64(&first_bw64, b"NEW_VCS1_POCKET").expect("re-embed bw64");
    assert_eq!(&reembedded[0..4], b"BW64");
    assert_eq!(
        fast_probe_bw64_or_riff_vcs1_pocket(&reembedded),
        Some(&b"NEW_VCS1_POCKET"[..])
    );
    // Verify ds64 dataSize stays exactly 256 bytes (128 i16 samples * 2 bytes)
    let mut pos = 12_usize;
    let mut data_size64 = 0_u64;
    while pos + 8 <= reembedded.len() {
        let cid = &reembedded[pos..pos + 4];
        let csz = u32::from_le_bytes([
            reembedded[pos + 4],
            reembedded[pos + 5],
            reembedded[pos + 6],
            reembedded[pos + 7],
        ]) as usize;
        if cid == b"ds64" && csz >= 28 && pos + 24 <= reembedded.len() {
            data_size64 = u64::from_le_bytes([
                reembedded[pos + 16],
                reembedded[pos + 17],
                reembedded[pos + 18],
                reembedded[pos + 19],
                reembedded[pos + 20],
                reembedded[pos + 21],
                reembedded[pos + 22],
                reembedded[pos + 23],
            ]);
            break;
        }
        pos = pos + 8 + csz + (csz & 1);
    }
    assert_eq!(data_size64, (orig_pcm.len() * 2) as u64);
}
