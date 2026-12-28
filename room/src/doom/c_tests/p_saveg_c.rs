//! Tests for `p_saveg.c` — save-game serialization constants and globals.
//!
//! `p_saveg.c` serializes and deserializes the full game state to/from a save
//! file.  The `SAVEGAME_EOF` sentinel byte and `VERSIONSIZE` string length are
//! embedded in every save file on disk; changing them would break save
//! compatibility.
//!
//! These tests verify:
//!   * `SAVEGAME_EOF` and `VERSIONSIZE` constant values

#![allow(non_snake_case)]

use crate::doom::c_ffi;

// ---------------------------------------------------------------------------
// SAVEGAME_EOF constant
// ---------------------------------------------------------------------------

/// `SAVEGAME_EOF = 0x1d` is the end-of-file marker byte appended to every
/// save game.  `P_ReadSaveGameEOF` checks for this exact byte; any change
/// would silently corrupt all existing save files.
#[test]
fn savegame_eof_is_0x1d() {
    assert_eq!(c_ffi::SAVEGAME_EOF, 0x1d);
    assert_eq!(c_ffi::SAVEGAME_EOF, 29);
}

// ---------------------------------------------------------------------------
// VERSIONSIZE constant
// ---------------------------------------------------------------------------

/// `VERSIONSIZE = 16` bytes: the version string embedded at the start of
/// every save-game header.  Changing it would break save-file parsing.
#[test]
fn versionsize_is_16() {
    assert_eq!(c_ffi::VERSIONSIZE, 16);
}

/// `VERSIONSIZE` is a power of two, which is typical for fixed-length strings.
#[test]
fn versionsize_is_power_of_two() {
    let n = c_ffi::VERSIONSIZE;
    assert!(
        n > 0 && (n & (n - 1)) == 0,
        "VERSIONSIZE={n} should be a power of two"
    );
}
