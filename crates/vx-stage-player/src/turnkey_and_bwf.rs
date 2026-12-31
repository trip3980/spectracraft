// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use std::fs;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};

use crate::{
    ByteSource, FLICKS_PER_SECOND, PLAYER_APP_NAME, PlayerError, SpeakerLayout, VxStagePlayer,
    header_emblem_png_bytes,
};

// ============================================================================
// SECTION 9: In-App Desktop Standalone Player Downloader (`Phase 1` Active Now),
//            Pre-Wired `Phase 2` iOS / iPadOS / Android Store Targets, & Day-1
//            Theatrical `24-Bit / 48 kHz` BWF / `RF64` DCP Stem Exporter
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistributionRolloutPhase {
    Phase1DesktopDirectFromApp,
    Phase2MobileAppStoresDeferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    MacOs,
    Windows,
    Linux,
    IpadOs,
    Ios,
    Android,
}

impl TargetPlatform {
    pub const ALL: [Self; 6] = [
        Self::MacOs,
        Self::Windows,
        Self::Linux,
        Self::IpadOs,
        Self::Ios,
        Self::Android,
    ];

    pub const fn rollout_phase(self) -> DistributionRolloutPhase {
        match self {
            Self::MacOs | Self::Windows | Self::Linux => {
                DistributionRolloutPhase::Phase1DesktopDirectFromApp
            }
            Self::IpadOs | Self::Ios | Self::Android => {
                DistributionRolloutPhase::Phase2MobileAppStoresDeferred
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopPlayerDownloadReceipt {
    pub platform: TargetPlatform,
    pub rollout_phase: DistributionRolloutPhase,
    pub bundle_root_dir: PathBuf,
    pub icon_png_path: PathBuf,
    pub os_association_manifest_path: PathBuf,
    pub tauri_config_path: PathBuf,
    pub binary_copied: bool,
}

pub fn generate_tauri_v2_turnkey_config_json(version: &str) -> String {
    let clean_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    let ver = if clean_ver.is_empty() {
        "0.8.0"
    } else {
        clean_ver.as_str()
    };

    r#"{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "__APP_NAME__",
  "version": "__VER__",
  "identifier": "com.vectracraft.vx.player",
  "app": {
    "windows": [
      {
        "title": "__APP_NAME__",
        "width": 980,
        "height": 620,
        "minWidth": 360,
        "minHeight": 480,
        "resizable": true,
        "transparent": false
      }
    ]
  },
  "bundle": {
    "active": true,
    "targets": ["dmg", "app", "msi", "nsis", "deb", "appimage"],
    "icon": [
      "icons/vectracraft-vx-192x192.png",
      "icons/vectracraft-vx.icns",
      "icons/vectracraft-vx.ico"
    ],
    "fileAssociations": [
      {
        "ext": ["vxs", "wav", "mp3", "flac", "ogg", "aiff"],
        "name": "VectraCraft VX Audio & Spatial Stream",
        "description": "VectraCraft VX Player Supported Audio Formats",
        "mimeType": "audio/vnd.vectracraft.vx-stage",
        "rank": "Owner",
        "role": "Viewer"
      }
    ]
  }
}"#
    .replace("__APP_NAME__", PLAYER_APP_NAME)
    .replace("__VER__", ver)
}

pub fn generate_apple_uti_plist_fragment() -> &'static str {
    r#"<key>LSSupportsOpeningDocumentsInPlace</key>
<true/>
<key>UISupportsDocumentBrowser</key>
<true/>
<key>UTExportedTypeDeclarations</key>
<array>
  <dict>
    <key>UTTypeIdentifier</key>
    <string>com.vectracraft.vx.stage</string>
    <key>UTTypeDescription</key>
    <string>VectraCraft VX-Stage Audio Master</string>
    <key>UTTypeConformsTo</key>
    <array>
      <string>public.audio</string>
    </array>
    <key>UTTypeTagSpecification</key>
    <dict>
      <key>public.filename-extension</key>
      <array>
        <string>vxs</string>
      </array>
      <key>public.mime-type</key>
      <array>
        <string>audio/vnd.vectracraft.vx-stage</string>
      </array>
    </dict>
  </dict>
</array>"#
}

pub fn generate_windows_hkcu_vxs_reg_manifest(exe_path_escaped: &str) -> String {
    format!(
        "Windows Registry Editor Version 5.00\r\n\r\n\
[HKEY_CURRENT_USER\\Software\\Classes\\.vxs]\r\n\
@=\"VectraCraft.VXStage.1\"\r\n\
\"Content Type\"=\"audio/vnd.vectracraft.vx-stage\"\r\n\r\n\
[HKEY_CURRENT_USER\\Software\\Classes\\VectraCraft.VXStage.1\\shell\\open\\command]\r\n\
@=\"\\\"{}\\\" \\\"%1\\\"\"\r\n",
        exe_path_escaped
    )
}

pub fn generate_linux_xdg_mime_xml() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="audio/vnd.vectracraft.vx-stage">
    <comment>VectraCraft VX-Stage Spatial Vector Audio</comment>
    <magic priority="80">
      <match type="string" offset="0" value="\x89VXS\x00\x01\x00\x00" />
    </magic>
    <glob pattern="*.vxs" />
  </mime-type>
</mime-info>"#
}

pub fn generate_android_phase2_intent_filter_xml() -> &'static str {
    r#"<intent-filter>
  <action android:name="android.intent.action.VIEW" />
  <category android:name="android.intent.category.DEFAULT" />
  <category android:name="android.intent.category.BROWSABLE" />
  <data android:scheme="content" />
  <data android:scheme="file" />
  <data android:host="*" />
  <data android:mimeType="audio/*" />
</intent-filter>"#
}

