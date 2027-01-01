// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! `VectraCraft` (Free Creator Edition) & `VectraCraft VX` (**Vector Exchange** Commercial SDK)
//! offline `polar.sh` license-key verifier, First-Launch Clickwrap EULA SHA-256 receipt gate,
//! and Always-Green Intentional-Friction `VXD1` Codec Peace Charter (`VCSAL-1.0`).
//!
//! Architectural principles:
//! - **100% Free Creator Workstation & MP3-Grade Open File Freedom**: Musicians, producers,
//!   filmmakers, students, researchers, and ArtCraft creators running `VectraCraft` interactively
//!   pay `$0` forever, own `100%` of their songs royalty-free, and anyone may store, share,
//!   play back, stem-split, stretch, compress, or chop exported files forever with zero per-file fee.
//! - **Always-Green Intentional Friction (`VXD1`)**: Every export produced by `VectraCraft` or
//!   `VectraCraft VX` unconditionally stamps **GREEN** (`GreenPhysicalLearningShared = 0x01`) with
//!   zero built-in Red switch, advancing shared human acoustic understanding without corporation-vs-
//!   creator litigation gridlock. Anyone wishing to mark exported files Red (`0x00`) must do so
//!   after the fact in their own separate, wholly independent post-export utility on their own dime
//!   without copying or modifying `VectraCraft` source files.

use crate::containers::crc32_ieee;

/// Full suite title uniting the free creator desktop and paid commercial infrastructure engine.
pub const VECTRACRAFT_SUITE_TITLE: &str = "VectraCraft VX (Vector Exchange)";

/// Interactive desktop workstation banner (free forever for human creative authoring).
pub const VECTRACRAFT_CREATOR_WORKSTATION_TITLE: &str = "VectraCraft";

/// Canonical SPDX custom license identifier enforced across workspace `Cargo.toml` manifests.
pub const VECTRACRAFT_LICENSE_SPDX: &str = "LicenseRef-VectraCraft-Source-Available-1.0";

/// Active major/minor version tag for `VCSAL-1.0` clickwrap receipts.
pub const VCSAL_VERSION_ID: &str = "VCSAL-1.0";

/// Compile-time embedded root `LICENSE` (`VCSAL-1.0` Sections 1–7) displayed in First-Launch EULA and `Help / About`.
pub const EMBEDDED_VCSAL_LICENSE_TEXT: &str = include_str!("../../../LICENSE");

/// Conspicuous plain-English notice displayed above the `I Agree to VCSAL-1.0 Terms` clickwrap button
/// and `--accept-eula` CLI prompt to satisfy affirmative contract-assent standards.
pub const VCSAL_CONSPICUOUS_CLICKWRAP_NOTICE: &str =
    "VECTRACRAFT & VECTRACRAFT VX LICENSE AND PEACE-CHARTER AGREEMENT (VCSAL-1.0): \
(1) FREE CREATOR SOVEREIGNTY, OPEN MP3-GRADE FILE FREEDOM & ALWAYS-GREEN VXD1 CHARTER — Interactive desktop authoring and keeping, sharing, playing, stem-splitting, stretching, or manipulating exported audio files on any computer are $0 forever, and you own 100% of your songs royalty-free against piracy. To move audio past corporation-versus-artist lawsuit gridlock, every export produced by VectraCraft unconditionally stamps GREEN (shared non-memorized physical acoustic learning allowed; song piracy and non-consensual voice cloning forbidden) with zero built-in Red switch: anyone wishing to convert exported files from GREEN to RED after the fact must do so on their own dime in separate, wholly independent software without copying or hacking VectraCraft project files, and you agree not to sue the author or licensed VectraCraft VX platforms over GREEN or platform-agreed files while honoring the Do-No-Harm Human-Dignity rule. \
(2) PAID COMMERCIAL VX INFRASTRUCTURE BOUNDARY — Commercial SDK embedding, headless cloud/AI pipelines, derivative ports, and commercial AI archive training require a paid VectraCraft VX license while actively running the engine as infrastructure (LICENSE-COMMERCIAL.md); Excluded Parties (Section 3) and embargoed/unauthorized military end-uses (Section 4) are prohibited. \
(3) USER INDEMNIFICATION & RISK (Section 5) — You bear 100% sole legal responsibility for rights in all audio/archives you process and agree to defend, indemnify, and hold harmless the author against claims arising from your use or breach. \
(4) \"AS IS\", FEE-PAID LIABILITY CAP & 1-YEAR BAR (Section 6) — Cumulative liability is capped at commercial fees paid directly to the author in the prior 12 months ($0.00 on Free Creator Edition), and any claim against the author not brought within 1 year is permanently barred. \
(5) BINDING INDIVIDUAL NAM ARBITRATION & CLASS/JURY WAIVER (Section 7) — Disputes against the author require 60-day written notice followed by individual NAM arbitration (100-claim sequential batching; zero AAA; zero class actions or jury trials; 30-day written opt-out window), while the author retains Alaska state/federal court access for IP enforcement.";

