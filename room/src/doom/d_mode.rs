//! Rust port of vendor/doomgeneric/d_mode.c.
//!
//! Game mode and mission validation helpers used throughout the engine to
//! determine what content is available, which maps are valid, and which
//! executable version to emulate.
//!
//! The three central concepts are:
//!
//! * **`GameMission_t`** - which game is being played (Doom 1, Doom 2, Heretic,
//!   Hexen, Strife, or a commercial expansion pack).
//! * **`GameMode_t`** - the release tier of the IWAD (shareware, registered,
//!   commercial, or retail/ultimate).
//! * **`GameVersion_t`** - which engine executable version is being emulated,
//!   used primarily for demo compatibility.
//!
//! [`Skill`] is here too.

#![allow(non_snake_case, non_upper_case_globals)]

use std::ffi::{c_char, c_int};

use crate::types::{c_enum, Boolean};

c_enum! {
    /// Which game is played (`GameMission_t` in `d_mode.h`).
    pub enum GameMission {
        /// Doom / Ultimate Doom (IWAD: `doom.wad`, `doom1.wad`, or `doomu.wad`).
        Doom,
        /// Doom II: Hell on Earth (IWAD: `doom2.wad`).
        Doom2,
        /// Final Doom: TNT Evilution (IWAD: `tnt.wad`).
        PackTnt,
        /// Final Doom: The Plutonia Experiment (IWAD: `plutonia.wad`).
        PackPlut,
        /// Chex Quest (shareware Doom mod; IWAD: `chex.wad`).
        ///
        /// Uses episode-based
        /// map layout like Doom 1 rather than the `MAPxx` layout of Doom 2.
        PackChex,
        /// Hacx: Twitch 'n Kill (Doom 2 mod; IWAD: `hacx.wad`).
        PackHacx,
        /// Heretic: Shadow of the Serpent Riders (IWAD: `heretic.wad`).
        Heretic,
        /// Hexen: Beyond Heretic (IWAD: `hexen.wad`).
        Hexen,
        /// Strife: Quest for the Sigil (IWAD: `strife1.wad`).
        Strife,
        /// No game mission; used as a sentinel / unset value.
        Unknown,
    }
}

c_enum! {
    /// Which edition of the game is played (`GameMode_t` in `d_mode.h`).
    pub enum GameMode {
        /// Shareware release of Doom or Heretic (one episode, freely distributable).
        Shareware,
        /// Registered (three-episode) release of Doom or Heretic.
        Registered,
        /// Commercial (MAPxx-based) release: Doom II, Final Doom, Hexen, Strife, etc.
        Commercial,
        /// Retail / Ultimate Doom (four-episode release, `doom.wad`).
        Retail,
        /// Unknown or undetected game mode (IWAD not yet loaded or not recognised).
        Indetermined,
    }
}

c_enum! {
    /// The original program version to imitate, mostly for demos
    /// (`GameVersion_t` in `d_mode.h`). Later versions are greater.
    pub enum GameVersion {
        /// Doom v1.2: earliest shareware and registered release.
        Doom12,
        /// Doom v1.666: first release compatible with all three edition types.
        Doom1666,
        /// Doom v1.7 / v1.7a.
        Doom17,
        /// Doom v1.8.
        Doom18,
        /// Doom v1.9: the most widely distributed version; default emulation target.
        Doom19,
        /// Hacx standalone executable (based on Doom 1.9).
        Hacx,
        /// Ultimate Doom (retail four-episode) executable.
        Ultimate,
        /// Final Doom executable (v1.9 variant used by `tnt.wad` and `plutonia.wad`).
        Final,
        /// Alternate Final Doom executable (second `final.exe` binary).
        Final2,
        /// Chex Quest executable (derived from the Final Doom binary).
        Chex,
        /// Heretic v1.3 executable.
        Heretic13,
        /// Hexen v1.1 executable.
        Hexen11,
        /// Strife v1.2 executable.
        Strife12,
        /// Strife v1.31 executable.
        Strife131,
    }
}

