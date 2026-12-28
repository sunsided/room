//! Build script for `doomgeneric-sys`.
//!
//! Compiles `test_helpers.c`, which gives the tests of the `room` crate access
//! to constants and struct sizes from the original headers in
//! `vendor/doomgeneric`. The engine itself is written in Rust; no C engine code
//! is compiled here.
//!
//! ## Build flags
//!
//! The headers are read with the preprocessor definitions of the original
//! doomgeneric Linux/X11 build:
//!
//! | Flag | Purpose |
//! |------|---------|
//! | `NORMALUNIX` | Enable POSIX / Unix code paths |
//! | `LINUX` | Linux-specific system calls |
//! | `_DEFAULT_SOURCE` | Expose POSIX extensions from glibc |

use std::path::PathBuf;

fn main() {
    let vendor = PathBuf::from("../vendor/doomgeneric");

    // Emit cargo rerun-if-changed directives so the build is incremental.
    println!("cargo:rerun-if-changed=../vendor/doomgeneric");
    println!("cargo:rerun-if-changed=test_helpers.c");

    let mut build = cc::Build::new();

    build
        // Use the vendor directory for include resolution.
        .include(&vendor)
        // Match the original doomgeneric Linux build flags.
        .define("NORMALUNIX", None)
        .define("LINUX", None)
        .define("_DEFAULT_SOURCE", None)
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-sign-compare")
        .flag_if_supported("-Wno-implicit-fallthrough")
        .flag_if_supported("-Wno-unused-but-set-variable")
        .flag_if_supported("-Wno-maybe-uninitialized");

    // If the user is running with AddressSanitizer on the Rust side, also
    // instrument the C file.
    if std::env::var("ASAN").is_ok() {
        build
            .flag_if_supported("-fsanitize=address")
            .flag_if_supported("-fno-omit-frame-pointer")
            .flag_if_supported("-g");
    }

    // Exposes C #define constants and struct layout values for Rust layout-guard tests.
    build.file("test_helpers.c");

    build.compile("doomgeneric");

    // Link against libm.
    println!("cargo:rustc-link-lib=m");
}
