//! Tests for the ammo tables of `p_inter.c`.

#![allow(non_snake_case)]

use crate::doom::p_inter;

// ---------------------------------------------------------------------------
// maxammo — per-type ammo caps
// ---------------------------------------------------------------------------

/// All four maxammo entries match the verbatim C initializer: {200, 50, 300, 50}.
#[test]
fn maxammo_exact_values() {
    unsafe {
        assert_eq!(
            p_inter::maxammo,
            [200, 50, 300, 50],
            "maxammo array mismatch"
        );
    }
}

// ---------------------------------------------------------------------------
// clipammo — per-clip (single pick-up) amounts
// ---------------------------------------------------------------------------

/// All four clipammo entries match the verbatim C initializer: {10, 4, 20, 1}.
#[test]
fn clipammo_exact_values() {
    unsafe {
        assert_eq!(p_inter::clipammo, [10, 4, 20, 1], "clipammo array mismatch");
    }
}
