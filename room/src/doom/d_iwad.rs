//! Rust port of vendor/doomgeneric/d_iwad.c.
//!
//! Finds the IWAD (the main game data file, e.g. `doom.wad`) and tells which
//! game it belongs to.
//!
//! As in doomgeneric, only the current directory is searched. The
//! `DOOMWADDIR`/`DOOMWADPATH` variables and the system-wide directories of
//! Chocolate Doom are not supported.

#![allow(non_upper_case_globals, non_camel_case_types)]

use crate::doom::d_mode::GameMission;
use std::ffi::CStr;

use crate::doom::m_argv::arg_value;
use crate::i_error;

/// A known IWAD file. Corresponds to `iwad_t` in `d_iwad.h`.
struct iwad_t {
    /// File name of the IWAD.
    name: &'static CStr,
    /// The game it belongs to; one of the `d_mode` mission constants.
    mission: GameMission,
    /// Name of the game for messages.
    description: &'static str,
}

/// All known IWAD files. When several are present, the first one is used.
/// Mirrors `iwads[]` in `d_iwad.c`.
static IWADS: [iwad_t; 14] = [
    iwad_t {
        name: c"doom2.wad",
        mission: GameMission::Doom2,
        description: "Doom II",
    },
    iwad_t {
        name: c"plutonia.wad",
        mission: GameMission::PackPlut,
        description: "Final Doom: Plutonia Experiment",
    },
    iwad_t {
        name: c"tnt.wad",
        mission: GameMission::PackTnt,
        description: "Final Doom: TNT: Evilution",
    },
    iwad_t {
        name: c"doom.wad",
        mission: GameMission::Doom,
        description: "Doom",
    },
    iwad_t {
        name: c"doom1.wad",
        mission: GameMission::Doom,
        description: "Doom Shareware",
    },
    iwad_t {
        name: c"chex.wad",
        mission: GameMission::PackChex,
        description: "Chex Quest",
    },
    iwad_t {
        name: c"hacx.wad",
        mission: GameMission::PackHacx,
        description: "Hacx",
    },
    iwad_t {
        name: c"freedm.wad",
        mission: GameMission::Doom2,
        description: "FreeDM",
    },
    iwad_t {
        name: c"freedoom2.wad",
        mission: GameMission::Doom2,
        description: "Freedoom: Phase 2",
    },
    iwad_t {
        name: c"freedoom1.wad",
        mission: GameMission::Doom,
        description: "Freedoom: Phase 1",
    },
    iwad_t {
        name: c"heretic.wad",
        mission: GameMission::Heretic,
        description: "Heretic",
    },
    iwad_t {
        name: c"heretic1.wad",
        mission: GameMission::Heretic,
        description: "Heretic Shareware",
    },
    iwad_t {
        name: c"hexen.wad",
        mission: GameMission::Hexen,
        description: "Hexen",
    },
    iwad_t {
        name: c"strife1.wad",
        mission: GameMission::Strife,
        description: "Strife",
    },
];

/// Whether this engine can run the game `mission`. Corresponds to
/// `IWAD_MASK_DOOM` in `d_iwad.h`.
fn is_doom(mission: GameMission) -> bool {
    matches!(
        mission,
        GameMission::Doom
            | GameMission::Doom2
            | GameMission::PackTnt
            | GameMission::PackPlut
            | GameMission::PackChex
            | GameMission::PackHacx
    )
}

/// The Doom game whose IWAD has the file name of `path`, ignoring case, or
/// `GameMission::Unknown`. Corresponds to `IdentifyIWADByName` in `d_iwad.c`.
fn identify_iwad(path: &CStr) -> GameMission {
    let path = path.to_bytes();
    let name = path.rsplit(|&b| b == b'/').next().unwrap_or(path);
    IWADS
        .iter()
        .find(|iwad| is_doom(iwad.mission) && iwad.name.to_bytes().eq_ignore_ascii_case(name))
        .map_or(GameMission::Unknown, |iwad| iwad.mission)
}

/// Whether the file `path` exists and can be read.
fn exists(path: &CStr) -> bool {
    std::fs::File::open(&*path.to_string_lossy()).is_ok()
}

/// Finds the IWAD to play and returns its path and game mission.
///
/// Uses the file given with `-iwad`, and stops with an error if that does not
/// exist. Otherwise takes the first known Doom IWAD in the current directory.
/// Corresponds to `D_FindIWAD` in `d_iwad.c`.
pub fn find_iwad() -> Option<(&'static CStr, GameMission)> {
    if let Some(path) = arg_value("-iwad") {
        if !exists(path) {
            i_error!("IWAD file '{}' not found!", path.to_string_lossy());
        }
        return Some((path, identify_iwad(path)));
    }

    println!("-iwad not specified, trying a few iwad names");
    IWADS
        .iter()
        .filter(|iwad| is_doom(iwad.mission))
        .find(|iwad| {
            println!("Trying IWAD file:{}", iwad.name.to_string_lossy());
            exists(iwad.name)
        })
        .map(|iwad| (iwad.name, iwad.mission))
}

/// Name of the save game directory for `mission`.
///
/// This is the first file name listed for the game, so `doom.wad` and
/// `doom1.wad` share their saves. Corresponds to `D_SaveGameIWADName` in
/// `d_iwad.c`.
pub fn save_game_iwad_name(mission: GameMission) -> &'static CStr {
    IWADS
        .iter()
        .find(|iwad| iwad.mission == mission)
        .map_or(c"unknown.wad", |iwad| iwad.name)
}

/// Name of the game `mission` for messages. Corresponds to
/// `D_SuggestGameName` in `d_iwad.c`.
pub fn game_name(mission: GameMission) -> &'static str {
    IWADS
        .iter()
        .find(|iwad| iwad.mission == mission)
        .map_or("Unknown game?", |iwad| iwad.description)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every Doom game is recognised by its file name, the others are not.
    #[test]
    fn doom_games_are_identified_by_name() {
        assert_eq!(identify_iwad(c"doom.wad"), GameMission::Doom);
        assert_eq!(identify_iwad(c"/games/doom1.wad"), GameMission::Doom);
        assert_eq!(identify_iwad(c"/games/DOOM2.WAD"), GameMission::Doom2);
        assert_eq!(identify_iwad(c"/games/tnt.wad"), GameMission::PackTnt);
        assert_eq!(identify_iwad(c"/games/plutonia.wad"), GameMission::PackPlut);
        assert_eq!(identify_iwad(c"/games/chex.wad"), GameMission::PackChex);
        assert_eq!(identify_iwad(c"/games/hacx.wad"), GameMission::PackHacx);
        assert_eq!(identify_iwad(c"/games/heretic.wad"), GameMission::Unknown);
    }

    /// Save directories must keep their names, or existing saves are lost.
    #[test]
    fn save_directories_keep_their_names() {
        assert_eq!(save_game_iwad_name(GameMission::Doom), c"doom.wad");
        assert_eq!(save_game_iwad_name(GameMission::Doom2), c"doom2.wad");
        assert_eq!(save_game_iwad_name(GameMission::Unknown), c"unknown.wad");
    }
}
