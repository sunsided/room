//! Tests for `d_main.c` — default of a startup setting.

#![allow(non_snake_case)]

use crate::doom::d_main;

// ---------------------------------------------------------------------------
// show_endoom — display ENDOOM lump on exit
// ---------------------------------------------------------------------------

/// `show_endoom = 1` by default: the ENDOOM lump is shown when the game exits.
/// The user can disable it via `-noendoom` or the config file.
#[test]
fn show_endoom_default_one() {
    unsafe {
        assert_eq!(
            d_main::show_endoom,
            1,
            "show_endoom should be 1 (enabled) by default"
        );
    }
}