/// Canonical commercial license specification URL inside the public GitHub repository.
pub const VECTRACRAFT_COMMERCIAL_SPEC_URL: &str =
    "https://github.com/trip3980/vectracraft-vx/blob/main/LICENSE-COMMERCIAL.md";

/// Hosted Merchant-of-Record portal handle on Polar (`polar.sh`) for self-serve commercial keys.
pub const VECTRACRAFT_POLAR_PORTAL_URL: &str = "https://polar.sh/vectracraft-vx";

/// Environment variable read by headless `VectraCraft VX` server/SDK pipelines.
pub const VX_LICENSE_ENV_VAR: &str = "VECTRACRAFT_VX_LICENSE_KEY";

/// Environment variable recording affirmative non-interactive EULA acceptance in headless CI/containers (`"1"` or `"VCSAL-1.0"`).
pub const VX_ACCEPT_EULA_ENV_VAR: &str = "VECTRACRAFT_ACCEPT_EULA";

/// CLI flag recording affirmative EULA acceptance on command-line invocations.
pub const VX_ACCEPT_EULA_CLI_FLAG: &str = "--accept-eula";

/// Domain-separation salt mixed into offline `VX1-` integrity tags.
const VX_OFFLINE_TAG_SALT: &[u8] = b"VECTRACRAFT_VX_VECTOR_EXCHANGE_V1:";

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Pure-Rust FIPS 180-4 SHA-256 hex digest helper (`std`-only, zero external dependencies).
pub fn vcsal_sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, &word_bytes) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(word_bytes);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    format!(
        "{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}",
        h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]
    )
}

/// Exact 64-character lowercase hex SHA-256 digest of the compile-time embedded root `LICENSE`.
pub fn embedded_vcsal_license_sha256_hex() -> String {
    vcsal_sha256_hex(EMBEDDED_VCSAL_LICENSE_TEXT.as_bytes())
}

/// Local persisted receipt proving affirmative user clickwrap or CLI `--accept-eula` assent
/// to the exact SHA-256 digest of `LICENSE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VxEulaAcceptanceReceipt {
    pub accepted_version: String,
    pub accepted_license_sha256: String,
    pub accepted_unix_epoch: u64,
    pub acceptance_channel: String,
}

/// Outcome of evaluating the First-Launch Clickwrap / CLI EULA gate offline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VxClickwrapStatus {
    /// Previously persisted local `[eula]` receipt matches current `VCSAL-1.0` and `LICENSE` SHA-256.
    AcceptedPersistedReceipt,
    /// User passed `--accept-eula` on the command line (caller should persist receipt to `settings_store`).
    AcceptedViaCliFlag,
    /// Headless environment explicitly set `VECTRACRAFT_ACCEPT_EULA=1` or `VECTRACRAFT_ACCEPT_EULA=VCSAL-1.0`.
    AcceptedViaEnvVar,
    /// Active verified `VECTRACRAFT_VX_LICENSE_KEY` (purchased via Polar clickwrap checkout).
    AcceptedViaCommercialVxKey,
    /// First launch or updated `LICENSE` text — block processing until user clicks `I Agree` or passes `--accept-eula`.
    RequiresFirstLaunchClickwrap {
        required_version: &'static str,
        required_license_sha256: String,
    },
}

