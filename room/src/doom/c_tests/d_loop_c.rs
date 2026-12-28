//! Tests for `d_loop.c` — the main game loop.
//!
//! `BACKUPTICS` is the size of the ring buffer for tic commands.

#![allow(non_snake_case)]

use crate::doom::d_loop;

// ---------------------------------------------------------------------------
// BACKUPTICS constant
// ---------------------------------------------------------------------------

/// `BACKUPTICS = 128`: the tic-command ring buffer holds 128 slots.
/// Increasing this would change memory layout for the tic-command arrays.
#[test]
fn backuptics_is_128() {
    assert_eq!(d_loop::BACKUPTICS, 128);
}

/// BACKUPTICS is a power of two, enabling efficient modular indexing.
#[test]
fn backuptics_is_power_of_two() {
    let n = d_loop::BACKUPTICS;
    assert!(
        n > 0 && (n & (n - 1)) == 0,
        "BACKUPTICS={n} should be a power of two"
    );
}