c_enum! {
    /// Skill levels (`skill_t` in `d_mode.h`).
    ///
    /// `sk_noitems` (-1) is `None` in an `Option<Skill>`: no monsters or items.
    pub enum Skill {
        /// Skill 0 — "I'm Too Young to Die" / baby mode. Damage is halved.
        Baby,
        /// Skill level index for Easy (Hey Not Too Rough) difficulty; mirrors `Skill::Easy` from `doomdef.h`.
        Easy,
        /// Skill level: "Hurt Me Plenty" (medium).
        Medium,
        /// Skill level: "Ultra-Violence" (hard).
        Hard,
        /// Skill level index for Nightmare difficulty; mirrors `Skill::Nightmare` from `doomdef.h`.
        Nightmare,
    }
}

impl GameMission {
    /// The game that a mission belongs to: Chex Quest is based on Doom, and
    /// Hacx on Doom II.
    pub fn logical(self) -> Self {
        match self {
            Self::PackChex => Self::Doom,
            Self::PackHacx => Self::Doom2,
            mission => mission,
        }
    }
}

impl Skill {
    /// The skill with this number, counted from 0.
    ///
    /// Larger numbers give the highest skill, as in the C code. Every negative
    /// number means "no monsters or items", not only the -1 of `sk_noitems`.
    pub fn from_number(number: c_int) -> Option<Self> {
        let index = usize::try_from(number).ok()?;
        Self::from_index(index.min(Self::Nightmare as usize))
    }
}

/// A single valid (mission, mode) combination with its episode and map bounds.
///
/// Each entry in [`VALID_MODES`] records the maximum episode and maximum map
/// number accessible in that combination. [`D_ValidEpisodeMap`] uses these
/// bounds for range-checking. Corresponds to the anonymous struct inside the
/// `valid_modes[]` array in `d_mode.c`.
struct ValidMode {
    /// `GameMission_t` constant for this entry.
    mission: GameMission,
    /// `GameMode_t` constant for this entry.
    mode: GameMode,
    /// Maximum valid episode number (inclusive).
    episode: c_int,
    /// Maximum valid map number within any episode (inclusive).
    map: c_int,
}

/// Table of all valid (mission, mode) combinations and their map bounds.
///
/// Iterated by [`D_ValidGameMode`], [`D_ValidEpisodeMap`], and
/// [`D_GetNumEpisodes`]. Entries are ordered as in the C `valid_modes[]` array
/// in `d_mode.c`. There is no entry for unknown / indetermined combinations;
/// those return false from the validation functions.
static VALID_MODES: [ValidMode; 13] = [
    ValidMode {
        mission: GameMission::PackChex,
        mode: GameMode::Shareware,
        episode: 1,
        map: 5,
    },
    ValidMode {
        mission: GameMission::Doom,
        mode: GameMode::Shareware,
        episode: 1,
        map: 9,
    },
    ValidMode {
        mission: GameMission::Doom,
        mode: GameMode::Registered,
        episode: 3,
        map: 9,
    },
    ValidMode {
        mission: GameMission::Doom,
        mode: GameMode::Retail,
        episode: 4,
        map: 9,
    },
    ValidMode {
        mission: GameMission::Doom2,
        mode: GameMode::Commercial,
        episode: 1,
        map: 32,
    },
    ValidMode {
        mission: GameMission::PackTnt,
        mode: GameMode::Commercial,
        episode: 1,
        map: 32,
    },
    ValidMode {
        mission: GameMission::PackPlut,
        mode: GameMode::Commercial,
        episode: 1,
        map: 32,
    },
    ValidMode {
        mission: GameMission::PackHacx,
        mode: GameMode::Commercial,
        episode: 1,
        map: 32,
    },
    ValidMode {
        mission: GameMission::Heretic,
        mode: GameMode::Shareware,
        episode: 1,
        map: 9,
    },
    ValidMode {
        mission: GameMission::Heretic,
        mode: GameMode::Registered,
        episode: 3,
        map: 9,
    },
    ValidMode {
        mission: GameMission::Heretic,
        mode: GameMode::Retail,
        episode: 5,
        map: 9,
    },
    ValidMode {
        mission: GameMission::Hexen,
        mode: GameMode::Commercial,
        episode: 1,
        map: 60,
    },
    ValidMode {
        mission: GameMission::Strife,
        mode: GameMode::Commercial,
        episode: 1,
        map: 34,
    },
];

