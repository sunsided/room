//! Rust port of vendor/doomgeneric/w_main.c.
//!
//! Common command-line WAD loader. Scans `argv` for `-file <wad>...` and
//! adds each matching WAD to the lump directory via `W_AddFile`. The C
//! original also handled `-merge`, `-nwtmerge`, `-af`, `-as` and `-aa`
//! under `#ifdef FEATURE_WAD_MERGE`, but doomgeneric `#undef`s that
//! feature in `doomfeatures.h`, so the Rust port only ports the `-file`
//! path. Returns whether any additional WAD was loaded (the "homebrew
//! levels" / modified-game flag).

#![allow(non_upper_case_globals, non_snake_case)]

use libc::printf;

use crate::types::Boolean;

use crate::doom::d_iwad::D_TryFindWADByName;
use crate::doom::m_argv::args_after;
use crate::doom::w_wad::W_AddFile;

/// Parse `-file <wad>...` from the command line and append each WAD to the
/// lump directory.
///
/// Takes the arguments after `-file` up to the next flag and feeds each through `D_TryFindWADByName` and `W_AddFile`. Logs
/// `" adding <filename>\n"` via `printf` for each WAD loaded.
///
/// Returns `Boolean::TRUE` if at least one WAD was added (the original
/// "homebrew levels" / `modifiedgame` flag, used downstream to disable
/// network play and demo recording), otherwise `Boolean::FALSE`.
///
/// Called from `D_DoomMain` during startup. Unlike the C original this
/// port does not implement the `FEATURE_WAD_MERGE` parameters
/// (`-merge`, `-nwtmerge`, `-af`, `-as`, `-aa`) because doomgeneric
/// `#undef`s that feature.
#[no_mangle]
pub extern "C" fn W_ParseCommandLine() -> Boolean {
    let mut modifiedgame: Boolean = Boolean::FALSE;

    unsafe {
        if let Some(args) = args_after("-file", 1) {
            modifiedgame = Boolean::TRUE;
            for name in args.iter().take_while(|a| !a.to_bytes().starts_with(b"-")) {
                let filename = D_TryFindWADByName(name.as_ptr().cast_mut());
                printf(c" adding %s\n".as_ptr(), filename);
                W_AddFile(filename);
            }
        }
    }

    modifiedgame
}
