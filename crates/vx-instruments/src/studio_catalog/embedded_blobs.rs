// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Pure compile-time fallback JSON blobs (`PureDataBank`, zero functions, zero mutable state).

pub(super) static SOURCE_PROFILES_JSON: &str =
    include_str!("../../../../vectracraft-mono/capture-reference/source-profiles-138.json");

pub(super) static MIC_ARCHIVE_JSON: &str =
    include_str!("../../../../vectracraft-mono/capture-reference/mic-archive-972.json");

pub(super) static ACOUSTIC_MATERIALS_JSON: &str =
    include_str!("../../../../vectracraft-mono/capture-reference/acoustic-materials-32.json");
