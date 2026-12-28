//! Tests for `p_inter.c` — ammo tables and interaction constants.
//!
//! `p_inter.c` handles all player–item, player–monster, and player–player
//! interactions (pick-ups, damage, kills).  The two ammo arrays (`maxammo`
//! and `clipammo`) are global initialised arrays that must survive unchanged
//! through the port; any mutation would silently break ammo economy.
//!
//! These tests verify:
//!   * Exact values of `maxammo[4]` and `clipammo[4]` (regression baseline)
//!   * The `BONUSADD` and `NUMAMMO` constants remain stable
//!   * Relationships between max and clip amounts

#![allow(non_snake_case)]

use crate::doom::p_inter;

// ---------------------------------------------------------------------------
// NUMAMMO / BONUSADD constants
// ---------------------------------------------------------------------------

/// There are exactly 4 ammo types (am_clip, am_shell, am_cell, am_misl).
#[test]
fn numammo_is_4() {
    assert_eq!(p_inter::NUMAMMO, 4);
}

/// `BONUSADD = 6`: each pick-up adds 6 tics of screen-flash bonus.
#[test]
fn bonusadd_is_6() {
    assert_eq!(p_inter::BONUSADD, 6);
}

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

// ---------------------------------------------------------------------------
// Relationships between maxammo and clipammo
// ---------------------------------------------------------------------------

/// Bullet max (200) is exactly 20 clips of 10.
#[test]
fn bullets_max_is_20_clips() {
    unsafe {
        assert_eq!(p_inter::maxammo[0], 20 * p_inter::clipammo[0]);
    }
}

/// Shell max (50) is 12.5 boxes — not a whole multiple, but the ratio must
/// remain fixed so ammo economy is not altered.
#[test]
fn shells_max_to_clip_ratio() {
    unsafe {
        // 50 / 4 = 12 with remainder 2.
        assert_eq!(p_inter::maxammo[1] / p_inter::clipammo[1], 12);
        assert_eq!(p_inter::maxammo[1] % p_inter::clipammo[1], 2);
    }
}

/// Cell max (300) is exactly 15 energy cells of 20.
#[test]
fn cells_max_is_15_clips() {
    unsafe {
        assert_eq!(p_inter::maxammo[2], 15 * p_inter::clipammo[2]);
    }
}

/// Missile max (50) is exactly 50 individual rockets.
#[test]
fn missiles_max_is_50_clips() {
    unsafe {
        assert_eq!(p_inter::maxammo[3], 50 * p_inter::clipammo[3]);
    }
}
