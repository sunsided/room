//! Tests for `p_map.c` — the constant for the spechit overrun emulation.

#![allow(non_snake_case)]

use crate::doom::c_ffi;
use crate::doom::p_map;

// ---------------------------------------------------------------------------
// DEFAULT_SPECHIT_MAGIC — spechit overflow sentinel
// ---------------------------------------------------------------------------

/// `DEFAULT_SPECHIT_MAGIC = 0x01C09C98`.
///
/// When the number of spechit lines exceeds the array bound in vanilla Doom,
/// the overflow writes into adjacent memory.  Chocolate Doom detects this by
/// checking that the word following the array still contains this sentinel.
#[test]
fn default_spechit_magic_value() {
    assert_eq!(c_ffi::DEFAULT_SPECHIT_MAGIC, 0x01C09C98);
}

// ---------------------------------------------------------------------------
// Movement bounding box — default zero
// ---------------------------------------------------------------------------

/// `tmbbox` must contain exactly 4 entries (one per box edge).
#[test]
fn tmbbox_length_is_4() {
    unsafe {
        assert_eq!(p_map::tmbbox.len(), 4);
    }
}
