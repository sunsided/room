//! Teleportation action special.
//!
//! Rust port of `vendor/doomgeneric/p_telept.c`.  Handles the `EV_Teleport`
//! linedef special: locating the destination `MobjType::TeleportMan` marker, moving
//! the triggering thing to that position, and spawning teleport fog at both
//! the source and destination.

#![allow(non_upper_case_globals, non_snake_case, non_camel_case_types)]

use crate::doom::c_ffi::{line_t, mobj_t};
use std::ffi::c_void;
use std::os::raw::c_int;

use crate::doom::info::*;
use crate::doom::tables::ANGLETOFINESHIFT;

/// Doom version constant for the first Final Doom executable.
///
/// `EV_Teleport` uses this to preserve a known quirk: the original Final Doom
/// binary does not set `thing->z` to `floorz` after teleporting.
const EXE_FINAL: c_int = 7;

use crate::doom::doomstat::gameversion;
use crate::doom::p_map::P_TeleportMove;
use crate::doom::p_mobj::{P_MobjThinker, P_SpawnMobj};
use crate::doom::p_setup::{numsectors, sectors};
use crate::doom::p_tick::thinkercap;
use crate::doom::s_sound::S_StartSound;
use crate::doom::sounds::Sfx;
use crate::doom::tables::{finecosine, finesine};

