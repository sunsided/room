//! Tests for the tables of `p_enemy.c` that map the 8 movement directions to
//! velocities.

#![allow(non_snake_case)]

use std::ffi::c_int;

use crate::doom::c_ffi;
use crate::doom::m_fixed::FRACUNIT;

// ---------------------------------------------------------------------------
// xspeed / yspeed — 8-directional movement velocity tables
// ---------------------------------------------------------------------------

/// `xspeed[8]` contains the X velocity component for each of the 8 movement
/// directions (East=0, NE=1, N=2, NW=3, W=4, SW=5, S=6, SE=7).
/// Values (verbatim from p_enemy.c): {FRACUNIT, 47000, 0, -47000,
///   -FRACUNIT, -47000, 0, 47000}.
#[test]
fn xspeed_exact_values() {
    let expected: [c_int; 8] = [FRACUNIT, 47000, 0, -47000, -FRACUNIT, -47000, 0, 47000];
    unsafe {
        for (i, (&got, &want)) in c_ffi::xspeed.iter().zip(expected.iter()).enumerate() {
            assert_eq!(got, want, "xspeed[{i}]: got {got}, want {want}");
        }
    }
}

/// `yspeed[8]` contains the Y velocity component for each direction.
/// Values: {0, 47000, FRACUNIT, 47000, 0, -47000, -FRACUNIT, -47000}.
#[test]
fn yspeed_exact_values() {
    let expected: [c_int; 8] = [0, 47000, FRACUNIT, 47000, 0, -47000, -FRACUNIT, -47000];
    unsafe {
        for (i, (&got, &want)) in c_ffi::yspeed.iter().zip(expected.iter()).enumerate() {
            assert_eq!(got, want, "yspeed[{i}]: got {got}, want {want}");
        }
    }
}