/// A single valid (mission, version) pair for game-version checking.
///
/// Each entry in [`VALID_VERSIONS`] asserts that a given `GameVersion_t` is
/// legal for a given `GameMission_t`. Corresponds to the anonymous struct
/// inside `valid_versions[]` in `d_mode.c`.
struct ValidVersion {
    /// `GameMission_t` constant for this entry.
    mission: GameMission,
    /// `GameVersion_t` constant for this entry.
    version: GameVersion,
}

/// Table of valid (mission, version) pairs.
///
/// Iterated by [`D_ValidGameVersion`]. Doom-family variants (`GameMission::Doom2`,
/// `GameMission::PackPlut`, `GameMission::PackTnt`, `GameMission::PackHacx`, `GameMission::PackChex`) are normalised to
/// `GameMission::Doom` before the lookup, so only `GameMission::Doom` entries need to appear here for
/// those games. Corresponds to `valid_versions[]` in `d_mode.c`.
static VALID_VERSIONS: [ValidVersion; 10] = [
    ValidVersion {
        mission: GameMission::Doom,
        version: GameVersion::Doom19,
    },
    ValidVersion {
        mission: GameMission::Doom,
        version: GameVersion::Hacx,
    },
    ValidVersion {
        mission: GameMission::Doom,
        version: GameVersion::Ultimate,
    },
    ValidVersion {
        mission: GameMission::Doom,
        version: GameVersion::Final,
    },
    ValidVersion {
        mission: GameMission::Doom,
        version: GameVersion::Final2,
    },
    ValidVersion {
        mission: GameMission::Doom,
        version: GameVersion::Chex,
    },
    ValidVersion {
        mission: GameMission::Heretic,
        version: GameVersion::Heretic13,
    },
    ValidVersion {
        mission: GameMission::Hexen,
        version: GameVersion::Hexen11,
    },
    ValidVersion {
        mission: GameMission::Strife,
        version: GameVersion::Strife12,
    },
    ValidVersion {
        mission: GameMission::Strife,
        version: GameVersion::Strife131,
    },
];

/// Return `TRUE` if `(mission, mode)` is a recognised game configuration.
///
/// Scans `VALID_MODES` for a matching entry. Used to validate a
/// game-mode/mission pair received over the network before accepting it.
/// Returns `FALSE` for unrecognised combinations (e.g., `GameMission::Doom2` + `GameMode::Shareware`).
///
/// Exported as `#[no_mangle]` for C callers. Corresponds to `D_ValidGameMode` in `d_mode.c`.
#[no_mangle]
pub extern "C" fn D_ValidGameMode(mission: GameMission, mode: GameMode) -> Boolean {
    for vm in &VALID_MODES {
        if vm.mission == mission && vm.mode == mode {
            return Boolean::TRUE;
        }
    }
    Boolean::FALSE
}

/// Return `TRUE` if `episode`/`map` is reachable in the given `(mission, mode)`.
///
/// Checks that `episode` and `map` are both at least 1 and do not exceed the
/// bounds recorded in `VALID_MODES`. Two Heretic-specific secret episodes are
/// handled as special cases before the table lookup:
///
/// * Heretic retail, episode 6: only maps 1-3 are valid (the secret episode).
/// * Heretic registered, episode 4: only map 1 is valid.
///
/// Returns `FALSE` for unknown mission/mode combinations.
///
/// Exported as `#[no_mangle]` for C callers. Corresponds to `D_ValidEpisodeMap` in `d_mode.c`.
#[no_mangle]
pub extern "C" fn D_ValidEpisodeMap(
    mission: GameMission,
    mode: GameMode,
    episode: c_int,
    map: c_int,
) -> Boolean {
    // Hacks for Heretic secret episodes
    if mission == GameMission::Heretic {
        if mode == GameMode::Retail && episode == 6 {
            return Boolean::from((1..=3).contains(&map));
        } else if mode == GameMode::Registered && episode == 4 {
            return Boolean::from(map == 1);
        }
    }

    for vm in &VALID_MODES {
        if mission == vm.mission && mode == vm.mode {
            return Boolean::from(
                episode >= 1 && episode <= vm.episode && map >= 1 && map <= vm.map,
            );
        }
    }

    Boolean::FALSE
}

