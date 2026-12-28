//! Bounds of the ammo tables and the size of the intercepts table.

#![allow(non_snake_case)]

use crate::doom::p_inter;
use crate::doom::p_maputl;

// ---------------------------------------------------------------------------
// p_inter.c: maxammo and clipammo
// ---------------------------------------------------------------------------

/// Sanity check: every ammo type must allow a positive cap and pickup amount,
/// otherwise no ammo of that type can ever be picked up.
#[test]
fn ammo_arrays_positive() {
    unsafe {
        for i in 0..4 {
            assert!(p_inter::maxammo[i] > 0, "maxammo[{}] must be > 0", i);
            assert!(p_inter::clipammo[i] > 0, "clipammo[{}] must be > 0", i);
        }
    }
}

// ---------------------------------------------------------------------------
// p_maputl.c: intercepts array
// ---------------------------------------------------------------------------

/// The `intercepts[]` scratch array used by `P_PathTraverse` must hold exactly
/// `MAXINTERCEPTS` entries — both the C source and Rust port size it from the
/// same constant.
#[test]
fn intercepts_array_length() {
    unsafe {
        assert_eq!(p_maputl::intercepts.len(), p_maputl::MAXINTERCEPTS);
    }
}
