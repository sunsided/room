//! Player movement, view, and weapon logic.
//!
//! Rust port of `vendor/doomgeneric/p_user.c`. Handles per-tic player
//! thinking: movement commands from `ticcmd_t`, weapon switching, special
//! sector effects, view bobbing, and death-camera behaviour.

#![allow(non_upper_case_globals, non_snake_case, non_camel_case_types)]

use crate::doom::d_event::{BT_CHANGE, BT_SPECIAL, BT_USE, BT_WEAPONMASK, BT_WEAPONSHIFT};
use crate::doom::d_player::{PlayerState, Power, Weapon};

use crate::doom::p_mobj::VIEWHEIGHT;
use std::ffi::c_int;

use crate::doom::d_mode::GameMode;
use crate::doom::d_player::{PlayerT, CF_NOCLIP, CF_NOMOMENTUM};
use crate::doom::doomstat::gamemode;
use crate::doom::info::*;
use crate::doom::m_fixed::{fixed_t, FixedMul, FRACUNIT};
use crate::doom::p_tick::leveltime;
use crate::doom::tables::{finecosine, finesine, ANG180, ANG90, ANGLETOFINESHIFT, FINEANGLES};

/// Maximum view-bob amplitude in fixed-point units (16 pixels = 0x100000).
/// Matches `MAXBOB` in `p_user.c`.
const MAXBOB: c_int = 0x100000;

/// 5 degrees expressed as a binary angle (BAM). Used in `P_DeathThink` to
/// rotate the dead player's camera toward the killer.
const ANG5: u32 = ANG90 / 18;

// ---------------------------------------------------------------------------
// Colormap index
// ---------------------------------------------------------------------------

/// Colormap index for the full-bright inverse palette used during
/// invulnerability. Matches `INVERSECOLORMAP` in `p_user.c`.
const INVERSECOLORMAP: c_int = 32;

/// Whether the player is standing on the floor (`mo->z == mo->floorz`).
///
/// Stored as a `c_int` (0 or 1) for ABI compatibility with not-yet-ported C
/// modules such as `p_pspr.c`. The `#[no_mangle]` export keeps the C name.
#[no_mangle]
pub static mut onground: c_int = 0;

use crate::doom::p_map::P_UseLines;
use crate::doom::p_mobj::P_SetMobjState;
use crate::doom::p_pspr::P_MovePsprites;
use crate::doom::p_spec::P_PlayerInSpecialSector;
use crate::doom::r_main::R_PointToAngle2;

/// Apply a momentum impulse to the player's map object along `angle`.
///
/// Converts `angle` (binary angle) to a fine-angle table index, then adds
/// `move_ * cos(angle)` to `momx` and `move_ * sin(angle)` to `momy`.
/// Corresponds to `P_Thrust` in `p_user.c`.
///
/// # Safety
/// `player` must be a valid, non-null pointer to an initialised `PlayerT`
/// whose `mo` field points to a valid `mobj_t`.
#[no_mangle]
pub extern "C" fn P_Thrust(player: *mut PlayerT, angle: u32, move_: fixed_t) {
    unsafe {
        let mo = (*player).mo;
        let angle = (angle >> ANGLETOFINESHIFT) as usize;
        (*mo).momx += FixedMul(move_, *finecosine.0.add(angle));
        (*mo).momy += FixedMul(move_, finesine[angle]);
    }
}