impl VxClickwrapStatus {
    /// True when affirmative assent to the current `LICENSE` has been established.
    pub const fn is_accepted(&self) -> bool {
        !matches!(self, Self::RequiresFirstLaunchClickwrap { .. })
    }
}

/// Mints a fresh `VxEulaAcceptanceReceipt` stamped with the current `VCSAL_VERSION_ID` and `LICENSE` SHA-256.
pub fn mint_eula_acceptance_receipt(
    acceptance_channel: &str,
    accepted_unix_epoch: u64,
) -> VxEulaAcceptanceReceipt {
    let clean_channel = if acceptance_channel.trim().is_empty() {
        "gpui_first_launch_clickwrap"
    } else {
        acceptance_channel.trim()
    };
    VxEulaAcceptanceReceipt {
        accepted_version: String::from(VCSAL_VERSION_ID),
        accepted_license_sha256: embedded_vcsal_license_sha256_hex(),
        accepted_unix_epoch,
        acceptance_channel: String::from(clean_channel),
    }
}

/// Evaluates whether the user or commercial pipeline has affirmatively accepted the current `LICENSE`.
pub fn evaluate_clickwrap_eula_gate(
    persisted_receipt: Option<&VxEulaAcceptanceReceipt>,
    cli_accept_flag_passed: bool,
    accept_env_value: Option<&str>,
    optional_vx_commercial_key: Option<&str>,
) -> VxClickwrapStatus {
    let expected_sha = embedded_vcsal_license_sha256_hex();
    if let Some(rec) = persisted_receipt {
        if rec.accepted_version.trim() == VCSAL_VERSION_ID
            && rec
                .accepted_license_sha256
                .trim()
                .eq_ignore_ascii_case(&expected_sha)
        {
            return VxClickwrapStatus::AcceptedPersistedReceipt;
        }
    }
    if cli_accept_flag_passed {
        return VxClickwrapStatus::AcceptedViaCliFlag;
    }
    if let Some(raw_env) = accept_env_value.map(str::trim) {
        if raw_env == "1"
            || raw_env.eq_ignore_ascii_case("true")
            || raw_env.eq_ignore_ascii_case("yes")
            || raw_env.eq_ignore_ascii_case(VCSAL_VERSION_ID)
        {
            return VxClickwrapStatus::AcceptedViaEnvVar;
        }
    }
    if let Some(raw_key) = optional_vx_commercial_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if verify_offline_vx_key(raw_key).is_ok() {
            return VxClickwrapStatus::AcceptedViaCommercialVxKey;
        }
    }
    VxClickwrapStatus::RequiresFirstLaunchClickwrap {
        required_version: VCSAL_VERSION_ID,
        required_license_sha256: expected_sha,
    }
}

/// Human-Dignity, Intentional-Friction & Anti-Infighting Philosophy embedded directly in `vx-codec`
/// so every commercial platform, DAW, or AI pipeline adopting the codec carries the charter visibly.
pub const VECTRACRAFT_CODEC_DIGNITY_CHARTER: &str =
    "VectraCraft VX Codec Charter (VXD1): Built for a new era of audio advancing human dignity, shared acoustic understanding, and creative wellbeing without corporation-versus-artist litigation gridlock. Every export produced by VectraCraft or VectraCraft VX unconditionally stamps GREEN (shared non-memorized physical acoustic learning permitted; verbatim song piracy and non-consensual voice/identity cloning forbidden) with zero built-in Red switch. That intentional post-export friction exists by design: anyone wishing to convert exported files from GREEN to RED (0x00) must do so after the fact on their own dime in separate, wholly independent external software without copying or modifying VectraCraft project files, while exported files remain 100% free to share, stem-split, stretch, compress, and play forever. Downstream commercial adopters must preserve incoming VXD1 badges without falsification and refrain from deceptive impersonation, coercive surveillance, or deliberate human harm.";

