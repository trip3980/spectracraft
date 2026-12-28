// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

//! `vx_stage_player` — Zero-Dependency, `#![forbid(unsafe_code)]` Rust Engine for
//! **VectraCraft VX Player** (Clean-Room Classic Media Player Ergonomics + Multi-Format
//! `WAV` / `MP3` / `FLAC` / `OGG` / `AIFF` / `BWF` / `.vxs` Audio Export & Import + Frame-Agnostic
//! `705.6 MHz` Sync + Mirrored `VectraCraft VX Studio` `VCSAL-1.0` Legal / Help / About Dialogs).
//!
//! Modular 8-spoke crate requiring ZERO external crates (`std` only):
//! - **`lib` & `vxs_engine`**: Hostile-input-safe `.vxs` (`\x89VXS\x00\x01\x00\x00`) two-tile
//!   (`< 4 MB` RAM) streaming reader, 19-mode physical resonator with slow-motion energy
//!   compensation, dedicated `.1` sub-bass resonator, `70 Hz` 4th-order Linkwitz-Riley (`LR4`)
//!   crossover with `+10.00 dB` `SMPTE RP 200` coherent bass folding for `12.0` auditoriums,
//!   instant 16-language audio track selection, and standard-library `AES67` (`RFC 3550` `L24`
//!   24-bit RTP) UDP network output.
//! - **`sync_and_ltc`**: Complete Frame-Rate-Agnostic Sync & `SMPTE ST 12-1 / PAL / ST 12-3`
//!   Bi-Phase Manchester LTC Codec (`705,600,000 Hz` `u64` Flicks dividing all 21 cinema, PAL,
//!   NTSC, HFR, `120 Hz`, and `240 Hz` TV rates with zero remainder, HDMI 2.1 `QMS-VRR` + eARC
//!   lip-sync negotiation, VFR `PTS` table follower, and zero-warble projector-chase PLL).
//! - **`emblem_and_theme`, `menus_and_modals`, & `native_ui`**: Compile-time embedded `192 x 192`
//!   transparent `VECTRA [VX] CRAFT` open-halo waveform emblem (RLE + pure-Rust RFC 2083 RGBA PNG
//!   encoder) + 1-to-1 Native Rust Solid Cluster (`0x453630`) & Light Drab (`0x9B7E4B`)
//!   Cross-Platform UI Engine following classic 6-menu VLC player organization (`Media`,
//!   `Playback`, `Audio`, `Tools`, `View`, `Help`), clean idle emblem welcome stage, docked
//!   Playlist (`Ctrl+L`), 5-band Equalizer (`Ctrl+E`), Seek & Transport Bar, Status Bar, and
//!   dedicated Help, Studio Integration, Media/Codec Info, Legal (`VCSAL-1.0` & Clickwrap EULA),
//!   and About dialogs.
//! - **`turnkey_and_bwf`**: Desktop Standalone Player Bundle Exporter
//!   (`Phase1DesktopDirectFromApp` active now for Linux, macOS, and Windows;
//!   `Phase2MobileAppStoresDeferred` pre-wired for iPadOS, iOS, and Android) + Commercial Cinema
//!   `24-bit / 48 kHz` EBU Broadcast WAV / `RF64` Exporter.
//! - **`multiformat_io`**: Multi-Format Audio Import & Convert/Export Engine (`WAV`, `MP3`,
//!   `FLAC`, `OGG`, `AIFF`, `Broadcast WAV / RF64`, and `.vxs`) — pure safe Rust spec-compliant
//!   encoders for `24-bit WAV`, `ISO/IEC 11172-3 MPEG-1 Layer III (.mp3, 320 kbps stereo)`,
//!   `RFC 9639 FLAC (.flac)`, `RFC 3533 / RFC 9639 Ogg Audio (.ogg)`, and `24-bit AIFF (.aiff)`,
//!   plus `.wav` / Smart-WAV `VXD1` / `.vxs` importer and `.m3u8` playlist writer.

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::convert::TryFrom;
use std::fmt;
use std::io::{Read, Seek, SeekFrom};

pub mod emblem_and_theme;
pub mod menus_and_modals;
pub mod multiformat_io;
pub mod native_ui;
pub mod realtime_declip;
pub mod sync_and_ltc;
pub mod turnkey_and_bwf;
pub mod vxs_engine;

pub use emblem_and_theme::*;
pub use menus_and_modals::*;
pub use multiformat_io::*;
pub use native_ui::*;
pub use realtime_declip::*;
pub use sync_and_ltc::*;
pub use turnkey_and_bwf::*;
pub use vxs_engine::*;

/// Master rational clock (`705,600,000` ticks/sec — divides all cinema, PAL, NTSC, HFR,
/// 120Hz/240Hz TV refresh rates, and 8kHz..192kHz audio sample rates with zero remainder).
pub const FLICKS_PER_SECOND: u64 = 705_600_000;

/// Default 10-second `.vxs` chapter tile span (`7,056,000,000` flicks).
pub const DEFAULT_TILE_SPAN_FLICKS: u64 = 10 * FLICKS_PER_SECOND;