/// Compute and set the player's view height (`viewz`) for the current tic.
///
/// Calculates the view-bob amplitude from the player's momentum, applies a
/// sinusoidal bob offset (unless `CF_NOMOMENTUM` is set or the player is
/// airborne), and clamps `viewz` to avoid clipping through the ceiling.
/// Also advances `viewheight` toward `VIEWHEIGHT` via `deltaviewheight`.
///
/// Corresponds to `P_CalcHeight` in `p_user.c`.
///
/// # Safety
/// `player` must be a valid, non-null pointer to an initialised `PlayerT`
/// whose `mo` field points to a valid `mobj_t`.
#[no_mangle]
pub extern "C" fn P_CalcHeight(player: *mut PlayerT) {
    unsafe {
        let mo = (*player).mo;

        // Regular movement bobbing
        (*player).bob = FixedMul((*mo).momx, (*mo).momx) + FixedMul((*mo).momy, (*mo).momy);

        (*player).bob >>= 2;

        if (*player).bob > MAXBOB {
            (*player).bob = MAXBOB;
        }

        if ((*player).cheats & CF_NOMOMENTUM) != 0 || onground == 0 {
            (*player).viewz = (*mo).z + VIEWHEIGHT;

            if (*player).viewz > (*mo).ceilingz - 4 * FRACUNIT {
                (*player).viewz = (*mo).ceilingz - 4 * FRACUNIT;
            }

            (*player).viewz = (*mo).z + (*player).viewheight;
            return;
        }

        let angle: c_int =
            ((FINEANGLES as c_int / 20 * leveltime) & (FINEANGLES as c_int - 1)) as c_int;
        let bob: fixed_t = FixedMul((*player).bob / 2, finesine[angle as usize]);

        // Move viewheight
        if (*player).playerstate == PlayerState::Live {
            (*player).viewheight += (*player).deltaviewheight;

            if (*player).viewheight > VIEWHEIGHT {
                (*player).viewheight = VIEWHEIGHT;
                (*player).deltaviewheight = 0;
            }

            if (*player).viewheight < VIEWHEIGHT / 2 {
                (*player).viewheight = VIEWHEIGHT / 2;
                if (*player).deltaviewheight <= 0 {
                    (*player).deltaviewheight = 1;
                }
            }

            if (*player).deltaviewheight != 0 {
                (*player).deltaviewheight += FRACUNIT / 4;
                if (*player).deltaviewheight == 0 {
                    (*player).deltaviewheight = 1;
                }
            }
        }
        (*player).viewz = (*mo).z + (*player).viewheight + bob;

        if (*player).viewz > (*mo).ceilingz - 4 * FRACUNIT {
            (*player).viewz = (*mo).ceilingz - 4 * FRACUNIT;
        }
    }
}

/// Apply the player's movement command for one tic.
///
/// Rotates `mo->angle` by `cmd.angleturn`, sets `onground`, and calls
/// `P_Thrust` for forward and side movement when the player is on the ground.
/// Also transitions the player mobj to the `S_PLAY_RUN1` state when moving.
///
/// Corresponds to `P_MovePlayer` in `p_user.c`.
///
/// # Safety
/// `player` must be a valid, non-null pointer to an initialised `PlayerT`
/// whose `mo` field points to a valid `mobj_t`.
#[no_mangle]
pub extern "C" fn P_MovePlayer(player: *mut PlayerT) {
    unsafe {
        let mo = (*player).mo;
        let cmd = &(*player).cmd;

        (*mo).angle = (*mo)
            .angle
            .wrapping_add(((cmd.angleturn) as u32).wrapping_shl(16));

        // Do not let the player control movement if not onground.
        onground = ((*mo).z <= (*mo).floorz) as c_int;

        if cmd.forwardmove != 0 && onground != 0 {
            P_Thrust(player, (*mo).angle, cmd.forwardmove as fixed_t * 2048);
        }

        if cmd.sidemove != 0 && onground != 0 {
            P_Thrust(
                player,
                (*mo).angle.wrapping_sub(ANG90),
                cmd.sidemove as fixed_t * 2048,
            );
        }

        // C: player->mo->state == &states[S_PLAY]
        let p_play = std::ptr::addr_of!(states[S_PLAY as usize]) as *const u8;
        if (cmd.forwardmove != 0 || cmd.sidemove != 0) && (*mo).state as *const u8 == p_play {
            P_SetMobjState(mo, S_PLAY_RUN1);
        }
    }
}

/// Per-tic camera and respawn logic for a dead player.
///
/// Drops `viewheight` to floor level, calls `P_CalcHeight`, and slowly
/// rotates the camera toward the attacker (if one exists). Pressing the Use
/// key transitions the player to `PlayerState::Reborn`.
///
/// Corresponds to `P_DeathThink` in `p_user.c`.
///
/// # Safety
/// `player` must be a valid, non-null pointer to an initialised `PlayerT`
/// whose `mo` field points to a valid `mobj_t`.
#[no_mangle]
pub extern "C" fn P_DeathThink(player: *mut PlayerT) {
    unsafe {
        let mo = (*player).mo;
        let angle: u32;
        let delta: u32;

        P_MovePsprites(player);

        // Fall to the ground
        if (*player).viewheight > 6 * FRACUNIT {
            (*player).viewheight -= FRACUNIT;
        }

        if (*player).viewheight < 6 * FRACUNIT {
            (*player).viewheight = 6 * FRACUNIT;
        }

        (*player).deltaviewheight = 0;
        onground = ((*mo).z <= (*mo).floorz) as c_int;
        P_CalcHeight(player);

        if !(*player).attacker.is_null() && (*player).attacker != (*player).mo {
            let atk = (*player).attacker;
            angle = R_PointToAngle2((*mo).x, (*mo).y, (*atk).x, (*atk).y);

            delta = angle.wrapping_sub((*mo).angle);

            if delta < ANG5 || delta > (!ANG5).wrapping_add(1) {
                // Looking at killer, so fade damage flash down.
                (*mo).angle = angle;

                if (*player).damagecount != 0 {
                    (*player).damagecount -= 1;
                }
            } else if delta < ANG180 {
                (*mo).angle = (*mo).angle.wrapping_add(ANG5);
            } else {
                (*mo).angle = (*mo).angle.wrapping_sub(ANG5);
            }
        } else if (*player).damagecount != 0 {
            (*player).damagecount -= 1;
        }

        if (*player).cmd.buttons & BT_USE != 0 {
            (*player).playerstate = PlayerState::Reborn;
        }
    }
}