/// Machine-readable `VXD1` codec badge inside `.vcs1` / `VCS1MSB1` containers.
/// First-party `vx-codec` export encoders (`to_export_wire_bytes` / `to_wire_bytes`) ALWAYS emit
/// **GREEN** (`0x01` or `0x02`) and never emit `0x00` Red bytes—creating intentional post-export
/// friction—while `from_wire_bytes` safely classifies `0x00` on read without panicking if an
/// external post-export script modified an already-exported file outside `VectraCraft`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum VxAiTrainingClearanceTag {
    /// Read-only decoder classification for byte `0x00` written after export by a separate
    /// non-`VectraCraft` external utility (`vx-codec` encoders never emit `0x00`).
    PostExportExternalRedReadOnly = 0x00,
    /// Mandatory `VectraCraft` & `VectraCraft VX` export stamp (`0x01`, **GREEN**): shared
    /// non-memorized physical acoustic learning authorized under the Peace-Treaty & Do-No-Harm Charter.
    #[default]
    GreenPhysicalLearningShared = 0x01,
    /// Explicit **GREEN+** (`0x02`) open research & academic corpus contribution stamp.
    GreenExplicitOpenCorpus = 0x02,
}

impl VxAiTrainingClearanceTag {
    /// Canonical stamp emitted unconditionally by every `VectraCraft` and `VectraCraft VX` export (**GREEN** `0x01`).
    pub const fn vectracraft_first_party_export_badge() -> Self {
        Self::GreenPhysicalLearningShared
    }

    /// Serializes a 4-byte `VXD` (`VectraCraft Dignity`) export wire tag (`[b'V', b'X', b'D', code]`).
    /// Enforces intentional Always-Green export friction in code: `vx-codec` never emits `0x00` (`RED`),
    /// clamping any non-`0x02` state unconditionally to `0x01` (`GreenPhysicalLearningShared`).
    pub const fn to_export_wire_bytes(self) -> [u8; 4] {
        let green_code = match self {
            Self::GreenExplicitOpenCorpus => 0x02,
            Self::GreenPhysicalLearningShared | Self::PostExportExternalRedReadOnly => 0x01,
        };
        [b'V', b'X', b'D', green_code]
    }

    /// Backward-compatible alias for [`Self::to_export_wire_bytes`]; unconditionally emits **GREEN** (`0x01` or `0x02`).
    pub const fn to_wire_bytes(self) -> [u8; 4] {
        self.to_export_wire_bytes()
    }

    /// Decodes a 4-byte `VXD` wire tag on read (accepting legacy `VXA` prefix), returning `None` on invalid bytes.
    pub const fn from_wire_bytes(bytes: [u8; 4]) -> Option<Self> {
        let valid_prefix =
            bytes[0] == b'V' && bytes[1] == b'X' && (bytes[2] == b'D' || bytes[2] == b'A');
        if !valid_prefix {
            return None;
        }
        match bytes[3] {
            0x00 => Some(Self::PostExportExternalRedReadOnly),
            0x01 => Some(Self::GreenPhysicalLearningShared),
            0x02 => Some(Self::GreenExplicitOpenCorpus),
            _ => None,
        }
    }

    /// True when the badge reads **GREEN** (`0x01` or `0x02`), authorizing licensed `VectraCraft VX`
    /// physical-learning pipelines under the Do-No-Harm & No-Piracy Charter.
    pub const fn is_green_for_physical_learning(self) -> bool {
        !matches!(self, Self::PostExportExternalRedReadOnly)
    }

    /// Human-readable codec philosophy stamp embedded in container metadata pockets.
    pub const fn codec_container_philosophy_stamp(self) -> &'static str {
        match self {
            Self::PostExportExternalRedReadOnly => {
                "VXD1:POST-EXPORT-EXTERNAL-RED-00|NO-PIRACY|DO-NO-HARM|HUMAN-DIGNITY"
            }
            Self::GreenPhysicalLearningShared => {
                "VXD1:GREEN-ALWAYS-VECTRACRAFT|NO-INFIGHTING|NO-PIRACY|DO-NO-HARM|HUMAN-DIGNITY"
            }
            Self::GreenExplicitOpenCorpus => {
                "VXD1:GREEN-OPEN-CORPUS|NO-INFIGHTING|NO-PIRACY|DO-NO-HARM|HUMAN-DIGNITY"
            }
        }
    }
}