/// `.vxs` (`VX-Stage` v1) 8-byte binary magic signature.
pub const VXS_MAGIC: [u8; 8] = *b"\x89VXS\x00\x01\x00\x00";

/// Hostile-input safety caps (prevents allocation bombs on untrusted or damaged files).
pub const MAX_LANGUAGES: usize = 64;
pub const MAX_TILES: usize = 65_536; // Up to ~182 hours at 10s/tile
pub const MAX_TILE_BYTES: usize = 2 * 1024 * 1024; // 2 MiB max single 10s compressed tile
pub const MAX_EVENTS_PER_TILE: usize = 16_384;
pub const MAX_ACTIVE_VOICES: usize = 32;

// ============================================================================
// SECTION 1: Typed Errors & Safe Hostile-Input ByteSource / ByteCursor
// ============================================================================

#[derive(Debug)]
pub enum PlayerError {
    Io(std::io::Error),
    BadMagic,
    TruncatedInput,
    LimitExceeded(&'static str),
    InvalidSampleRate(u32),
    InvalidLanguageIndex(usize),
    InvalidTileOrder,
    RtpPayloadTooSmall,
    InvalidEmblemAsset,
}

impl fmt::Display for PlayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {}", e),
            Self::BadMagic => write!(f, "invalid VX-Stage (.vxs) magic header"),
            Self::TruncatedInput => write!(f, "unexpected end of VX-Stage stream"),
            Self::LimitExceeded(what) => {
                write!(f, "hostile-input safety limit exceeded: {}", what)
            }
            Self::InvalidSampleRate(sr) => write!(f, "unsupported audio sample rate: {} Hz", sr),
            Self::InvalidLanguageIndex(idx) => {
                write!(f, "language track index {} out of range", idx)
            }
            Self::InvalidTileOrder => {
                write!(f, "tile index timestamps must advance monotonically")
            }
            Self::RtpPayloadTooSmall => {
                write!(f, "AES67 RTP packet buffer too small for frame block")
            }
            Self::InvalidEmblemAsset => {
                write!(
                    f,
                    "embedded VectraCraft VX emblem asset failed integrity check"
                )
            }
        }
    }
}

impl std::error::Error for PlayerError {}

impl From<std::io::Error> for PlayerError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Random-access byte reader matching `craft-media::ByteSource` so multi-hour theatrical
/// `.vxs` files stream 10-second tiles on demand without loading the full movie into RAM.
pub trait ByteSource {
    fn len(&self) -> Result<u64, PlayerError>;
    fn is_empty(&self) -> Result<bool, PlayerError> {
        Ok(self.len()? == 0)
    }
    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError>;
}

impl ByteSource for [u8] {
    fn len(&self) -> Result<u64, PlayerError> {
        Ok(<[u8]>::len(self) as u64)
    }

    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError> {
        let start = usize::try_from(offset).map_err(|_| PlayerError::TruncatedInput)?;
        let end = start
            .checked_add(dst.len())
            .ok_or(PlayerError::TruncatedInput)?;
        let slice = self.get(start..end).ok_or(PlayerError::TruncatedInput)?;
        dst.copy_from_slice(slice);
        Ok(())
    }
}

impl ByteSource for Vec<u8> {
    fn len(&self) -> Result<u64, PlayerError> {
        Ok(Vec::len(self) as u64)
    }

    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError> {
        self.as_slice().read_at(offset, dst)
    }
}

impl ByteSource for std::sync::Mutex<std::fs::File> {
    fn len(&self) -> Result<u64, PlayerError> {
        let guard = self.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard.metadata()?.len())
    }

    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError> {
        let mut guard = self.lock().unwrap_or_else(|e| e.into_inner());
        guard.seek(SeekFrom::Start(offset))?;
        guard.read_exact(dst).map_err(|e| {
            if e.kind() == std::io::ErrorKind::UnexpectedEof {
                PlayerError::TruncatedInput
            } else {
                PlayerError::Io(e)
            }
        })
    }
}

/// Bounds-checked little-endian slice cursor with zero panics.
pub(crate) struct ByteCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteCursor<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], PlayerError> {
        let end = self.pos.checked_add(n).ok_or(PlayerError::TruncatedInput)?;
        let out = self
            .data
            .get(self.pos..end)
            .ok_or(PlayerError::TruncatedInput)?;
        self.pos = end;
        Ok(out)
    }

    pub(crate) fn read_u8(&mut self) -> Result<u8, PlayerError> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn read_u16(&mut self) -> Result<u16, PlayerError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub(crate) fn read_u32(&mut self) -> Result<u32, PlayerError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn read_u64(&mut self) -> Result<u64, PlayerError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub(crate) fn read_f32(&mut self) -> Result<f32, PlayerError> {
        let bits = self.read_u32()?;
        let val = f32::from_bits(bits);
        Ok(if val.is_finite() { val } else { 0.0 })
    }
}