/// Main per-tic player thinker.
///
/// Called once per game tic for each player. Handles (in order):
/// - `CF_NOCLIP` cheat flag propagation to the mobj,
/// - chainsaw auto-run override (`MF_JUSTATTACKED`),
/// - death dispatch to `P_DeathThink`,
/// - movement via `P_MovePlayer` (suppressed during `reactiontime` after a
///   teleport),
/// - view height via `P_CalcHeight`,
/// - special sector effects via `P_PlayerInSpecialSector`,
/// - weapon switching (with shareware plasma/BFG guard and super-shotgun
///   upgrade logic),
/// - Use-key processing via `P_UseLines`,
/// - weapon sprite animation via `P_MovePsprites`,
/// - power-up timer countdown, and
/// - colormap selection for invulnerability and infrared.
///
/// Corresponds to `P_PlayerThink` in `p_user.c`.
///
/// # Safety
/// `player` must be a valid, non-null pointer to an initialised `PlayerT`
/// whose `mo` field points to a valid `mobj_t` with a valid `subsector`
/// chain.
#[no_mangle]
pub extern "C" fn P_PlayerThink(player: *mut PlayerT) {
    unsafe {
        let mo = (*player).mo;

        // Fixme: do this in the cheat code
        if (*player).cheats & CF_NOCLIP != 0 {
            (*mo).flags |= MF_NOCLIP;
        } else {
            (*mo).flags &= !MF_NOCLIP;
        }

        // Chain saw run forward
        let cmd = &mut (*player).cmd;
        if (*mo).flags & MF_JUSTATTACKED != 0 {
            cmd.angleturn = 0;
            cmd.forwardmove = (0xc800 / 512) as i8;
            cmd.sidemove = 0;
            (*mo).flags &= !MF_JUSTATTACKED;
        }

        if (*player).playerstate == PlayerState::Dead {
            P_DeathThink(player);
            return;
        }

        // Move around.
        // Reactiontime is used to prevent movement for a bit after a teleport.
        if (*mo).reactiontime != 0 {
            (*mo).reactiontime -= 1;
        } else {
            P_MovePlayer(player);
        }

        P_CalcHeight(player);
        if (*(*(*mo).subsector).sector).special != 0 {
            P_PlayerInSpecialSector(player);
        }
        // Check for weapon change.
        // A special event has no other buttons.
        if cmd.buttons & BT_SPECIAL != 0 {
            cmd.buttons = 0;
        }

        if cmd.buttons & BT_CHANGE != 0 {
            // The actual changing of the weapon is done
            // when the weapon psprite can do it
            // (read: not in the middle of an attack).
            let mut newweapon =
                Weapon::ALL[usize::from((cmd.buttons & BT_WEAPONMASK) >> BT_WEAPONSHIFT)];

            if newweapon == Weapon::Fist
                && (*player).weaponowned[Weapon::Chainsaw as usize] != 0
                && !((*player).readyweapon == Weapon::Chainsaw
                    && (*player).powers[Power::Strength as usize] != 0)
            {
                newweapon = Weapon::Chainsaw;
            }

            if gamemode == GameMode::Commercial
                && newweapon == Weapon::Shotgun
                && (*player).weaponowned[Weapon::SuperShotgun as usize] != 0
                && (*player).readyweapon != Weapon::SuperShotgun
            {
                newweapon = Weapon::SuperShotgun;
            }

            if (*player).weaponowned[newweapon as usize] != 0 && newweapon != (*player).readyweapon
            {
                // Do not go to plasma or BFG in shareware, even if cheated.
                if (newweapon != Weapon::Plasma && newweapon != Weapon::Bfg)
                    || gamemode != GameMode::Shareware
                {
                    (*player).pendingweapon = Some(newweapon);
                }
            }
        }

        // Check for use
        if cmd.buttons & BT_USE != 0 {
            if (*player).usedown == 0 {
                P_UseLines(player as *mut std::ffi::c_void);
                (*player).usedown = 1;
            }
        } else {
            (*player).usedown = 0;
        }

        // Cycle psprites
        P_MovePsprites(player);

        // Counters, time dependent power ups.
        // Strength counts up to diminish fade.
        if (*player).powers[Power::Strength as usize] != 0 {
            (*player).powers[Power::Strength as usize] += 1;
        }

        if (*player).powers[Power::Invulnerability as usize] != 0 {
            (*player).powers[Power::Invulnerability as usize] -= 1;
        }

        if (*player).powers[Power::Invisibility as usize] != 0 {
            (*player).powers[Power::Invisibility as usize] -= 1;
            if (*player).powers[Power::Invisibility as usize] == 0 {
                (*mo).flags &= !MF_SHADOW;
            }
        }

        if (*player).powers[Power::Infrared as usize] != 0 {
            (*player).powers[Power::Infrared as usize] -= 1;
        }

        if (*player).powers[Power::IronFeet as usize] != 0 {
            (*player).powers[Power::IronFeet as usize] -= 1;
        }

        if (*player).damagecount != 0 {
            (*player).damagecount -= 1;
        }

        if (*player).bonuscount != 0 {
            (*player).bonuscount -= 1;
        }

        // Handling colormaps.
        if (*player).powers[Power::Invulnerability as usize] != 0 {
            if (*player).powers[Power::Invulnerability as usize] > 4 * 32
                || ((*player).powers[Power::Invulnerability as usize] & 8) != 0
            {
                (*player).fixedcolormap = INVERSECOLORMAP;
            } else {
                (*player).fixedcolormap = 0;
            }
        } else if (*player).powers[Power::Infrared as usize] != 0 {
            if (*player).powers[Power::Infrared as usize] > 4 * 32
                || ((*player).powers[Power::Infrared as usize] & 8) != 0
            {
                // Almost full bright
                (*player).fixedcolormap = 1;
            } else {
                (*player).fixedcolormap = 0;
            }
        } else {
            (*player).fixedcolormap = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doom::d_event::BT_ATTACK;
    use crate::doom::d_mode::GameMode;

    use crate::doom::d_player::{PspdefT, NUMPOWERS};
    use crate::doom::tables::ANG270;
    use std::sync::Mutex;

    static LOCK: Mutex<()> = Mutex::new(());

    const PSPDEF_T_SIZEOF: usize = 24;

    #[test]
    fn pspdef_t_size_matches_c() {
        let _g = LOCK.lock().unwrap();
        assert_eq!(
            std::mem::size_of::<PspdefT>(),
            PSPDEF_T_SIZEOF,
            "PspdefT size mismatch: Rust={}, expected={}",
            std::mem::size_of::<PspdefT>(),
            PSPDEF_T_SIZEOF,
        );
    }

    #[test]
    fn onground_defaults_to_zero() {
        let _g = LOCK.lock().unwrap();
        unsafe {
            assert_eq!(onground, 0);
        }
    }

    #[test]
    fn constants_match_c_header_values() {
        // Verify button constants match d_event.h
        assert_eq!(BT_SPECIAL, 128);
        assert_eq!(BT_CHANGE, 4);
        assert_eq!(BT_WEAPONMASK, 56); // 8+16+32
        assert_eq!(BT_WEAPONSHIFT, 3);
        assert_eq!(BT_USE, 2);
        assert_eq!(BT_ATTACK, 1);

        // Verify game mode enum values match d_mode.rs
        assert_eq!(GameMode::Shareware as c_int, 0);
        assert_eq!(GameMode::Registered as c_int, 1);
        assert_eq!(GameMode::Commercial as c_int, 2);
        assert_eq!(GameMode::Retail as c_int, 3);

        // Verify angle constants match tables.h
        assert_eq!(ANG90, 0x40000000);
        assert_eq!(ANG270, 0xc0000000);

        // Verify player state enum values match d_player.h
        assert_eq!(PlayerState::Live as c_int, 0);
        assert_eq!(PlayerState::Dead as c_int, 1);
        assert_eq!(PlayerState::Reborn as c_int, 2);

        // Verify mobj flags match p_mobj.h
        assert_eq!(MF_NOCLIP, 0x1000);
        assert_eq!(MF_JUSTATTACKED, 128);
        assert_eq!(MF_SHADOW, 0x40000);

        // Verify power indices match doomdef.h (Power::AllMap sits between
        // Power::IronFeet and Power::Infrared; NUMPOWERS is 6).
        assert_eq!(Power::Invulnerability as c_int, 0);
        assert_eq!(Power::Strength as c_int, 1);
        assert_eq!(Power::Invisibility as c_int, 2);
        assert_eq!(Power::IronFeet as c_int, 3);
        assert_eq!(Power::AllMap as c_int, 4);
        assert_eq!(Power::Infrared as c_int, 5);
        assert_eq!(NUMPOWERS, 6);
    }
}
