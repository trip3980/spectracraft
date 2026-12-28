#![forbid(unsafe_code)]

//! Pure-Rust Zero-Dependency Media Stager CLI (`stage_vx_voice_kit_media`)
//! Materializes all three `24-bit` `48 kHz` A/B/C listening `.wav` reels and both three-way
//! Clean-Baseline ("Dollar-Bill") `.png` comparison charts inside
//! `assets/vx_voice_foundation_oem_kit_v3_2/`.

use std::path::Path;
use vx_voice_oem::stage_kit_media_if_missing;

fn main() -> Result<(), String> {
    let target = match std::env::args().nth(1) {
        Some(arg) => arg,
        None => "assets/vx_voice_foundation_oem_kit_v3_2".to_string(),
    };
    stage_kit_media_if_missing(Path::new(&target))?;
    println!("STAGED_KIT_MEDIA_OK={target}");
    Ok(())
}
