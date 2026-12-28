//! Tests for `g_game.c` — movement speed tables and game-state defaults.
//!
//! `g_game.c` owns the core game loop, the player-input movement tables, and
//! miscellaneous game-state globals.  The movement tables (`forwardmove`,
//! `sidemove`, `angleturn`) are static initialisers — they are **non-zero**
//! at program start and must not change between runs.
//!
//! These tests verify:
//!   * Relationships between slow/fast/normal speeds
//!   * Settings that are on by default
//!   * Constants (`BODYQUESIZE`, `TURBOTHRESHOLD`, `SLOWTURNTICS`) remain stable

#![allow(non_snake_case)]

use crate::doom::g_game;

// ---------------------------------------------------------------------------
// Forward-movement speed table
// ---------------------------------------------------------------------------

/// The fast forward speed is exactly double the slow speed.
/// Vanilla Doom: `{0x19, 0x32}` = `{25, 50}`.
#[test]
fn forwardmove_fast_is_double_slow() {
    unsafe {
        assert_eq!(
            g_game::forwardmove[1],
            g_game::forwardmove[0] * 2,
            "fast forwardmove should be 2× slow"
        );
    }
}

// ---------------------------------------------------------------------------
// Turn-speed table
// ---------------------------------------------------------------------------

/// Fast turn speed is exactly 2× normal turn speed.
#[test]
fn angleturn_fast_is_double_normal() {
    unsafe {
        assert_eq!(
            g_game::angleturn[1],
            g_game::angleturn[0] * 2,
            "fast angleturn should be 2× normal"
        );
    }
}

/// Slow turn speed is exactly half the normal turn speed.
/// This is the quirk that makes the player momentarily turn slowly when a
/// turn key is first pressed; important to preserve in any Rust port.
#[test]
fn angleturn_slow_is_half_normal() {
    unsafe {
        assert_eq!(
            g_game::angleturn[2],
            g_game::angleturn[0] / 2,
            "slow angleturn should be angleturn[0]/2"
        );
    }
}

// ---------------------------------------------------------------------------
// MAXPLMOVE / TURBOTHRESHOLD relationship
// ---------------------------------------------------------------------------

/// `MAXPLMOVE` is `#define MAXPLMOVE (forwardmove[1])` in g_game.c.
/// The turbo-cheat detector compares `mom` > `TURBOTHRESHOLD * MAXPLMOVE`
/// per axis; if `forwardmove[1]` ever changes, the turbo logic breaks.
#[test]
fn forwardmove_fast_equals_turbothreshold() {
    unsafe {
        // TURBOTHRESHOLD = 0x32 = 50 = forwardmove[1]
        assert_eq!(
            g_game::forwardmove[1],
            g_game::TURBOTHRESHOLD,
            "forwardmove[1] (MAXPLMOVE) should equal TURBOTHRESHOLD (0x32)"
        );
    }
}

// ---------------------------------------------------------------------------
// SLOWTURNTICS constant
// ---------------------------------------------------------------------------

/// `SLOWTURNTICS` is 6: the first 6 tics of a turn use `angleturn[2]`;
/// after that, the normal or fast speed is used.
#[test]
fn slowturntics_is_6() {
    assert_eq!(g_game::SLOWTURNTICS, 6);
}

// ---------------------------------------------------------------------------
// BODYQUESIZE constant
// ---------------------------------------------------------------------------

/// `BODYQUESIZE` is 32: the circular body-queue has 32 slots.
/// Player corpses cycle through this ring; if the constant changes,
/// corpse-disappearance timing changes.
#[test]
fn bodyquesize_is_32() {
    assert_eq!(g_game::BODYQUESIZE, 32);
}

// ---------------------------------------------------------------------------
// Game-state globals – default values set at program start
// ---------------------------------------------------------------------------

/// `vanilla_demo_limit = 1` by default: demos respect the vanilla size cap.
#[test]
fn vanilla_demo_limit_is_one() {
    unsafe {
        assert_eq!(g_game::vanilla_demo_limit, 1);
    }
}

/// `precache = true` by default: all graphics are preloaded at level start
/// unless `-noprecache` is passed on the command line.
#[test]
fn precache_is_true_by_default() {
    unsafe {
        assert_ne!(
            g_game::precache,
            0,
            "precache should be true (non-zero) by default"
        );
    }
}