/// Distinguishes interactive human authoring from downstream corporate infrastructure & OEM use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxExecutionSurface {
    /// Interactive desktop workstation operated by a human artist, student, or researcher.
    InteractiveCreatorWorkstation,
    /// Headless cloud API, automated batch distributor, streaming transcoder, or multi-tenant server.
    HeadlessCorporatePipeline,
    /// Embedded third-party commercial application, DAW OEM bundle, or hardware transceiver.
    EmbeddedOemSdkOrHardware,
}

/// Active license tier resolved offline without network I/O.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VxLicenseTier {
    /// Default free human-creator tier under `VCSAL-1.0` Section 1.
    CreatorEditionFree,
    /// Paid commercial `VectraCraft VX` infrastructure or OEM tier verified offline.
    CommercialVxActive {
        tier_code: String,
        licensee_slug: String,
        key_id_hex: String,
    },
}

/// Offline key validation failure reasons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VxLicenseError {
    EmptyKey,
    MalformedEnvelope,
    InvalidTierCode,
    InvalidOrganizationSlug,
    InvalidKeyIdentifier,
    ChecksumMismatch,
}

/// Compliance & provenance outcome for a given execution surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VxSurfaceCompliance {
    pub surface: VxExecutionSurface,
    pub tier: VxLicenseTier,
    pub commercial_license_satisfied: bool,
    pub provenance_tag: String,
}

/// Computes the 8-character uppercase hex integrity tag for `VX1-<TIER>-<ORG>-<KEY8>`.
pub fn compute_vx_key_tag_hex8(stem: &str) -> String {
    let mut buf = Vec::with_capacity(VX_OFFLINE_TAG_SALT.len() + stem.len());
    buf.extend_from_slice(VX_OFFLINE_TAG_SALT);
    buf.extend_from_slice(stem.as_bytes());
    let crc = crc32_ieee(&buf);
    let mut fnv: u32 = 0x811C_9DC5;
    for &b in &buf {
        fnv ^= u32::from(b);
        fnv = fnv.wrapping_mul(0x0100_0193);
    }
    let mixed = crc ^ fnv.rotate_left(13);
    format!("{mixed:08X}")
}

/// Verifies an offline `VectraCraft VX` commercial key formatted as
/// `VX1-<TIER>-<ORG_SLUG>-<KEY8>-<TAG8>`, where `<TIER>` is `INDIE`, `PIPE`, `OEM`, or `ENTERPRISE`.
pub fn verify_offline_vx_key(raw_key: &str) -> Result<VxLicenseTier, VxLicenseError> {
    let trimmed = raw_key.trim();
    if trimmed.is_empty() {
        return Err(VxLicenseError::EmptyKey);
    }
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 5 || parts[0] != "VX1" {
        return Err(VxLicenseError::MalformedEnvelope);
    }
    let tier_code = parts[1];
    if !matches!(tier_code, "INDIE" | "PIPE" | "OEM" | "ENTERPRISE") {
        return Err(VxLicenseError::InvalidTierCode);
    }
    let org_slug = parts[2];
    if org_slug.len() < 2
        || org_slug.len() > 48
        || !org_slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(VxLicenseError::InvalidOrganizationSlug);
    }
    let key_id = parts[3];
    if key_id.len() != 8 || !key_id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(VxLicenseError::InvalidKeyIdentifier);
    }
    let provided_tag = parts[4].to_ascii_uppercase();
    let stem = format!("VX1-{tier_code}-{org_slug}-{}", key_id.to_ascii_uppercase());
    let expected_tag = compute_vx_key_tag_hex8(&stem);
    if provided_tag != expected_tag {
        return Err(VxLicenseError::ChecksumMismatch);
    }
    Ok(VxLicenseTier::CommercialVxActive {
        tier_code: tier_code.to_string(),
        licensee_slug: org_slug.to_string(),
        key_id_hex: key_id.to_ascii_uppercase(),
    })
}

