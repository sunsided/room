//! Fixed-point constants that `r_data.rs` relies on.

#![allow(non_snake_case)]

use crate::doom::m_fixed::{FRACBITS, FRACUNIT};

// ---------------------------------------------------------------------------
// Constants used internally by r_data.rs / r_textures
// ---------------------------------------------------------------------------

/// `FRACBITS` is used throughout the texture-coordinate arithmetic in
/// `r_data.rs` as well as many other modules.  It must be exactly 16.
#[test]
fn fracbits_is_16() {
    assert_eq!(FRACBITS, 16);
}

/// `FRACUNIT` = 1 << 16.  Encoded in the WAD and used in offset calculations.
#[test]
fn fracunit_is_65536() {
    assert_eq!(FRACUNIT, 65536);
}