/// Teleport `thing` across the linedef special `line` if all conditions are met.
///
/// Searches all sectors whose tag matches `line->tag` for an `MobjType::TeleportMan`
/// marker.  When one is found:
///
/// 1. Calls `P_TeleportMove` to clip-move `thing` to the marker's position,
///    telefragging any blocking enemies.
/// 2. Sets `thing->z` to floor height (skipped for the first Final Doom
///    executable — `gameversion == EXE_FINAL` (7); see `doomstat.h`).
/// 3. Adjusts the player's `viewz` if `thing` is a player.
/// 4. Spawns `MobjType::TeleportFog` at both the source and destination, playing
///    `sfx_telept` at each.
/// 5. Sets `reactiontime = 18` to freeze player movement briefly.
/// 6. Zeros `thing`'s momentum and copies the marker's angle.
///
/// Returns `1` on a successful teleport, `0` if no suitable destination was
/// found or if `P_TeleportMove` failed.  Missiles (`MF_MISSILE`) and things
/// that hit the back of the line (`side == 1`) are rejected immediately.
///
/// Corresponds to `EV_Teleport` in `p_telept.c`.
///
/// # Safety
///
/// `line` and `thing` must be valid, non-null pointers for the duration of
/// the call.  The global arrays `sectors` and `thinkercap` must be initialised
/// (i.e. a level must be loaded).
#[no_mangle]
pub extern "C" fn EV_Teleport(line: *mut line_t, side: c_int, thing: *mut mobj_t) -> c_int {
    unsafe {
        // Don't teleport missiles
        if (*thing).flags & MF_MISSILE != 0 {
            return 0;
        }

        // Don't teleport if hit back of line
        if side == 1 {
            return 0;
        }

        let tag = (*line).tag;

        for i in 0..numsectors as usize {
            if (*sectors.add(i)).tag != tag {
                continue;
            }

            let mut thinker = thinkercap.next;
            while !std::ptr::eq(thinker, &raw const thinkercap) {
                // Not a mobj
                if (*thinker).function.acp1
                    != Some(core::mem::transmute::<
                        unsafe extern "C" fn(*mut mobj_t),
                        unsafe extern "C" fn(*mut c_void),
                    >(P_MobjThinker))
                {
                    thinker = (*thinker).next;
                    continue;
                }

                let m = thinker as *mut mobj_t;

                // Not a teleportman
                if (*m).type_ != MobjType::TeleportMan {
                    thinker = (*thinker).next;
                    continue;
                }

                let sector = (*(*m).subsector).sector;
                // Wrong sector
                if sector.offset_from(sectors) != i as isize {
                    thinker = (*thinker).next;
                    continue;
                }

                let oldx = (*thing).x;
                let oldy = (*thing).y;
                let oldz = (*thing).z;

                if P_TeleportMove(thing, (*m).x, (*m).y) == 0 {
                    return 0;
                }

                // Final Doom quirk: don't set z
                if gameversion != EXE_FINAL {
                    (*thing).z = (*thing).floorz;
                }

                if !(*thing).player.is_null() {
                    let player = (*thing).player;
                    (*player).viewz = (*thing).z + (*player).viewheight;
                }

                // Spawn teleport fog at source
                let fog = P_SpawnMobj(oldx, oldy, oldz, MobjType::TeleportFog);
                S_StartSound(fog as *mut c_void, Sfx::Telept as c_int);

                // Spawn teleport fog at destination
                let an = ((*m).angle >> ANGLETOFINESHIFT) as usize;
                let fog = P_SpawnMobj(
                    (*m).x + 20 * *finecosine.0.add(an),
                    (*m).y + 20 * finesine[an],
                    (*thing).z,
                    MobjType::TeleportFog,
                );
                S_StartSound(fog as *mut c_void, Sfx::Telept as c_int);

                // Don't move for a bit
                if !(*thing).player.is_null() {
                    (*thing).reactiontime = 18;
                }

                (*thing).angle = (*m).angle;
                (*thing).momx = 0;
                (*thing).momy = 0;
                (*thing).momz = 0;
                return 1;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doom::c_ffi::{sector_t, subsector_t};

    #[test]
    fn mobj_t_size_is_224() {
        assert_eq!(std::mem::size_of::<mobj_t>(), 224);
    }

    #[test]
    fn mobj_t_field_offsets() {
        assert_eq!(std::mem::offset_of!(mobj_t, thinker), 0);
        assert_eq!(std::mem::offset_of!(mobj_t, x), 24);
        assert_eq!(std::mem::offset_of!(mobj_t, subsector), 88);
        assert_eq!(std::mem::offset_of!(mobj_t, floorz), 96);
        assert_eq!(std::mem::offset_of!(mobj_t, type_), 128);
        assert_eq!(std::mem::offset_of!(mobj_t, flags), 160);
        assert_eq!(std::mem::offset_of!(mobj_t, player), 192);
        assert_eq!(std::mem::offset_of!(mobj_t, reactiontime), 184);
        assert_eq!(std::mem::offset_of!(mobj_t, tracer), 216);
    }

    #[test]
    fn subsector_t_size() {
        assert_eq!(std::mem::size_of::<subsector_t>(), 16);
    }

    #[test]
    fn sector_t_layout() {
        assert_eq!(std::mem::size_of::<sector_t>(), 128);
        assert_eq!(std::mem::offset_of!(sector_t, floorheight), 0);
        assert_eq!(std::mem::offset_of!(sector_t, ceilingheight), 4);
        assert_eq!(std::mem::offset_of!(sector_t, floorpic), 8);
        assert_eq!(std::mem::offset_of!(sector_t, ceilingpic), 10);
        assert_eq!(std::mem::offset_of!(sector_t, lightlevel), 12);
        assert_eq!(std::mem::offset_of!(sector_t, special), 14);
        assert_eq!(std::mem::offset_of!(sector_t, tag), 16);
        assert_eq!(std::mem::offset_of!(sector_t, soundtraversed), 20);
        assert_eq!(std::mem::offset_of!(sector_t, soundtarget), 24);
        assert_eq!(std::mem::offset_of!(sector_t, blockbox), 32);
        assert_eq!(std::mem::offset_of!(sector_t, soundorg), 48);
        assert_eq!(std::mem::offset_of!(sector_t, validcount), 88);
        assert_eq!(std::mem::offset_of!(sector_t, thinglist), 96);
        assert_eq!(std::mem::offset_of!(sector_t, specialdata), 104);
        assert_eq!(std::mem::offset_of!(sector_t, linecount), 112);
        assert_eq!(std::mem::offset_of!(sector_t, lines), 120);
    }
}