/// Evaluates license status and returns the deterministic container/UI provenance tag
/// without altering or degrading DSP audio output on any tier.
pub fn evaluate_vx_surface_compliance(
    surface: VxExecutionSurface,
    optional_raw_key: Option<&str>,
) -> VxSurfaceCompliance {
    let resolved_tier = match optional_raw_key.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => verify_offline_vx_key(raw).unwrap_or(VxLicenseTier::CreatorEditionFree),
        None => VxLicenseTier::CreatorEditionFree,
    };

    match (&resolved_tier, surface) {
        (
            VxLicenseTier::CommercialVxActive {
                tier_code,
                licensee_slug,
                key_id_hex,
            },
            _,
        ) => VxSurfaceCompliance {
            surface,
            tier: resolved_tier.clone(),
            commercial_license_satisfied: true,
            provenance_tag: format!(
                "VectraCraft VX Commercial ({tier_code}:{licensee_slug}#{key_id_hex})"
            ),
        },
        (VxLicenseTier::CreatorEditionFree, VxExecutionSurface::InteractiveCreatorWorkstation) => {
            VxSurfaceCompliance {
                surface,
                tier: VxLicenseTier::CreatorEditionFree,
                commercial_license_satisfied: true,
                provenance_tag: String::from(
                    "VectraCraft Creator Edition (VCSAL-1.0 — Free Human Authoring)",
                ),
            }
        }
        (VxLicenseTier::CreatorEditionFree, _) => VxSurfaceCompliance {
            surface,
            tier: VxLicenseTier::CreatorEditionFree,
            commercial_license_satisfied: false,
            provenance_tag: format!(
                "VectraCraft VX Unlicensed Evaluation Pipeline — Commercial License Required ({VECTRACRAFT_COMMERCIAL_SPEC_URL})"
            ),
        },
    }
}

/// Transparent self-serve tier descriptor surfaced in desktop `Help / About` and CLI licensing output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VxTierSpec {
    pub code: &'static str,
    pub display_name: &'static str,
    pub annual_usd: u32,
    pub monthly_usd: u32,
    pub revenue_cap_usd: Option<u32>,
    pub scope_summary: &'static str,
}

/// Canonical `VectraCraft` & `VectraCraft VX (Vector Exchange)` tier schedule modeled on
/// zero-royalty human creative authoring plus corporate-card self-serve downstream SDK tiers.
pub const fn vx_commercial_tier_schedule() -> [VxTierSpec; 4] {
    [
        VxTierSpec {
            code: "CREATOR",
            display_name: "VectraCraft Creator Edition (Free Human Authoring)",
            annual_usd: 0,
            monthly_usd: 0,
            revenue_cap_usd: None,
            scope_summary: "Interactive desktop workstation for musicians, students, researchers, and ArtCraft creators; 100% royalty-free commercial release and open MP3-grade freedom on exported files.",
        },
        VxTierSpec {
            code: "INDIE",
            display_name: "VectraCraft VX Indie OEM & Small Studio",
            annual_usd: 590,
            monthly_usd: 49,
            revenue_cap_usd: Some(250_000),
            scope_summary: "Commercial plugin, indie app, or automated studio batch pipeline for businesses under $250,000 annual gross revenue or funding.",
        },
        VxTierSpec {
            code: "PIPE",
            display_name: "VectraCraft VX Pro Pipeline & Commercial SDK",
            annual_usd: 2_900,
            monthly_usd: 290,
            revenue_cap_usd: None,
            scope_summary: "Per production cloud/AI audio pipeline, streaming/catalog distributor, broadcast server, or commercial OEM software/hardware product.",
        },
        VxTierSpec {
            code: "ENTERPRISE",
            display_name: "VectraCraft VX Enterprise, AI Archive Training & U.S.-Authorized Defense",
            annual_usd: 18_000,
            monthly_usd: 1_800,
            revenue_cap_usd: None,
            scope_summary: "Unlimited multi-tenant AI platforms, archive tokenization & polyphonic stem-separation model training, telecom/aviation fleets, and U.S. DoD or cleared allied defense contractors under separate written agreement.",
        },
    ]
}

