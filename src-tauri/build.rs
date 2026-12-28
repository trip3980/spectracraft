// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]

fn main() {
    #[cfg(feature = "tauri-native")]
    tauri_build::build();
}
