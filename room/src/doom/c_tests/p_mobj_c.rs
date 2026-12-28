//! Tests for `p_mobj.rs` — map-object physics constants and item-queue globals.
//!
//! `p_mobj.rs` owns the mobj (map object) creation, movement, and lifecycle.
//! Key constants (`STOPSPEED`, `FRICTION`) govern the sliding physics for all
//! moving objects; they must not change between the C implementation and any
//! Rust port.
//!
//! These tests verify:
//!   * `STOPSPEED` and `FRICTION` constant values
//!   * `ITEMQUESIZE` matches the array dimensions

#![allow(non_snake_case)]

use crate::doom::c_ffi;
use crate::doom::m_fixed::FRACUNIT;
use crate::doom::p_mobj;

// ---------------------------------------------------------------------------
// STOPSPEED / FRICTION constants
// ---------------------------------------------------------------------------

/// `STOPSPEED = 0x1000` fixed-point units/tic².  When the horizontal
/// velocity magnitude drops below this value, it is zeroed.
#[test]
fn stopspeed_is_0x1000() {
    assert_eq!(p_mobj::STOPSPEED, 0x1000);
    assert_eq!(p_mobj::STOPSPEED, 4096);
}

/// `FRICTION = 0xe800` is the per-tic velocity multiplier applied while the
/// object is on the floor.  Being less than FRACUNIT causes deceleration.
/// The cast via u32 matches the C declaration, which treats the hex literal as
/// unsigned before storing it in the signed `int` global.
#[test]
fn friction_is_0xe800() {
    // The C constant is defined as 0xe800 which fits in a signed 32-bit int.
    assert_eq!(p_mobj::FRICTION, 0xe800_u32 as i32);
    assert_eq!(p_mobj::FRICTION, 59392_u32 as i32);
}

/// FRICTION is less than FRACUNIT, so it decelerates objects.
#[test]
fn friction_is_less_than_fracunit() {
    // 0xe800 = 59392 < 65536 = FRACUNIT, so every tic reduces velocity.
    assert!(
        p_mobj::FRICTION < FRACUNIT,
        "FRICTION must be < FRACUNIT for deceleration"
    );
}

/// STOPSPEED is much smaller than FRACUNIT (1 map unit = FRACUNIT);
/// it represents a tiny per-tic velocity threshold.
#[test]
fn stopspeed_is_small_fraction_of_fracunit() {
    assert!(p_mobj::STOPSPEED < FRACUNIT);
    // 0x1000 / 0x10000 = 1/16 of a map unit per tic.
    assert_eq!(FRACUNIT / p_mobj::STOPSPEED, 16);
}

// ---------------------------------------------------------------------------
// Item respawn queue
// ---------------------------------------------------------------------------

/// `ITEMQUESIZE = 128`: the item-respawn ring buffer holds 128 slots.
#[test]
fn itemquesize_is_128() {
    assert_eq!(c_ffi::ITEMQUESIZE, 128);
}

/// The respawn queue is exactly ITEMQUESIZE entries of mapthing_t.
#[test]
fn itemrespawnque_length() {
    unsafe {
        assert_eq!(p_mobj::itemrespawnque.len(), c_ffi::ITEMQUESIZE);
    }
}

/// `itemrespawntime` has exactly ITEMQUESIZE entries.
#[test]
fn itemrespawntime_length_is_itemquesize() {
    unsafe {
        assert_eq!(p_mobj::itemrespawntime.len(), c_ffi::ITEMQUESIZE);
    }
}
