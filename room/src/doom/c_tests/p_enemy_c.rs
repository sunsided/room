//! Tests for `p_enemy.c` — monster AI globals and constants.
//!
//! `p_enemy.c` implements all monster AI: target acquisition, pathfinding,
//! attack dispatch, and the brain (Spider Mastermind teleportation) logic.
//! The `xspeed[]` and `yspeed[]` tables map the 8 movement directions to
//! fixed-point velocity components; they must be identical in any Rust port or
//! all monster movement directions will be wrong.
//!
//! These tests verify:
//!   * Exact values of the `xspeed` and `yspeed` direction tables
//!   * `TRACEANGLE`, `FATSPREAD`, and `SKULLSPEED` constant values
//!   * The number of brain targets

#![allow(non_snake_case)]

use std::ffi::c_int;

use crate::doom::m_fixed::FRACUNIT;
use crate::doom::p_enemy;
use crate::doom::tables::ANG90;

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
        for (i, (&got, &want)) in p_enemy::xspeed.iter().zip(expected.iter()).enumerate() {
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
        for (i, (&got, &want)) in p_enemy::yspeed.iter().zip(expected.iter()).enumerate() {
            assert_eq!(got, want, "yspeed[{i}]: got {got}, want {want}");
        }
    }
}

/// Both speed tables have exactly 8 entries (one per movement direction).
#[test]
fn speed_tables_have_8_entries() {
    unsafe {
        assert_eq!(p_enemy::xspeed.len(), 8, "xspeed");
        assert_eq!(p_enemy::yspeed.len(), 8, "yspeed");
    }
}

/// Opposite directions have negated X and Y components.
#[test]
fn opposite_directions_are_negated() {
    unsafe {
        // East (0) vs West (4)
        assert_eq!(p_enemy::xspeed[0], -p_enemy::xspeed[4]);
        assert_eq!(p_enemy::yspeed[0], -p_enemy::yspeed[4]);
        // North (2) vs South (6)
        assert_eq!(p_enemy::xspeed[2], -p_enemy::xspeed[6]);
        assert_eq!(p_enemy::yspeed[2], -p_enemy::yspeed[6]);
    }
}

// ---------------------------------------------------------------------------
// TRACEANGLE constant
// ---------------------------------------------------------------------------

/// `TRACEANGLE = 0xc000000`.  This is the BAM turn-rate applied each tic
/// when a homing missile tries to home in on its target.
#[test]
fn traceangle_value() {
    unsafe {
        assert_eq!(p_enemy::TRACEANGLE, 0xc000000);
    }
}

// ---------------------------------------------------------------------------
// FATSPREAD / SKULLSPEED constants
// ---------------------------------------------------------------------------

/// `FATSPREAD = ANG90 / 8`.  The angular spread between Mancubus fireballs.
#[test]
fn fatspread_is_ang90_over_8() {
    assert_eq!(p_enemy::FATSPREAD, ANG90 as c_int / 8);
}

/// `SKULLSPEED = 20 × FRACUNIT`.  The Lost Soul charges at 20 map units/tic.
#[test]
fn skullspeed_is_20_fracunits() {
    assert_eq!(p_enemy::SKULLSPEED, 20 * FRACUNIT);
    assert_eq!(p_enemy::SKULLSPEED, 20 * 65536);
}

// ---------------------------------------------------------------------------
// Brain-target globals — default zero / NULL
// ---------------------------------------------------------------------------

/// `braintargets` has exactly 32 slots.
#[test]
fn braintargets_has_32_slots() {
    unsafe {
        assert_eq!(p_enemy::braintargets.len(), 32);
    }
}