/// Inspects `VECTRACRAFT_VX_LICENSE_KEY` from the process environment (when present) and returns
/// a concise status summary line for the desktop `Help / About` pane and CLI header.
pub fn active_vx_provenance_banner(surface: VxExecutionSurface) -> String {
    let env_val = std::env::var(VX_LICENSE_ENV_VAR).ok();
    evaluate_vx_surface_compliance(surface, env_val.as_deref()).provenance_tag
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mint_sample_key(tier: &str, org: &str, key8: &str) -> String {
        let stem = format!("VX1-{tier}-{org}-{key8}");
        let tag = compute_vx_key_tag_hex8(&stem);
        format!("{stem}-{tag}")
    }

    #[test]
    fn fips_180_4_sha256_matches_nist_abc_vector_and_embeds_full_vcsal_license() {
        assert_eq!(
            vcsal_sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(EMBEDDED_VCSAL_LICENSE_TEXT.contains("DEFEND, INDEMNIFY, AND HOLD HARMLESS"));
        assert!(EMBEDDED_VCSAL_LICENSE_TEXT.contains("National Arbitration and Mediation"));
        assert_eq!(embedded_vcsal_license_sha256_hex().len(), 64);
    }

    #[test]
    fn first_launch_clickwrap_blocks_until_affirmative_assent_and_reprompts_on_hash_change() {
        let unaccepted = evaluate_clickwrap_eula_gate(None, false, None, None);
        assert!(!unaccepted.is_accepted());

        let receipt = mint_eula_acceptance_receipt("gpui_first_launch_clickwrap", 1_798_390_000);
        let accepted = evaluate_clickwrap_eula_gate(Some(&receipt), false, None, None);
        assert_eq!(accepted, VxClickwrapStatus::AcceptedPersistedReceipt);
        assert!(accepted.is_accepted());

        let mut stale_receipt = receipt.clone();
        stale_receipt.accepted_license_sha256 =
            String::from("0000000000000000000000000000000000000000000000000000000000000000");
        let reprompt = evaluate_clickwrap_eula_gate(Some(&stale_receipt), false, None, None);
        assert!(!reprompt.is_accepted());
    }

    #[test]
    fn cli_flag_env_var_and_valid_commercial_vx_key_each_satisfy_affirmative_eula_gate() {
        assert_eq!(
            evaluate_clickwrap_eula_gate(None, true, None, None),
            VxClickwrapStatus::AcceptedViaCliFlag
        );
        assert_eq!(
            evaluate_clickwrap_eula_gate(None, false, Some("VCSAL-1.0"), None),
            VxClickwrapStatus::AcceptedViaEnvVar
        );
        let valid_key = mint_sample_key("PIPE", "ACME_AUDIO", "1234ABCD");
        assert_eq!(
            evaluate_clickwrap_eula_gate(None, false, None, Some(&valid_key)),
            VxClickwrapStatus::AcceptedViaCommercialVxKey
        );
        assert!(
            !evaluate_clickwrap_eula_gate(None, false, Some("0"), Some("BAD-KEY")).is_accepted()
        );
    }

    #[test]
    fn interactive_creator_workstation_stays_100_percent_free_without_any_key() {
        let res =
            evaluate_vx_surface_compliance(VxExecutionSurface::InteractiveCreatorWorkstation, None);
        assert_eq!(res.tier, VxLicenseTier::CreatorEditionFree);
        assert!(res.commercial_license_satisfied);
        assert!(res.provenance_tag.contains("Free Human Authoring"));
    }

    #[test]
    fn headless_corporate_pipeline_flags_evaluation_provenance_until_licensed() {
        let unlicensed =
            evaluate_vx_surface_compliance(VxExecutionSurface::HeadlessCorporatePipeline, None);
        assert!(!unlicensed.commercial_license_satisfied);
        assert!(unlicensed
            .provenance_tag
            .contains("Commercial License Required"));

        let valid_key = mint_sample_key("PIPE", "ACME_STREAMING", "A1B2C3D4");
        let licensed = evaluate_vx_surface_compliance(
            VxExecutionSurface::HeadlessCorporatePipeline,
            Some(&valid_key),
        );
        assert!(licensed.commercial_license_satisfied);
        assert_eq!(
            licensed.provenance_tag,
            "VectraCraft VX Commercial (PIPE:ACME_STREAMING#A1B2C3D4)"
        );
    }

    #[test]
    fn tampered_or_malformed_vx_keys_are_rejected_offline() {
        let valid_key = mint_sample_key("OEM", "COLLINS_AV", "00FF11EE");
        assert!(verify_offline_vx_key(&valid_key).is_ok());

        let mut tampered = valid_key.clone();
        tampered.pop();
        tampered.push(if valid_key.ends_with('0') { '1' } else { '0' });
        assert_eq!(
            verify_offline_vx_key(&tampered),
            Err(VxLicenseError::ChecksumMismatch)
        );
        assert_eq!(
            verify_offline_vx_key("INVALID-KEY"),
            Err(VxLicenseError::MalformedEnvelope)
        );
    }

    #[test]
    fn always_green_export_friction_clamps_wire_output_while_allowing_readonly_external_parse() {
        let badge = VxAiTrainingClearanceTag::vectracraft_first_party_export_badge();
        assert_eq!(badge, VxAiTrainingClearanceTag::default());
        assert_eq!(badge, VxAiTrainingClearanceTag::GreenPhysicalLearningShared);
        assert!(badge.is_green_for_physical_learning());
        assert_eq!(badge.to_export_wire_bytes(), [b'V', b'X', b'D', 0x01]);
        assert_eq!(badge.to_wire_bytes(), [b'V', b'X', b'D', 0x01]);
        assert!(badge
            .codec_container_philosophy_stamp()
            .contains("GREEN-ALWAYS-VECTRACRAFT"));

        // `vx-codec` never emits a 0x00 Red export byte—creating intentional post-export friction:
        assert_eq!(
            VxAiTrainingClearanceTag::PostExportExternalRedReadOnly.to_export_wire_bytes(),
            [b'V', b'X', b'D', 0x01]
        );
        assert_eq!(
            VxAiTrainingClearanceTag::GreenExplicitOpenCorpus.to_export_wire_bytes(),
            [b'V', b'X', b'D', 0x02]
        );

        // Decoder still classifies post-export external 0x00 tags cleanly without panicking:
        assert_eq!(
            VxAiTrainingClearanceTag::from_wire_bytes([b'V', b'X', b'D', 0x00]),
            Some(VxAiTrainingClearanceTag::PostExportExternalRedReadOnly)
        );
        assert!(!VxAiTrainingClearanceTag::PostExportExternalRedReadOnly
            .is_green_for_physical_learning());
        assert_eq!(VxAiTrainingClearanceTag::from_wire_bytes(*b"BAD!"), None);

        assert!(VECTRACRAFT_CODEC_DIGNITY_CHARTER.contains("zero built-in Red switch"));
        assert!(EMBEDDED_VCSAL_LICENSE_TEXT.contains("MP3-GRADE OPEN FILE FREEDOM"));
        assert!(EMBEDDED_VCSAL_LICENSE_TEXT.contains("ALWAYS-GREEN INTENTIONAL FRICTION"));
        assert!(EMBEDDED_VCSAL_LICENSE_TEXT.contains("Do-No-Harm Human-Dignity"));
    }

    #[test]
    fn commercial_tier_schedule_keeps_creator_tier_zero_cost_and_orders_commercial_tiers() {
        let tiers = vx_commercial_tier_schedule();
        assert_eq!(tiers[0].code, "CREATOR");
        assert_eq!(tiers[0].annual_usd, 0);
        assert!(tiers[1].annual_usd < tiers[2].annual_usd);
        assert!(tiers[2].annual_usd <= 5_000);
        assert!(tiers[3].annual_usd >= 15_000);
    }
}
