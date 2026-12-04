//! Platform linker configuration for `spectracraft-gpui`.
//!
//! Windows MSVC defaults main-thread stack size to 1 MiB, which can overflow in unoptimized
//! debug builds (`cargo test` / `cargo run`) when GPUI constructs deep layout trees. Match
//! POSIX 8 MiB stack headroom explicitly on MSVC targets as a mitigation candidate while
//! `0xc0000005 STATUS_ACCESS_VIOLATION` awaits independent Windows runner verification.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/STACK:8388608");
    }
}