// ---------------------------------------------------------------------------
// G_SetFastMonsters — ABI layout guards
//
// These tests cross-check every constant used by G_SetFastMonsters against the
// actual C compiler output.  If any value differs (wrong architecture, struct
// reorder, header change) the test fails and points directly at the mismatch.
// The compile-time `const _: ()` assertions in info.rs additionally prevent
// compilation on any target where the Rust struct layout diverges from the C ABI.
// ---------------------------------------------------------------------------

/// state_t size must match between C compiler and the Rust `State` repr.
#[test]
fn state_t_sizeof_matches_c() {
    use crate::doom::info::State;
    let rust_size = std::mem::size_of::<State>() as i32;
    let c_size = unsafe { doomgeneric_sys::room_test_get_state_t_sizeof() };
    assert_eq!(
        rust_size, c_size,
        "Rust State size ({rust_size}) != C state_t size ({c_size})"
    );
}

/// state_t::tics offset must match.
#[test]
fn state_t_tics_offset_matches_c() {
    use crate::doom::info::State;
    let rust_off = std::mem::offset_of!(State, tics) as i32;
    let c_off = unsafe { doomgeneric_sys::room_test_get_state_t_tics_offset() };
    assert_eq!(
        rust_off, c_off,
        "Rust State::tics offset ({rust_off}) != C state_t.tics offset ({c_off})"
    );
}

/// mobjinfo_t size must match between C compiler and the Rust `MobjInfo` repr.
#[test]
fn mobjinfo_t_sizeof_matches_c() {
    use crate::doom::info::MobjInfo;
    let rust_size = std::mem::size_of::<MobjInfo>() as i32;
    let c_size = unsafe { doomgeneric_sys::room_test_get_mobjinfo_t_sizeof() };
    assert_eq!(
        rust_size, c_size,
        "Rust MobjInfo size ({rust_size}) != C mobjinfo_t size ({c_size})"
    );
}

/// mobjinfo_t::speed offset must match.
#[test]
fn mobjinfo_t_speed_offset_matches_c() {
    use crate::doom::info::MobjInfo;
    let rust_off = std::mem::offset_of!(MobjInfo, speed) as i32;
    let c_off = unsafe { doomgeneric_sys::room_test_get_mobjinfo_t_speed_offset() };
    assert_eq!(
        rust_off, c_off,
        "Rust MobjInfo::speed offset ({rust_off}) != C mobjinfo_t.speed offset ({c_off})"
    );
}

/// S_SARG_RUN1 enum value must match C.
#[test]
fn s_sarg_run1_matches_c() {
    let rust_val = crate::doom::info::S_SARG_RUN1;
    let c_val = unsafe { doomgeneric_sys::room_test_get_s_sarg_run1() };
    assert_eq!(rust_val, c_val, "S_SARG_RUN1: Rust={rust_val} C={c_val}");
}

/// S_SARG_PAIN2 enum value must match C.
#[test]
fn s_sarg_pain2_matches_c() {
    let rust_val = crate::doom::info::S_SARG_PAIN2;
    let c_val = unsafe { doomgeneric_sys::room_test_get_s_sarg_pain2() };
    assert_eq!(rust_val, c_val, "S_SARG_PAIN2: Rust={rust_val} C={c_val}");
}

/// MT_BRUISERSHOT, MT_HEADSHOT, MT_TROOPSHOT enum values must match C.
#[test]
fn mt_fast_monster_types_match_c() {
    unsafe {
        let (rb, rh, rt) = (
            crate::doom::info::MT_BRUISERSHOT,
            crate::doom::info::MT_HEADSHOT,
            crate::doom::info::MT_TROOPSHOT,
        );
        let (cb, ch, ct) = (
            doomgeneric_sys::room_test_get_mt_bruisershot(),
            doomgeneric_sys::room_test_get_mt_headshot(),
            doomgeneric_sys::room_test_get_mt_troopshot(),
        );
        assert_eq!(rb, cb, "MT_BRUISERSHOT: Rust={rb} C={cb}");
        assert_eq!(rh, ch, "MT_HEADSHOT: Rust={rh} C={ch}");
        assert_eq!(rt, ct, "MT_TROOPSHOT: Rust={rt} C={ct}");
    }
}
