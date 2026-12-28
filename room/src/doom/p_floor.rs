//! Floor movement and staircase construction.
//!
//! Rust port of `vendor/doomgeneric/p_floor.c`. Provides `T_MovePlane` (shared
//! by ceiling, platform, and door code), `T_MoveFloor`, `EV_DoFloor`, and
//! `EV_BuildStairs`.

#![allow(non_upper_case_globals, non_snake_case, non_camel_case_types)]

use crate::doom::c_ffi::side_t;
use crate::types::c_enum;
use std::ffi::{c_int, c_void};
use std::os::raw::c_short;

use crate::doom::c_ffi::sector_t;
use crate::doom::m_fixed::{fixed_t, FRACUNIT};
use crate::doom::p_map::P_ChangeSector;
use crate::doom::p_setup::sectors;
use crate::doom::p_spec::{
    getSector, getSide, twoSided, P_FindHighestFloorSurrounding, P_FindLowestCeilingSurrounding,
    P_FindLowestFloorSurrounding, P_FindNextHighestFloor, P_FindSectorFromLineTag,
};
use crate::doom::p_tick::{leveltime, thinker_t, P_AddThinker, P_RemoveThinker};
use crate::doom::r_data::textureheight;
use crate::doom::s_sound::S_StartSound;
use crate::doom::sounds::Sfx;
use crate::doom::z_zone::{Z_Malloc, PU_LEVSPEC};

/// Movement speed for floors: 1 unit per tic in fixed-point (`FRACUNIT`).
pub const FLOORSPEED: fixed_t = FRACUNIT;

/// Convenience alias for `c_int::MAX`, used as an initial "infinity" in texture height searches.
const INT_MAX: c_int = c_int::MAX;

c_enum! {
    /// What [`T_MovePlane`] did (`result_e` in `p_spec.h`).
    pub enum MoveResult {
        /// `T_MovePlane` return: plane moved without reaching destination or crushing.
        Ok,
        /// `T_MovePlane` return: plane was blocked by a thing (crushing).
        Crushed,
        /// `T_MovePlane` return: plane reached its destination this tic.
        PastDest,
    }
}

c_enum! {
    /// Kinds of moving floors (`floor_e` in `p_spec.h`).
    pub enum FloorKind {
        /// Lower floor to the highest surrounding floor height.
        LowerFloor,
        /// Lower floor to the lowest surrounding floor height.
        LowerFloorToLowest,
        /// Lower floor at 4x speed, rising 8 units above the highest surrounding floor.
        TurboLower,
        /// Raise floor to the lowest surrounding ceiling minus 8 units (crush variant sets crush flag).
        RaiseFloor,
        /// Raise floor to the next-highest surrounding floor.
        RaiseFloorToNearest,
        /// Raise floor by the height of the shortest lower texture on its linedefs.
        RaiseToTexture,
        /// Lower floor to the lowest surrounding floor and transfer texture/special from neighbor.
        LowerAndChange,
        /// Raise floor 24 units.
        RaiseFloor24,
        /// Raise floor 24 units and copy texture/special from the triggering linedef's front sector.
        RaiseFloor24AndChange,
        /// Raise floor to lowest surrounding ceiling (with crush enabled).
        RaiseFloorCrush,
        /// Raise floor at 4x speed to the next-highest surrounding floor.
        RaiseFloorTurbo,
        /// Raise floor for a donut special (transfers texture/special when done).
        DonutRaise,
        /// Raise floor 512 units.
        RaiseFloor512,
    }
}

c_enum! {
    /// Kinds of rising stairs (`stair_e` in `p_spec.h`).
    pub enum StairKind {
        /// Build an 8-unit staircase at quarter speed (`FLOORSPEED / 4`).
        Build8,
        /// Build a 16-unit staircase at 4x speed (`FLOORSPEED * 4`).
        Turbo16,
    }
}

use crate::doom::c_ffi::LinedefFlag;

