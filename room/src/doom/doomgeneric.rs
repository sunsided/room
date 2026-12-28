//! Rust port of vendor/doomgeneric/doomgeneric.c.
//!
//! Platform abstraction entry point for the doomgeneric framework.
//!
//! `doomgeneric` is a thin portability shim that decouples the Doom engine
//! core from any particular windowing/audio backend.  Platform implementors
//! provide seven callbacks (`DG_Init`, `DG_DrawFrame`, `DG_SleepMs`,
//! `DG_GetTicksMs`, `DG_GetKey`, `DG_GetMouse`, `DG_SetWindowTitle`); the engine calls these
//! instead of talking to the OS directly.
//!
//! This module covers the library side: it owns the shared frame-buffer
//! pointer [`DG_ScreenBuffer`] and implements [`doomgeneric_Create`], which
//! allocates that buffer, stores the command-line arguments, and launches
//! the main engine entry point.
//!
//! Rust differences from C:
//! - The C code allocates the screen buffer with `malloc` and never frees it
//!   (intentional leak in a long-running process).  This port allocates via
//!   `Vec<u32>` and uses `std::mem::forget` to produce the same intentional
//!   leak, maintaining ABI equivalence while using Rust allocation.

#![allow(non_upper_case_globals, non_snake_case)]

use std::ffi::{c_char, c_int, CStr};
use std::ptr;

use super::m_argv::set_args;

/// Width of the doomgeneric frame buffer in pixels.
///
/// Matches `DOOMGENERIC_RESX` in `doomgeneric.h` (default 640).
pub const DOOMGENERIC_RESX: usize = 640;

/// Height of the doomgeneric frame buffer in pixels.
///
/// Matches `DOOMGENERIC_RESY` in `doomgeneric.h` (default 400).
pub const DOOMGENERIC_RESY: usize = 400;

/// Total pixel count for one complete frame (`RESX * RESY`).
///
/// Convenience constant used when allocating or iterating over [`DG_ScreenBuffer`].
pub const DOOMGENERIC_PIXELS: usize = DOOMGENERIC_RESX * DOOMGENERIC_RESY;

/// Shared frame-buffer pointer written by the renderer and read by the platform backend.
///
/// Corresponds to `pixel_t *DG_ScreenBuffer` in `doomgeneric.c`.  After
/// [`doomgeneric_Create`] runs, this points to a heap-allocated array of
/// [`DOOMGENERIC_PIXELS`] `u32` values (RGBA8 or BGRA8 depending on the
/// build).  The renderer (`R_DrawColumn`, `R_DrawSpan`, etc.) writes pixels
/// into this buffer each frame; the platform backend reads from it inside
/// `DG_DrawFrame` to upload the frame to the display.
///
/// Initialised to `null`; valid only after [`doomgeneric_Create`] has been
/// called.
#[no_mangle]
pub static mut DG_ScreenBuffer: *mut u32 = ptr::null_mut();

extern "C" {
    /// Platform-provided initialisation callback.
    ///
    /// The platform implementation (e.g., `gpu.rs` or `headless.rs`) must
    /// define this symbol.  Called once by [`doomgeneric_Create`] after the
    /// screen buffer is allocated; responsible for creating the window,
    /// setting up audio, etc.
    fn DG_Init();

    /// Main engine entry point; never returns under normal operation.
    ///
    /// Defined in `d_main.c`.  Runs the game loop until the process exits.
    fn D_DoomMain();
}

/// Initialise the Doom engine and enter the main game loop.
///
/// Corresponds to `doomgeneric_Create` in `doomgeneric.c`.  This is the
/// primary entry point called by the host application after setting up any
/// platform-specific context.
///
/// Steps performed:
/// 1. Call each ported module's link-anchor to prevent LTO from removing
///    `#[no_mangle]` symbols that are only declared as `extern "C"`.
/// 2. Store the arguments with [`set_args`], which expands `@file` arguments.
/// 3. Allocate the screen buffer ([`DOOMGENERIC_PIXELS`] × 4 bytes) via
///    `Vec` and intentionally leak it so the lifetime matches the C `malloc`
///    version.
/// 4. Call `DG_Init` so the platform backend can create its window/context.
/// 5. Call `D_DoomMain`, which never returns under normal operation.
///
/// # Safety
/// - `argv` must point to an array of at least `argc` valid NUL-terminated
///   C strings. They are copied.
/// - This function must be called exactly once; calling it a second time
///   would leak the first screen buffer and ignore the new arguments.
#[no_mangle]
pub unsafe extern "C" fn doomgeneric_Create(argc: c_int, argv: *mut *mut c_char) {
    set_args(
        (0..argc as usize)
            .map(|i| CStr::from_ptr(*argv.add(i)).to_owned())
            .collect(),
    );

    let total_pixels = DOOMGENERIC_RESX * DOOMGENERIC_RESY;
    let mut buffer = vec![0u32; total_pixels];
    DG_ScreenBuffer = buffer.as_mut_ptr();
    std::mem::forget(buffer);

    DG_Init();
    D_DoomMain();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dg_screenbuffer_is_null_init() {
        unsafe {
            assert!(DG_ScreenBuffer.is_null());
        }
    }
}