/// Return the number of valid episodes for the given `(mission, mode)`.
///
/// Increments an episode counter starting at 1, calling [`D_ValidEpisodeMap`]
/// with map 1 until it returns false, then returns the last valid episode
/// number. Commercial games (Doom 2, Hexen, Strife) have only episode 1.
/// Returns 0 for unknown combinations.
///
/// Exported as `#[no_mangle]` for C callers. Corresponds to `D_GetNumEpisodes` in `d_mode.c`.
#[no_mangle]
pub extern "C" fn D_GetNumEpisodes(mission: GameMission, mode: GameMode) -> c_int {
    let mut episode = 1;
    while D_ValidEpisodeMap(mission, mode, episode, 1).is_truthy() {
        episode += 1;
    }
    episode - 1
}

/// Return `TRUE` if `version` is a valid executable version for `mission`.
///
/// All Doom-family variants (`GameMission::Doom2`, `GameMission::PackPlut`, `GameMission::PackTnt`, `GameMission::PackHacx`,
/// `GameMission::PackChex`) are normalised to `GameMission::Doom` before the lookup because they share
/// the same set of valid executable versions. Returns `FALSE` for unknown
/// combinations.
///
/// Exported as `#[no_mangle]` for C callers. Corresponds to `D_ValidGameVersion` in `d_mode.c`.
#[no_mangle]
pub extern "C" fn D_ValidGameVersion(mission: GameMission, version: GameVersion) -> Boolean {
    let mission = if mission == GameMission::Doom2
        || mission == GameMission::PackPlut
        || mission == GameMission::PackTnt
        || mission == GameMission::PackHacx
        || mission == GameMission::PackChex
    {
        GameMission::Doom
    } else {
        mission
    };

    for vv in &VALID_VERSIONS {
        if vv.mission == mission && vv.version == version {
            return Boolean::TRUE;
        }
    }

    Boolean::FALSE
}

/// Return `TRUE` if `mission` uses `ExMy` episode-map naming rather than `MAPxx`.
///
/// `GameMission::Doom`, `GameMission::Heretic`, and `GameMission::PackChex` use the `ExMy` format (e.g., `E1M1`).
/// All other missions use `MAPxx` (e.g., `MAP01`). This distinction drives
/// level-name formatting and warp/cheat parsing throughout the engine.
///
/// Exported as `#[no_mangle]` for C callers. Corresponds to `D_IsEpisodeMap` in `d_mode.c`.
#[no_mangle]
pub extern "C" fn D_IsEpisodeMap(mission: GameMission) -> Boolean {
    match mission {
        GameMission::Doom | GameMission::Heretic | GameMission::PackChex => Boolean::TRUE,
        _ => Boolean::FALSE,
    }
}