/// Thinker state for a moving floor.
///
/// Each active `EV_DoFloor` or `EV_BuildStairs` call allocates one of these per
/// affected sector. `T_MoveFloor` is called every tic until the floor reaches
/// `floordestheight`.
// Only .sector is accessed in EV_BuildStairs via pointer arithmetic.
// Probe required for offset. On x86_64, sector is at offset 48.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct floormove_t {
    /// Embedded thinker header; must be the first field.
    pub thinker: thinker_t,
    /// Floor movement type (`floor_*` constant).
    pub r#type: FloorKind,
    /// Non-zero if this floor should crush things it encounters.
    pub crush: c_int,
    /// The sector whose floor is being moved.
    pub sector: *mut sector_t,
    /// Direction of movement: `1` = up, `-1` = down.
    pub direction: c_int,
    /// Sector special to apply when the floor finishes (`FloorKind::LowerAndChange` / `FloorKind::DonutRaise`).
    pub newspecial: c_int,
    /// Floor flat (texture) to apply when the floor finishes.
    pub texture: c_short,
    _pad: [u8; 2],
    /// Target floor height in fixed-point units.
    pub floordestheight: fixed_t,
    /// Movement speed in fixed-point units per tic.
    pub speed: fixed_t,
}

use crate::doom::c_ffi::line_t;