pub fn export_standalone_player_from_desktop_app(
    destination_dir: &Path,
    target_os: TargetPlatform,
    host_player_binary: Option<&Path>,
) -> Result<DesktopPlayerDownloadReceipt, PlayerError> {
    let bundle_root = destination_dir.join("VectraCraft_VX_Player_Standalone");
    let icons_dir = bundle_root.join("icons");
    let phase2_dir = bundle_root.join("mobile_store_phase2");
    fs::create_dir_all(&icons_dir)?;
    fs::create_dir_all(&phase2_dir)?;

    let png_bytes = header_emblem_png_bytes()?;
    let icon_png_path = icons_dir.join("vectracraft-vx-192x192.png");
    fs::write(&icon_png_path, &png_bytes)?;

    let tauri_config_path = bundle_root.join("tauri.conf.json");
    fs::write(
        &tauri_config_path,
        generate_tauri_v2_turnkey_config_json("0.8.0"),
    )?;
    fs::write(
        phase2_dir.join("ios_ipados_uti.plist"),
        generate_apple_uti_plist_fragment(),
    )?;
    fs::write(
        phase2_dir.join("android_phase2_intent.xml"),
        generate_android_phase2_intent_filter_xml(),
    )?;

    let os_association_manifest_path = match target_os {
        TargetPlatform::MacOs | TargetPlatform::IpadOs | TargetPlatform::Ios => {
            let mac_contents = bundle_root
                .join("VectraCraft VX Player.app")
                .join("Contents");
            fs::create_dir_all(mac_contents.join("MacOS"))?;
            fs::create_dir_all(mac_contents.join("Resources"))?;
            fs::write(
                mac_contents.join("Resources").join("vectracraft-vx.png"),
                &png_bytes,
            )?;
            let plist_path = mac_contents.join("Info.plist");
            let full_plist = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>CFBundleDisplayName</key><string>{}</string>\n\
  <key>CFBundleIdentifier</key><string>com.vectracraft.vx.player</string>\n\
{}\n</dict>\n</plist>\n",
                PLAYER_APP_NAME,
                generate_apple_uti_plist_fragment()
            );
            fs::write(&plist_path, full_plist)?;
            plist_path
        }
        TargetPlatform::Windows => {
            let reg_path = bundle_root.join("register_vxs_hkcu.reg");
            fs::write(
                &reg_path,
                generate_windows_hkcu_vxs_reg_manifest(
                    "C:\\\\Program Files\\\\VectraCraft VX Player\\\\vectracraft-vx-player.exe",
                ),
            )?;
            reg_path
        }
        TargetPlatform::Linux | TargetPlatform::Android => {
            let mime_path = bundle_root.join("vectracraft-vx-mime.xml");
            fs::write(&mime_path, generate_linux_xdg_mime_xml())?;
            let desktop_entry = format!(
                "[Desktop Entry]\nType=Application\nName={}\nExec=vectracraft-vx-player %f\nIcon=vectracraft-vx-192x192\nMimeType=audio/vnd.vectracraft.vx-stage;audio/wav;audio/mpeg;audio/flac;audio/ogg;\nCategories=AudioVideo;Audio;Player;\n",
                PLAYER_APP_NAME
            );
            fs::write(
                bundle_root.join("vectracraft-vx-player.desktop"),
                desktop_entry,
            )?;
            mime_path
        }
    };

    let mut binary_copied = false;
    if let Some(src_bin) = host_player_binary
        && src_bin.is_file()
    {
        let bin_name = if target_os == TargetPlatform::Windows {
            "vectracraft-vx-player.exe"
        } else {
            "vectracraft-vx-player"
        };
        let dst_bin = bundle_root.join(bin_name);
        fs::copy(src_bin, dst_bin)?;
        binary_copied = true;
    }

    Ok(DesktopPlayerDownloadReceipt {
        platform: target_os,
        rollout_phase: target_os.rollout_phase(),
        bundle_root_dir: bundle_root,
        icon_png_path,
        os_association_manifest_path,
        tauri_config_path,
        binary_copied,
    })
}

