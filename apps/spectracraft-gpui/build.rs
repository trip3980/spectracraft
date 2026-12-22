//! Platform linker configuration for `spectracraft-gpui`.
//!
//! Windows MSVC defaults main-thread stack size to 1 MiB, which can overflow in unoptimized
//! debug builds (`cargo test` / `cargo run`) when GPUI constructs deep layout trees. Match the
//! 16 MiB stack headroom set in `.cargo/config.toml` and `desktop-ci.yml` so `build.rs` never
//! overrides it back down to 8 MiB on MSVC targets.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/STACK:16777216");
    }
}