/// Compile-time layout checks for `floormove_t` and `side_t` on 64-bit targets.
#[cfg(target_pointer_width = "64")]
mod layout_checks {
    use super::*;
    const _: () = assert!(std::mem::size_of::<floormove_t>() == 64);
    const _: () = assert!(std::mem::offset_of!(floormove_t, thinker) == 0);
    const _: () = assert!(std::mem::offset_of!(floormove_t, r#type) == 24);
    const _: () = assert!(std::mem::offset_of!(floormove_t, crush) == 28);
    const _: () = assert!(std::mem::offset_of!(floormove_t, sector) == 32);
    const _: () = assert!(std::mem::offset_of!(floormove_t, direction) == 40);
    const _: () = assert!(std::mem::offset_of!(floormove_t, newspecial) == 44);
    const _: () = assert!(std::mem::offset_of!(floormove_t, texture) == 48);
    const _: () = assert!(std::mem::offset_of!(floormove_t, floordestheight) == 52);
    const _: () = assert!(std::mem::offset_of!(floormove_t, speed) == 56);

    const _: () = assert!(std::mem::size_of::<side_t>() == 24);
    const _: () = assert!(std::mem::offset_of!(side_t, textureoffset) == 0);
    const _: () = assert!(std::mem::offset_of!(side_t, rowoffset) == 4);
    const _: () = assert!(std::mem::offset_of!(side_t, toptexture) == 8);
    const _: () = assert!(std::mem::offset_of!(side_t, bottomtexture) == 10);
    const _: () = assert!(std::mem::offset_of!(side_t, midtexture) == 12);
    const _: () = assert!(std::mem::offset_of!(side_t, sector) == 16);
}

/// Move a plane (floor or ceiling) one step toward `dest` and check for crushing.
///
/// Shared by the floor, ceiling, platform, and door subsystems.
///
/// `floorOrCeiling`: `0` = floor, `1` = ceiling.
/// `direction`: `1` = up, `-1` = down.
/// `crush`: non-zero enables crushing things caught by the moving plane.
///
/// Returns one of:
/// - `MoveResult::Ok` — moved without incident.
/// - `MoveResult::Crushed` — a thing was crushed; the plane may have been reversed.
/// - `MoveResult::PastDest` — the plane reached `dest` this tic.
#[no_mangle]
pub extern "C" fn T_MovePlane(
    sector: *mut sector_t,
    speed: fixed_t,
    dest: fixed_t,
    crush: c_int,
    floorOrCeiling: c_int,
    direction: c_int,
) -> MoveResult {
    unsafe {
        let sec = &mut *sector;
        match floorOrCeiling {
            0 => {
                // FLOOR
                match direction {
                    -1 => {
                        // DOWN
                        if sec.floorheight - speed < dest {
                            let lastpos = sec.floorheight;
                            sec.floorheight = dest;
                            let flag = P_ChangeSector(sector, crush);
                            if flag != 0 {
                                sec.floorheight = lastpos;
                                P_ChangeSector(sector, crush);
                            }
                            return MoveResult::PastDest;
                        } else {
                            let lastpos = sec.floorheight;
                            sec.floorheight -= speed;
                            let flag = P_ChangeSector(sector, crush);
                            if flag != 0 {
                                sec.floorheight = lastpos;
                                P_ChangeSector(sector, crush);
                                return MoveResult::Crushed;
                            }
                        }
                    }
                    1 => {
                        // UP
                        if sec.floorheight + speed > dest {
                            let lastpos = sec.floorheight;
                            sec.floorheight = dest;
                            let flag = P_ChangeSector(sector, crush);
                            if flag != 0 {
                                sec.floorheight = lastpos;
                                P_ChangeSector(sector, crush);
                            }
                            return MoveResult::PastDest;
                        } else {
                            let lastpos = sec.floorheight;
                            sec.floorheight += speed;
                            let flag = P_ChangeSector(sector, crush);
                            if flag != 0 {
                                if crush != 0 {
                                    return MoveResult::Crushed;
                                }
                                sec.floorheight = lastpos;
                                P_ChangeSector(sector, crush);
                                return MoveResult::Crushed;
                            }
                        }
                    }
                    _ => {}
                }
            }
            1 => {
                // CEILING
                match direction {
                    -1 => {
                        // DOWN
                        if sec.ceilingheight - speed < dest {
                            let lastpos = sec.ceilingheight;
                            sec.ceilingheight = dest;
                            let flag = P_ChangeSector(sector, crush);
                            if flag != 0 {
                                sec.ceilingheight = lastpos;
                                P_ChangeSector(sector, crush);
                            }
                            return MoveResult::PastDest;
                        } else {
                            let lastpos = sec.ceilingheight;
                            sec.ceilingheight -= speed;
                            let flag = P_ChangeSector(sector, crush);
                            if flag != 0 {
                                if crush != 0 {
                                    return MoveResult::Crushed;
                                }
                                sec.ceilingheight = lastpos;
                                P_ChangeSector(sector, crush);
                                return MoveResult::Crushed;
                            }
                        }
                    }
                    1 => {
                        // UP
                        if sec.ceilingheight + speed > dest {
                            let lastpos = sec.ceilingheight;
                            sec.ceilingheight = dest;
                            let flag = P_ChangeSector(sector, crush);
                            if flag != 0 {
                                sec.ceilingheight = lastpos;
                                P_ChangeSector(sector, crush);
                            }
                            return MoveResult::PastDest;
                        } else {
                            let _lastpos = sec.ceilingheight;
                            sec.ceilingheight += speed;
                            let _flag = P_ChangeSector(sector, crush);
                            // The original C code has #if 0 here, so no crush check.
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        MoveResult::Ok
    }
}

/// Per-tic update for a moving floor.
///
/// Calls `T_MovePlane` every tic and plays `sfx_stnmov` every 8 tics. When the
/// floor reaches `floordestheight` (`MoveResult::PastDest`), it applies any pending
/// texture/special changes, removes the thinker, and plays `sfx_pstop`.
///
/// # Safety
///
/// `floor` must be a valid, aligned, non-null pointer to a `floormove_t`
/// whose embedded `sector` pointer is also valid for the current map.
/// Called exclusively by the thinker dispatcher from `P_RunThinkers`.
#[no_mangle]
pub unsafe extern "C" fn T_MoveFloor(floor: *mut floormove_t) {
    let res = T_MovePlane(
        (*floor).sector,
        (*floor).speed,
        (*floor).floordestheight,
        (*floor).crush,
        0,
        (*floor).direction,
    );

    if (leveltime & 7) == 0 {
        S_StartSound(
            &raw mut (*(*floor).sector).soundorg as *mut c_void,
            Sfx::Stnmov as c_int,
        );
    }

    if res == MoveResult::PastDest {
        (*(*floor).sector).specialdata = std::ptr::null_mut();

        if (*floor).direction == 1 {
            if (*floor).r#type == FloorKind::DonutRaise {
                (*(*floor).sector).special = (*floor).newspecial as i16;
                (*(*floor).sector).floorpic = (*floor).texture;
            }
        } else if (*floor).direction == -1 && (*floor).r#type == FloorKind::LowerAndChange {
            (*(*floor).sector).special = (*floor).newspecial as i16;
            (*(*floor).sector).floorpic = (*floor).texture;
        }
        P_RemoveThinker(&mut (*floor).thinker as *mut thinker_t);

        S_StartSound(
            &raw mut (*(*floor).sector).soundorg as *mut c_void,
            Sfx::Pstop as c_int,
        );
    }
}

/// Linedef-triggered event: activate floor movement on all tagged sectors.
///
/// For each sector whose tag matches `line`'s tag and that has no active
/// special, allocates a `floormove_t` thinker and configures it according to
/// `floortype`. Returns `1` if at least one floor was started, `0` otherwise.
///
/// # Safety
///
/// `line` must be a valid non-null pointer for the current map; the global
/// `sectors` array must be initialised.
#[no_mangle]
pub unsafe extern "C" fn EV_DoFloor(line: *mut line_t, floortype: FloorKind) -> c_int {
    let mut secnum: c_int = -1;
    let mut rtn: c_int = 0;

    while {
        secnum = P_FindSectorFromLineTag(line, secnum);
        secnum
    } >= 0
    {
        let sec = sectors.add(secnum as usize);

        if !(*sec).specialdata.is_null() {
            continue;
        }

        rtn = 1;
        let floor = Z_Malloc(
            std::mem::size_of::<floormove_t>() as c_int,
            PU_LEVSPEC,
            std::ptr::null_mut(),
        ) as *mut floormove_t;
        P_AddThinker(&mut (*floor).thinker);
        (*sec).specialdata = floor as *mut c_void;
        (*floor).thinker.function.acp1 = Some(core::mem::transmute::<
            unsafe extern "C" fn(*mut floormove_t),
            unsafe extern "C" fn(*mut c_void),
        >(T_MoveFloor));
        (*floor).r#type = floortype;
        (*floor).crush = 0;

        match floortype {
            FloorKind::LowerFloor => {
                (*floor).direction = -1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = P_FindHighestFloorSurrounding(sec);
            }
            FloorKind::LowerFloorToLowest => {
                (*floor).direction = -1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = P_FindLowestFloorSurrounding(sec);
            }
            FloorKind::TurboLower => {
                (*floor).direction = -1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED * 4;
                (*floor).floordestheight = P_FindHighestFloorSurrounding(sec);
                if (*floor).floordestheight != (*sec).floorheight {
                    (*floor).floordestheight += 8 * FRACUNIT;
                }
            }
            FloorKind::RaiseFloorCrush | FloorKind::RaiseFloor => {
                (*floor).crush = (floortype == FloorKind::RaiseFloorCrush) as c_int;
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = P_FindLowestCeilingSurrounding(sec);
                if (*floor).floordestheight > (*sec).ceilingheight {
                    (*floor).floordestheight = (*sec).ceilingheight;
                }
                (*floor).floordestheight -=
                    (8 * FRACUNIT) * ((floortype == FloorKind::RaiseFloorCrush) as c_int);
            }
            FloorKind::RaiseFloorTurbo => {
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED * 4;
                (*floor).floordestheight = P_FindNextHighestFloor(sec, (*sec).floorheight);
            }
            FloorKind::RaiseFloorToNearest => {
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = P_FindNextHighestFloor(sec, (*sec).floorheight);
            }
            FloorKind::RaiseFloor24 => {
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = (*sec).floorheight + 24 * FRACUNIT;
            }
            FloorKind::RaiseFloor512 => {
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = (*sec).floorheight + 512 * FRACUNIT;
            }
            FloorKind::RaiseFloor24AndChange => {
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = (*sec).floorheight + 24 * FRACUNIT;
                (*sec).floorpic = (*(*line).frontsector).floorpic;
                (*sec).special = (*(*line).frontsector).special;
            }
            FloorKind::RaiseToTexture => {
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                let mut minsize: c_int = INT_MAX;
                for i in 0..(*sec).linecount as usize {
                    if twoSided(secnum, i as c_int) != 0 {
                        let side = getSide(secnum, i as c_int, 0);
                        if (*side).bottomtexture >= 0 {
                            let th = *textureheight.offset((*side).bottomtexture as isize);
                            if th < minsize {
                                minsize = th;
                            }
                        }
                        let side = getSide(secnum, i as c_int, 1);
                        if (*side).bottomtexture >= 0 {
                            let th = *textureheight.offset((*side).bottomtexture as isize);
                            if th < minsize {
                                minsize = th;
                            }
                        }
                    }
                }
                (*floor).floordestheight = (*sec).floorheight + minsize;
            }
            FloorKind::LowerAndChange => {
                (*floor).direction = -1;
                (*floor).sector = sec;
                (*floor).speed = FLOORSPEED;
                (*floor).floordestheight = P_FindLowestFloorSurrounding(sec);
                (*floor).texture = (*sec).floorpic;

                for i in 0..(*sec).linecount as c_int {
                    if twoSided(secnum, i) != 0 {
                        let side0 = getSide(secnum, i, 0);
                        if (*side0).sector.offset_from(sectors) as c_int == secnum {
                            let check_sec = getSector(secnum, i, 1);
                            if (*check_sec).floorheight == (*floor).floordestheight {
                                (*floor).texture = (*check_sec).floorpic;
                                (*floor).newspecial = (*check_sec).special as c_int;
                                break;
                            }
                        } else {
                            let check_sec = getSector(secnum, i, 0);
                            if (*check_sec).floorheight == (*floor).floordestheight {
                                (*floor).texture = (*check_sec).floorpic;
                                (*floor).newspecial = (*check_sec).special as c_int;
                                break;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    rtn
}

/// Linedef-triggered event: build a rising staircase starting from tagged sectors.
///
/// For each tagged sector, raises its floor by `stairsize` (8 or 16 units
/// depending on `stype`), then walks adjacent sectors that share the same floor
/// texture, raising each step by another `stairsize`. Sectors already moving are
/// skipped but the height counter still increments so the step sequence is
/// preserved.
///
/// Returns `1` if at least one stair was started, `0` otherwise.
///
/// # Safety
///
/// `line` must be a valid non-null pointer for the current map; the global
/// `sectors` array must be initialised.
#[no_mangle]
pub unsafe extern "C" fn EV_BuildStairs(line: *mut line_t, stype: StairKind) -> c_int {
    let mut secnum: c_int = -1;
    let mut rtn: c_int = 0;

    while {
        secnum = P_FindSectorFromLineTag(line, secnum);
        secnum
    } >= 0
    {
        let mut sec = sectors.add(secnum as usize);

        if !(*sec).specialdata.is_null() {
            continue;
        }

        rtn = 1;
        let mut floor = Z_Malloc(
            std::mem::size_of::<floormove_t>() as c_int,
            PU_LEVSPEC,
            std::ptr::null_mut(),
        ) as *mut floormove_t;
        P_AddThinker(&mut (*floor).thinker);
        (*sec).specialdata = floor as *mut c_void;
        (*floor).thinker.function.acp1 = Some(core::mem::transmute::<
            unsafe extern "C" fn(*mut floormove_t),
            unsafe extern "C" fn(*mut c_void),
        >(T_MoveFloor));
        // The C code leaves both unset.
        (*floor).r#type = FloorKind::RaiseFloor;
        (*floor).crush = 0;
        (*floor).direction = 1;
        (*floor).sector = sec;

        let (speed, stairsize): (fixed_t, fixed_t) = match stype {
            StairKind::Build8 => (FLOORSPEED / 4, 8 * FRACUNIT),
            StairKind::Turbo16 => (FLOORSPEED * 4, 16 * FRACUNIT),
        };

        (*floor).speed = speed;
        let mut height: fixed_t = (*sec).floorheight + stairsize;
        (*floor).floordestheight = height;

        let texture = (*sec).floorpic;

        // Find next sector to raise
        loop {
            let mut ok: c_int = 0;
            for i in 0..(*sec).linecount as c_int {
                let l = *(*sec).lines.offset(i as isize);
                if (*l).flags & LinedefFlag::TWOSIDED as i16 == 0 {
                    continue;
                }

                let mut tsec = (*l).frontsector;
                let newsecnum = tsec.offset_from(sectors) as c_int;

                if secnum != newsecnum {
                    continue;
                }

                tsec = (*l).backsector;
                let newsecnum = tsec.offset_from(sectors) as c_int;

                if (*tsec).floorpic != texture {
                    continue;
                }

                height += stairsize;

                if !(*tsec).specialdata.is_null() {
                    continue;
                }

                sec = tsec;
                secnum = newsecnum;
                floor = Z_Malloc(
                    std::mem::size_of::<floormove_t>() as c_int,
                    PU_LEVSPEC,
                    std::ptr::null_mut(),
                ) as *mut floormove_t;

                P_AddThinker(&mut (*floor).thinker);

                (*sec).specialdata = floor as *mut c_void;
                (*floor).thinker.function.acp1 = Some(core::mem::transmute::<
                    unsafe extern "C" fn(*mut floormove_t),
                    unsafe extern "C" fn(*mut c_void),
                >(T_MoveFloor));
                // The C code leaves both unset.
                (*floor).r#type = FloorKind::RaiseFloor;
                (*floor).crush = 0;
                (*floor).direction = 1;
                (*floor).sector = sec;
                (*floor).speed = speed;
                (*floor).floordestheight = height;
                ok = 1;
                break;
            }
            if ok == 0 {
                break;
            }
        }
    }
    rtn
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static LOCK: Mutex<()> = Mutex::new(());

    const FLOORMOVE_T_SIZEOF: usize = 64;
    const FLOORMOVE_T_THINKER: usize = 0;
    const FLOORMOVE_T_SECTOR: usize = 32;
    const FLOORMOVE_T_DIRECTION: usize = 40;
    const FLOORMOVE_T_FLOORDESTHEIGHT: usize = 52;
    const FLOORMOVE_T_SPEED: usize = 56;
    const FLOORMOVE_T_TEXTURE: usize = 48;
    const SIDE_T_SIZEOF: usize = 24;
    const SIDE_T_SECTOR_OFFSET: usize = 16;

    #[test]
    fn floormove_t_layout_matches_c() {
        let _g = LOCK.lock().unwrap();
        assert_eq!(
            std::mem::size_of::<floormove_t>(),
            FLOORMOVE_T_SIZEOF,
            "floormove_t size mismatch",
        );
        assert_eq!(
            std::mem::offset_of!(floormove_t, thinker),
            FLOORMOVE_T_THINKER
        );
        assert_eq!(
            std::mem::offset_of!(floormove_t, sector),
            FLOORMOVE_T_SECTOR
        );
        assert_eq!(
            std::mem::offset_of!(floormove_t, direction),
            FLOORMOVE_T_DIRECTION
        );
        assert_eq!(
            std::mem::offset_of!(floormove_t, floordestheight),
            FLOORMOVE_T_FLOORDESTHEIGHT
        );
        assert_eq!(std::mem::offset_of!(floormove_t, speed), FLOORMOVE_T_SPEED);
        assert_eq!(
            std::mem::offset_of!(floormove_t, texture),
            FLOORMOVE_T_TEXTURE
        );
    }

    #[test]
    fn side_t_layout_matches_c() {
        let _g = LOCK.lock().unwrap();
        assert_eq!(
            std::mem::size_of::<side_t>(),
            SIDE_T_SIZEOF,
            "side_t size mismatch",
        );
        assert_eq!(std::mem::offset_of!(side_t, sector), SIDE_T_SECTOR_OFFSET);
    }
}