pub const fn speaker_layout_channel_mask(layout: SpeakerLayout) -> u32 {
    match layout {
        SpeakerLayout::Stereo2_0 => 0x0000_0003,
        SpeakerLayout::Vx2_1 => 0x0000_000B,
        SpeakerLayout::Vx5_1 => 0x0000_060F,
        SpeakerLayout::Vx7_1_4 => 0x0002_D63F,
        SpeakerLayout::Vx12_0LargeFormat => 0x0000_0000,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TheatricalWavExportReceipt {
    pub promoted_to_rf64: bool,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub channel_mask: u32,
    pub total_frames_written: u64,
    pub pcm_data_bytes: u64,
    pub total_file_bytes: u64,
    pub time_reference_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedTheatricalWavHeader {
    pub is_rf64: bool,
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub bits_per_sample: u16,
    pub channel_mask: u32,
    pub time_reference_samples: u64,
    pub umid_present: bool,
    pub pcm_data_bytes: u64,
    pub data_payload_offset: u64,
}

pub const KSDATAFORMAT_SUBTYPE_PCM_GUID: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

pub fn export_theatrical_bwf_rf64_wav<S, W>(
    player: &mut VxStagePlayer<S>,
    writer: &mut W,
    frames_to_export: u64,
    umid_64: &[u8; 64],
    force_rf64: bool,
) -> Result<TheatricalWavExportReceipt, PlayerError>
where
    S: ByteSource,
    W: std::io::Write + std::io::Seek,
{
    let layout = player.speaker_layout();
    let channels_usize = layout.channel_count();
    let channels = channels_usize as u16;
    let sr = player.sample_rate_hz;
    let block_align = channels * 3;
    let byte_rate = sr.saturating_mul(block_align as u32);
    let channel_mask = speaker_layout_channel_mask(layout);

    let start_flicks = player.playhead_flicks();
    let flicks_per_sample = (FLICKS_PER_SECOND / (sr as u64)).max(1);
    let time_reference_samples = start_flicks / flicks_per_sample;

    writer.seek(SeekFrom::Start(0))?;
    writer.write_all(b"RIFF")?;
    writer.write_all(&0u32.to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"JUNK")?;
    writer.write_all(&28u32.to_le_bytes())?;
    writer.write_all(&[0u8; 28])?;

    let mut bext = [0u8; 602];
    let desc = b"VectraCraft VX-Stage 24-Bit Theatrical Master";
    bext[0..desc.len()].copy_from_slice(desc);
    let orig = b"VectraCraft VX Player";
    bext[256..256 + orig.len()].copy_from_slice(orig);
    let orig_ref = b"VXS-THEATRICAL-BWF-RF64";
    bext[288..288 + orig_ref.len()].copy_from_slice(orig_ref);
    bext[320..330].copy_from_slice(b"2026-12-28");
    bext[330..338].copy_from_slice(b"00:05:00");
    bext[338..346].copy_from_slice(&time_reference_samples.to_le_bytes());
    bext[346..348].copy_from_slice(&1u16.to_le_bytes());
    bext[348..412].copy_from_slice(umid_64);
    writer.write_all(b"bext")?;
    writer.write_all(&(bext.len() as u32).to_le_bytes())?;
    writer.write_all(&bext)?;

    let mut fmt_chunk = [0u8; 40];
    fmt_chunk[0..2].copy_from_slice(&0xFFFEu16.to_le_bytes());
    fmt_chunk[2..4].copy_from_slice(&channels.to_le_bytes());
    fmt_chunk[4..8].copy_from_slice(&sr.to_le_bytes());
    fmt_chunk[8..12].copy_from_slice(&byte_rate.to_le_bytes());
    fmt_chunk[12..14].copy_from_slice(&block_align.to_le_bytes());
    fmt_chunk[14..16].copy_from_slice(&24u16.to_le_bytes());
    fmt_chunk[16..18].copy_from_slice(&22u16.to_le_bytes());
    fmt_chunk[18..20].copy_from_slice(&24u16.to_le_bytes());
    fmt_chunk[20..24].copy_from_slice(&channel_mask.to_le_bytes());
    fmt_chunk[24..40].copy_from_slice(&KSDATAFORMAT_SUBTYPE_PCM_GUID);
    writer.write_all(b"fmt ")?;
    writer.write_all(&(fmt_chunk.len() as u32).to_le_bytes())?;
    writer.write_all(&fmt_chunk)?;

    let data_chunk_header_pos = writer.stream_position()?;
    writer.write_all(b"data")?;
    writer.write_all(&0u32.to_le_bytes())?;

    const CHUNK_FRAMES: usize = 512;
    let mut float_buf = vec![0.0f32; CHUNK_FRAMES * channels_usize];
    let mut pcm24_buf = vec![0u8; CHUNK_FRAMES * channels_usize * 3];
    let mut remaining = frames_to_export;

    while remaining > 0 {
        let step_frames = (remaining.min(CHUNK_FRAMES as u64)) as usize;
        let sample_count = step_frames * channels_usize;
        player.render_interleaved_block(&mut float_buf[..sample_count])?;

        let mut out_idx = 0usize;
        for &s in &float_buf[..sample_count] {
            let clean = if !s.is_finite() || f64::from(s).abs() < 1.0e-15 {
                0.0
            } else {
                s.clamp(-1.0, 1.0)
            };
            let q = (clean * 8_388_607.0).round() as i32;
            let le = q.to_le_bytes();
            pcm24_buf[out_idx] = le[0];
            pcm24_buf[out_idx + 1] = le[1];
            pcm24_buf[out_idx + 2] = le[2];
            out_idx += 3;
        }
        writer.write_all(&pcm24_buf[..out_idx])?;
        remaining -= step_frames as u64;
    }

    let pcm_data_bytes = frames_to_export
        .saturating_mul(channels as u64)
        .saturating_mul(3);
    if !pcm_data_bytes.is_multiple_of(2) {
        writer.write_all(&[0u8])?;
    }

    let total_file_bytes = writer.stream_position()?;
    let riff_body_bytes = total_file_bytes.saturating_sub(8);
    let promote_rf64 =
        force_rf64 || riff_body_bytes >= 0xFFFF_FFF0 || pcm_data_bytes >= 0xFFFF_FFF0;

    if promote_rf64 {
        writer.seek(SeekFrom::Start(0))?;
        writer.write_all(b"RF64")?;
        writer.write_all(&0xFFFF_FFFFu32.to_le_bytes())?;
        writer.write_all(b"WAVE")?;
        writer.write_all(b"ds64")?;
        writer.write_all(&28u32.to_le_bytes())?;
        writer.write_all(&riff_body_bytes.to_le_bytes())?;
        writer.write_all(&pcm_data_bytes.to_le_bytes())?;
        writer.write_all(&frames_to_export.to_le_bytes())?;
        writer.write_all(&0u32.to_le_bytes())?;
        writer.seek(SeekFrom::Start(data_chunk_header_pos + 4))?;
        writer.write_all(&0xFFFF_FFFFu32.to_le_bytes())?;
    } else {
        writer.seek(SeekFrom::Start(4))?;
        writer.write_all(&(riff_body_bytes as u32).to_le_bytes())?;
        writer.seek(SeekFrom::Start(data_chunk_header_pos + 4))?;
        writer.write_all(&(pcm_data_bytes as u32).to_le_bytes())?;
    }

    writer.seek(SeekFrom::Start(total_file_bytes))?;
    writer.flush()?;

    Ok(TheatricalWavExportReceipt {
        promoted_to_rf64: promote_rf64,
        sample_rate_hz: sr,
        channels,
        bits_per_sample: 24,
        channel_mask,
        total_frames_written: frames_to_export,
        pcm_data_bytes,
        total_file_bytes,
        time_reference_samples,
    })
}

pub fn inspect_bwf_rf64_wav_header<S: ByteSource + ?Sized>(
    source: &S,
) -> Result<ParsedTheatricalWavHeader, PlayerError> {
    let total_len = source.len()?;
    if total_len < 44 {
        return Err(PlayerError::TruncatedInput);
    }
    let mut top12 = [0u8; 12];
    source.read_at(0, &mut top12)?;
    let is_rf64 = match (&top12[0..4], &top12[8..12]) {
        (b"RIFF", b"WAVE") => false,
        (b"RF64", b"WAVE") => true,
        _ => return Err(PlayerError::BadMagic),
    };

    let mut pos: u64 = 12;
    let mut ds64_data_size: Option<u64> = None;
    let mut format_tag: u16 = 0;
    let mut channels: u16 = 0;
    let mut sample_rate_hz: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut channel_mask: u32 = 0;
    let mut time_reference_samples: u64 = 0;
    let mut umid_present = false;

    while pos + 8 <= total_len {
        let mut chdr = [0u8; 8];
        source.read_at(pos, &mut chdr)?;
        let cid = [chdr[0], chdr[1], chdr[2], chdr[3]];
        let csize32 = u32::from_le_bytes([chdr[4], chdr[5], chdr[6], chdr[7]]) as u64;
        let payload_pos = pos + 8;

        match &cid {
            b"ds64" => {
                if csize32 < 28 || payload_pos + 28 > total_len {
                    return Err(PlayerError::TruncatedInput);
                }
                let mut ds = [0u8; 28];
                source.read_at(payload_pos, &mut ds)?;
                ds64_data_size = Some(u64::from_le_bytes([
                    ds[8], ds[9], ds[10], ds[11], ds[12], ds[13], ds[14], ds[15],
                ]));
            }
            b"bext" if csize32 >= 412 && payload_pos + 412 <= total_len => {
                let mut bbuf = [0u8; 412];
                source.read_at(payload_pos, &mut bbuf)?;
                time_reference_samples = u64::from_le_bytes([
                    bbuf[338], bbuf[339], bbuf[340], bbuf[341], bbuf[342], bbuf[343], bbuf[344],
                    bbuf[345],
                ]);
                umid_present = bbuf[348..412].iter().any(|&b| b != 0);
            }
            b"fmt " => {
                if csize32 < 16 || payload_pos + csize32 > total_len {
                    return Err(PlayerError::TruncatedInput);
                }
                let read_len = (csize32 as usize).min(40);
                let mut fbuf = [0u8; 40];
                source.read_at(payload_pos, &mut fbuf[..read_len])?;
                format_tag = u16::from_le_bytes([fbuf[0], fbuf[1]]);
                channels = u16::from_le_bytes([fbuf[2], fbuf[3]]);
                sample_rate_hz = u32::from_le_bytes([fbuf[4], fbuf[5], fbuf[6], fbuf[7]]);
                bits_per_sample = u16::from_le_bytes([fbuf[14], fbuf[15]]);
                if format_tag == 0xFFFE && read_len >= 24 {
                    channel_mask = u32::from_le_bytes([fbuf[20], fbuf[21], fbuf[22], fbuf[23]]);
                }
            }
            b"data" => {
                let pcm_bytes = if is_rf64 && csize32 == 0xFFFF_FFFF {
                    ds64_data_size.ok_or(PlayerError::TruncatedInput)?
                } else {
                    csize32
                };
                return Ok(ParsedTheatricalWavHeader {
                    is_rf64,
                    format_tag,
                    channels,
                    sample_rate_hz,
                    bits_per_sample,
                    channel_mask,
                    time_reference_samples,
                    umid_present,
                    pcm_data_bytes: pcm_bytes,
                    data_payload_offset: payload_pos,
                });
            }
            _ => {}
        }

        let padded = csize32 + (csize32 % 2);
        pos = payload_pos
            .checked_add(padded)
            .ok_or(PlayerError::TruncatedInput)?;
    }

    Err(PlayerError::TruncatedInput)
}