/// Return a NUL-terminated C string naming the given mission.
///
/// Returns one of `"doom"`, `"doom2"`, `"tnt"`, `"plutonia"`, `"hacx"`,
/// `"chex"`, `"heretic"`, `"hexen"`, `"strife"`, or `"none"` for unrecognised
/// values. The returned pointer refers to a static string literal embedded in
/// the binary and must not be freed or written through.
///
/// The return type is `*mut c_char` to match the C signature, but the memory
/// is read-only; writing to it is undefined behaviour, as it would be in the C
/// original.
///
/// Exported as `#[no_mangle]`; called from `w_wad.c` during WAD loading.
/// Corresponds to `D_GameMissionString` in `d_mode.c`.
#[no_mangle]
pub extern "C" fn D_GameMissionString(mission: GameMission) -> *mut c_char {
    match mission {
        GameMission::Doom => c"doom".as_ptr().cast_mut(),
        GameMission::Doom2 => c"doom2".as_ptr().cast_mut(),
        GameMission::PackTnt => c"tnt".as_ptr().cast_mut(),
        GameMission::PackPlut => c"plutonia".as_ptr().cast_mut(),
        GameMission::PackHacx => c"hacx".as_ptr().cast_mut(),
        GameMission::PackChex => c"chex".as_ptr().cast_mut(),
        GameMission::Heretic => c"heretic".as_ptr().cast_mut(),
        GameMission::Hexen => c"hexen".as_ptr().cast_mut(),
        GameMission::Strife => c"strife".as_ptr().cast_mut(),
        _ => c"none".as_ptr().cast_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Boolean;
    use std::ffi::CStr;

    /// Verifies that `GameMission::Doom` shareware is a valid game mode combination.
    #[test]
    fn valid_game_mode_doom_shareware() {
        assert_eq!(
            D_ValidGameMode(GameMission::Doom, GameMode::Shareware),
            Boolean::TRUE
        );
    }

    /// Verifies that `GameMission::Doom2` shareware is not a valid game mode combination.
    #[test]
    fn valid_game_mode_doom2_shareware_invalid() {
        assert_eq!(
            D_ValidGameMode(GameMission::Doom2, GameMode::Shareware),
            Boolean::FALSE
        );
    }

    /// Verifies that Doom retail has exactly 4 episodes.
    #[test]
    fn get_num_episodes_doom_retail() {
        assert_eq!(D_GetNumEpisodes(GameMission::Doom, GameMode::Retail), 4);
    }

    /// Verifies that `GameMission::Doom2` does not use the episode-map (`ExMy`) naming scheme.
    #[test]
    fn is_episode_map_doom2_false() {
        assert_eq!(D_IsEpisodeMap(GameMission::Doom2), Boolean::FALSE);
    }

    /// Verifies that `GameMission::Doom` uses the episode-map (`ExMy`) naming scheme.
    #[test]
    fn is_episode_map_doom_true() {
        assert_eq!(D_IsEpisodeMap(GameMission::Doom), Boolean::TRUE);
    }

    /// Verifies that `D_GameMissionString` returns `"heretic"` for the Heretic mission.
    #[test]
    fn game_mission_string_heretic() {
        let ptr = D_GameMissionString(GameMission::Heretic);
        let s = unsafe { CStr::from_ptr(ptr) };
        assert_eq!(s.to_str().unwrap(), "heretic");
    }

    /// Verifies that `GameVersion::Final2` is a valid game version for the `GameMission::Doom` mission.
    #[test]
    fn valid_game_version_doom_final2() {
        assert_eq!(
            D_ValidGameVersion(GameMission::Doom, GameVersion::Final2),
            Boolean::TRUE
        );
    }

    /// Verifies that `GameMission::Doom2` is normalised to `GameMission::Doom` when checking game versions.
    #[test]
    fn valid_game_version_doom2_mapped_to_doom() {
        assert_eq!(
            D_ValidGameVersion(GameMission::Doom2, GameVersion::Final2),
            Boolean::TRUE
        );
    }

    /// Verifies that episode 4 map 9 is valid for Doom retail.
    #[test]
    fn valid_episode_map_doom_retail_ep4_map9() {
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom, GameMode::Retail, 4, 9),
            Boolean::TRUE
        );
    }

    /// Verifies that episode 5 is out of bounds for Doom retail (max is 4).
    #[test]
    fn valid_episode_map_doom_retail_ep5_map1_invalid() {
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom, GameMode::Retail, 5, 1),
            Boolean::FALSE
        );
    }

    /// Heretic retail secret episode 6 allows maps 1-3 only.
    #[test]
    fn valid_episode_map_heretic_retail_ep6_maps_1_to_3() {
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Retail, 6, 1),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Retail, 6, 2),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Retail, 6, 3),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Retail, 6, 4),
            Boolean::FALSE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Retail, 6, 0),
            Boolean::FALSE
        );
    }

    /// Heretic registered secret episode 4 allows only map 1.
    #[test]
    fn valid_episode_map_heretic_registered_ep4_map1_only() {
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Registered, 4, 1),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Registered, 4, 2),
            Boolean::FALSE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Heretic, GameMode::Registered, 4, 0),
            Boolean::FALSE
        );
    }

    /// Doom 2 only has episode 1; requesting episode 2 should fail.
    #[test]
    fn valid_episode_map_doom2_ep2_invalid() {
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom2, GameMode::Commercial, 2, 1),
            Boolean::FALSE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom2, GameMode::Commercial, 1, 1),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom2, GameMode::Commercial, 1, 32),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom2, GameMode::Commercial, 1, 33),
            Boolean::FALSE
        );
    }

    /// Map 0 is always invalid.
    #[test]
    fn valid_episode_map_map_zero_invalid() {
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom, GameMode::Retail, 1, 0),
            Boolean::FALSE
        );
        assert_eq!(
            D_ValidEpisodeMap(GameMission::Doom2, GameMode::Commercial, 1, 0),
            Boolean::FALSE
        );
    }

    /// D_GetNumEpisodes for doom shareware has 1 episode.
    #[test]
    fn get_num_episodes_doom_shareware() {
        assert_eq!(D_GetNumEpisodes(GameMission::Doom, GameMode::Shareware), 1);
    }

    /// D_GetNumEpisodes for doom2 (commercial) returns 1.
    #[test]
    fn get_num_episodes_doom2() {
        assert_eq!(
            D_GetNumEpisodes(GameMission::Doom2, GameMode::Commercial),
            1
        );
    }

    /// D_GetNumEpisodes for doom registered returns 3.
    #[test]
    fn get_num_episodes_doom_registered() {
        assert_eq!(D_GetNumEpisodes(GameMission::Doom, GameMode::Registered), 3);
    }

    /// D_IsEpisodeMap is true for Chex Quest (chex.wad is episode-based).
    #[test]
    fn is_episode_map_pack_chex_true() {
        assert_eq!(D_IsEpisodeMap(GameMission::PackChex), Boolean::TRUE);
    }

    /// TNT and Plutonia are commercial (MAP01–MAP32), not episode-based.
    #[test]
    fn is_episode_map_pack_tnt_false() {
        assert_eq!(D_IsEpisodeMap(GameMission::PackTnt), Boolean::FALSE);
        assert_eq!(D_IsEpisodeMap(GameMission::PackPlut), Boolean::FALSE);
    }

    /// D_ValidGameMode: all expected valid combinations succeed.
    #[test]
    fn valid_game_mode_all_missions() {
        assert_eq!(
            D_ValidGameMode(GameMission::Doom, GameMode::Retail),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidGameMode(GameMission::Doom, GameMode::Registered),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidGameMode(GameMission::Doom2, GameMode::Commercial),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidGameMode(GameMission::Heretic, GameMode::Shareware),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidGameMode(GameMission::Hexen, GameMode::Commercial),
            Boolean::TRUE
        );
        assert_eq!(
            D_ValidGameMode(GameMission::Strife, GameMode::Commercial),
            Boolean::TRUE
        );
    }

    /// D_ValidGameVersion: doom2 maps to doom for version checks.
    #[test]
    fn valid_game_version_all_doom_variants_map_to_doom() {
        for mission in [
            GameMission::Doom2,
            GameMission::PackPlut,
            GameMission::PackTnt,
            GameMission::PackHacx,
            GameMission::PackChex,
        ] {
            assert_eq!(
                D_ValidGameVersion(mission, GameVersion::Doom19),
                Boolean::TRUE,
                "{mission:?} should accept Doom 1.9"
            );
        }
    }

    /// The C code uses the highest skill for larger numbers.
    #[test]
    fn skill_from_number() {
        assert_eq!(Skill::from_number(-1), None);
        assert_eq!(Skill::from_number(-5), None);
        assert_eq!(Skill::from_number(0), Some(Skill::Baby));
        assert_eq!(Skill::from_number(4), Some(Skill::Nightmare));
        assert_eq!(Skill::from_number(9), Some(Skill::Nightmare));
    }

    /// D_GameMissionString returns the right string for every known mission.
    #[test]
    fn game_mission_string_all_missions() {
        use std::ffi::CStr;
        let cases: &[(GameMission, &str)] = &[
            (GameMission::Doom, "doom"),
            (GameMission::Doom2, "doom2"),
            (GameMission::PackTnt, "tnt"),
            (GameMission::PackPlut, "plutonia"),
            (GameMission::PackHacx, "hacx"),
            (GameMission::PackChex, "chex"),
            (GameMission::Heretic, "heretic"),
            (GameMission::Hexen, "hexen"),
            (GameMission::Strife, "strife"),
            (GameMission::Unknown, "none"),
        ];
        for (mission, expected) in cases {
            let ptr = D_GameMissionString(*mission);
            let s = unsafe { CStr::from_ptr(ptr) };
            assert_eq!(s.to_str().unwrap(), *expected, "{mission:?}");
        }
    }
}
