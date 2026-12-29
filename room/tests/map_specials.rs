//! Runs map specials, the zone allocator, saving and leaving players in the
//! real engine, using the shareware WAD. The expected values follow the C
//! sources in `vendor/doomgeneric`.

#![allow(non_snake_case)]

use room::doom::d_mode::{GameVersion, Skill};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;

use room::doom::c_ffi::{line_t, mobj_t, sector_t};
use room::doom::d_event::{event_t, EventType};
use room::doom::d_player::{PlayerState, TiccmdT, Weapon};
use room::doom::g_game::GameState;
use room::doom::info::MobjType;
use room::doom::m_fixed::FRACUNIT;
use room::doom::p_ceilng::{activeceilings, ceiling_t, CeilingKind, EV_DoCeiling};
use room::doom::p_floor::{floormove_t, EV_BuildStairs, EV_DoFloor, FloorKind, StairKind};
use room::doom::p_setup::{lines, numlines, numsectors, sectors};
use room::doom::p_spec::P_FindLowestCeilingSurrounding;
use room::doom::{
    am_map, d_loop, d_main, d_net, doomstat, g_game, i_video, m_controls, p_enemy, p_tick, z_zone,
};

// Platform callbacks the engine expects from its host.
#[no_mangle]
pub extern "C" fn DG_Init() {}
#[no_mangle]
pub extern "C" fn DG_DrawFrame() {}
#[no_mangle]
pub extern "C" fn DG_SleepMs(_ms: u32) {}
#[no_mangle]
pub extern "C" fn DG_GetTicksMs() -> u32 {
    static MS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);
    MS.fetch_add(1000 / 35, std::sync::atomic::Ordering::Relaxed)
}
#[no_mangle]
pub extern "C" fn DG_GetKey(_pressed: *mut i32, _doom_key: *mut u8) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn DG_GetMouse(_buttons: *mut i32, _dx: *mut i32, _dy: *mut i32) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn DG_SetWindowTitle(_title: *const c_char) {}

/// Tag that no shareware map uses.
const TEST_TAG: i16 = 999;

unsafe fn load(map: c_int) {
    g_game::G_InitNew(Some(Skill::Medium), 1, map);
}

unsafe fn all_sectors() -> impl Iterator<Item = *mut sector_t> {
    let (base, count) = (sectors, numsectors as usize);
    (0..count).map(move |i| base.add(i))
}

/// A sector with some height and no special thinker, tagged [`TEST_TAG`], and
/// a line that triggers it.
unsafe fn tagged_sector() -> (*mut sector_t, line_t) {
    let sector = all_sectors()
        .find(|&s| {
            (*s).specialdata.is_null()
                && (*s).thinglist.is_null()
                && (*s).ceilingheight - (*s).floorheight >= 64 * FRACUNIT
                // No closed door next to it, which would limit a rising floor.
                && P_FindLowestCeilingSurrounding(s) >= (*s).floorheight + 64 * FRACUNIT
        })
        .expect("no usable sector");
    (*sector).tag = TEST_TAG;
    let mut line: line_t = std::mem::zeroed();
    line.tag = TEST_TAG;
    (sector, line)
}

/// Run thinkers until `done`, failing after `max` tics.
unsafe fn run_until(max: usize, what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..max {
        if done() {
            return;
        }
        p_tick::P_Ticker();
    }
    panic!("{what}: not reached after {max} tics");
}

unsafe fn stairs_raise_every_step() {
    for (map, steps) in [(3, 10), (8, 14)] {
        load(map);
        let line = (0..numlines as usize)
            .map(|i| lines.add(i))
            .find(|&l| matches!((*l).special, 7 | 8))
            .expect("no stairs line");
        assert_eq!(EV_BuildStairs(line.cast(), StairKind::Build8), 1);
        let moving = all_sectors()
            .filter(|&s| !(*s).specialdata.is_null())
            .count();
        assert_eq!(moving, steps, "steps raised on E1M{map}");
    }
}

unsafe fn crushers_keep_moving() {
    for (kind, speed) in [
        (CeilingKind::CrushAndRaise, 1),
        (CeilingKind::FastCrushAndRaise, 2),
        (CeilingKind::SilentCrushAndRaise, 1),
    ] {
        load(1);
        let (sector, mut line) = tagged_sector();
        let (top, bottom) = (
            (*sector).ceilingheight,
            (*sector).floorheight + 8 * FRACUNIT,
        );
        assert_eq!(EV_DoCeiling((&raw mut line).cast(), kind), 1);
        let ceiling = (*sector).specialdata as *mut ceiling_t;
        assert_eq!((*ceiling).speed, speed * FRACUNIT, "{kind:?} speed");
        for _ in 0..2 {
            run_until(500, "crusher bottom", || {
                (*sector).ceilingheight == bottom && (*ceiling).direction == 1
            });
            run_until(500, "crusher top", || {
                (*sector).ceilingheight == top && (*ceiling).direction == -1
            });
        }
    }
}

unsafe fn lowered_ceilings_finish() {
    for (kind, gap) in [
        (CeilingKind::LowerToFloor, 0),
        (CeilingKind::LowerAndCrush, 8),
    ] {
        load(1);
        let (sector, mut line) = tagged_sector();
        assert_eq!(EV_DoCeiling((&raw mut line).cast(), kind), 1);
        run_until(500, "ceiling removed", || (*sector).specialdata.is_null());
        assert_eq!(
            (*sector).ceilingheight,
            (*sector).floorheight + gap * FRACUNIT
        );
        assert!((&raw const activeceilings)
            .read()
            .iter()
            .all(|c| c.is_null()));
    }
}

unsafe fn crushing_floor_moves() {
    load(1);
    let (sector, mut line) = tagged_sector();
    let start = (*sector).floorheight;
    assert_eq!(
        EV_DoFloor((&raw mut line).cast(), FloorKind::RaiseFloorCrush),
        1
    );
    let floor = (*sector).specialdata as *mut floormove_t;
    assert_eq!((*floor).crush, 1);
    let target = (*floor).floordestheight;
    assert!(target > start);
    run_until(500, "crushing floor", || (*sector).specialdata.is_null());
    assert_eq!((*sector).floorheight, target);
}

unsafe fn last_baron_lowers_the_floor() {
    load(8);
    let mut baron: room::doom::c_ffi::mobj_t = std::mem::zeroed();
    baron.type_ = MobjType::Bruiser;
    let cap = &raw mut p_tick::thinkercap;
    let mut thinker = (*cap).next;
    while thinker != cap {
        let mo = thinker as *mut room::doom::c_ffi::mobj_t;
        // Movers do not exist right after loading; lights are smaller than a
        // mobj, so identify mobjs by their thinker function.
        if (*thinker).function.acp1.map(|f| f as usize)
            == Some(room::doom::p_mobj::P_MobjThinker as *const () as usize)
            && (*mo).type_ == MobjType::Bruiser
        {
            (*mo).health = 0;
        }
        thinker = (*thinker).next;
    }
    p_enemy::A_BossDeath(&raw mut baron);

    let tagged: Vec<_> = all_sectors().filter(|&s| (*s).tag == 666).collect();
    assert!(!tagged.is_empty());
    for sector in tagged {
        let floor = (*sector).specialdata as *mut floormove_t;
        assert!(!floor.is_null(), "exit floor does not move");
        assert_eq!((*floor).direction, -1, "exit floor must go down");
    }
}

unsafe fn zone_reuses_freed_memory() {
    // About 0.2 MB in use at a time, 25 MB in total from the 6 MB zone.
    let mut held = std::collections::VecDeque::new();
    for _ in 0..500 {
        for size in [48 * 1024, 2 * 1024] {
            held.push_back(z_zone::Z_Malloc(
                size,
                z_zone::PU_STATIC,
                std::ptr::null_mut(),
            ));
        }
        while held.len() > 8 {
            z_zone::Z_Free(held.pop_front().unwrap());
        }
    }
    held.into_iter().for_each(|p| z_zone::Z_Free(p));
}

unsafe fn zone_frees_long_block_lists() {
    // The owner field is cleared when a block is freed.
    let mut owners = vec![std::ptr::null_mut::<c_void>(); 5000];
    for owner in &mut owners {
        z_zone::Z_Malloc(16, z_zone::PU_LEVEL, (owner as *mut *mut c_void).cast());
    }
    z_zone::Z_FreeTags(z_zone::PU_LEVEL, z_zone::PU_LEVEL);
    assert!(owners.iter().all(|p| p.is_null()));
    // Level data is gone now; load a map so nothing points into it.
    load(1);
}

unsafe fn message() -> String {
    CStr::from_ptr(g_game::players[0].message)
        .to_string_lossy()
        .into_owned()
}

unsafe fn failed_save_keeps_the_old_one(dir: &Path) {
    let save = dir.join("doomsav0.dsg");
    load(1);
    g_game::G_SaveGame(0, c"first".as_ptr());
    g_game::G_DoSaveGame();
    assert_eq!(message(), "game saved.");
    let first = std::fs::read(&save).unwrap();

    // Saving again replaces the file.
    g_game::G_SaveGame(0, c"second".as_ptr());
    g_game::G_DoSaveGame();
    let second = std::fs::read(&save).unwrap();
    assert_ne!(first, second);

    // A full disk must not.
    #[cfg(target_os = "linux")]
    {
        std::os::unix::fs::symlink("/dev/full", dir.join("temp.dsg")).unwrap();
        g_game::G_SaveGame(0, c"third".as_ptr());
        g_game::G_DoSaveGame();
        assert!(message().starts_with("saving failed!"), "{}", message());
        assert_eq!(std::fs::read(&save).unwrap(), second);
    }

    // The kept save still loads.
    let path = CString::new(save.to_str().unwrap()).unwrap();
    g_game::G_LoadGame(path.as_ptr().cast_mut());
    g_game::G_DoLoadGame();
    assert_eq!((g_game::gameepisode, g_game::gamemap), (1, 1));
}

/// Save to slot 0 and load it again.
unsafe fn save_and_load(dir: &Path) {
    g_game::G_SaveGame(0, c"test".as_ptr());
    g_game::G_DoSaveGame();
    assert_eq!(message(), "game saved.");
    let path = CString::new(dir.join("doomsav0.dsg").to_str().unwrap()).unwrap();
    g_game::G_LoadGame(path.as_ptr().cast_mut());
    g_game::G_DoLoadGame();
}

unsafe fn mobjs() -> Vec<*mut mobj_t> {
    let cap = &raw mut p_tick::thinkercap;
    let mut found = Vec::new();
    let mut thinker = (*cap).next;
    while thinker != cap {
        if (*thinker).function.acp1.map(|f| f as usize)
            == Some(room::doom::p_mobj::P_MobjThinker as *const () as usize)
        {
            found.push(thinker as *mut mobj_t);
        }
        thinker = (*thinker).next;
    }
    found
}

/// Everything a save must keep, as text.
unsafe fn game_state() -> Vec<String> {
    let p = &*&raw const g_game::players[0];
    let mut state = vec![
        format!("map {} time {}", g_game::gamemap, p_tick::leveltime),
        format!("{:?}", (p.health, p.armorpoints, p.armortype, p.backpack)),
        format!("{:?}", (p.readyweapon, p.pendingweapon, p.viewz, p.bob)),
        format!("{:?}", (p.killcount, p.itemcount, p.secretcount)),
        format!("{:?}", (p.damagecount, p.bonuscount, p.cheats, p.refire)),
        format!("{:?} {:?} {:?}", p.powers, p.cards, p.weaponowned),
        format!("{:?} {:?} {:?}", p.ammo, p.maxammo, p.frags),
    ];
    for m in mobjs().into_iter().map(|m| &*m) {
        state.push(format!(
            "mobj {:?} {:?} {:?} {:?}",
            (m.type_, m.x, m.y, m.z, m.angle, m.momx, m.momy, m.momz),
            (m.health, m.flags, m.state, m.tics, m.sprite, m.frame),
            (m.movedir, m.movecount, m.reactiontime, m.threshold),
            (m.lastlook, m.radius, m.height),
        ));
    }
    for s in all_sectors().map(|s| &*s) {
        state.push(format!(
            "sector {:?}",
            (
                (s.floorheight, s.ceilingheight, s.floorpic, s.ceilingpic),
                (s.lightlevel, s.special, s.tag),
            )
        ));
    }
    for l in (0..numlines as usize).map(|i| &*lines.add(i)) {
        state.push(format!("line {:?}", (l.flags, l.special, l.tag)));
    }
    state
}

unsafe fn saves_restore_the_game(dir: &Path) {
    for map in 1..=9 {
        load(map);
        (0..200).for_each(|_| p_tick::P_Ticker());
        // Different values, so that swapped fields are noticed.
        let p = &mut *&raw mut g_game::players[0];
        for (i, value) in [
            &mut p.armorpoints,
            &mut p.killcount,
            &mut p.itemcount,
            &mut p.secretcount,
            &mut p.damagecount,
            &mut p.bonuscount,
        ]
        .into_iter()
        .chain(&mut p.ammo)
        .chain(&mut p.maxammo)
        .chain(&mut p.powers)
        .enumerate()
        {
            *value = 11 + i as c_int;
        }
        let before = game_state();
        save_and_load(dir);
        let after = game_state();
        assert_eq!(before.len(), after.len(), "E1M{map}");
        for (before, after) in before.iter().zip(&after) {
            assert_eq!(before, after, "E1M{map}");
        }
    }

    // A moving floor continues to its target.
    load(1);
    let (sector, mut line) = tagged_sector();
    let index = sector.offset_from(sectors) as usize;
    assert_eq!(
        EV_DoFloor((&raw mut line).cast(), FloorKind::RaiseFloorCrush),
        1
    );
    let target = (*((*sector).specialdata as *mut floormove_t)).floordestheight;
    p_tick::P_Ticker();
    save_and_load(dir);
    let sector = sectors.add(index);
    assert!((*sector).floorheight < target);
    run_until(500, "loaded floor", || (*sector).specialdata.is_null());
    assert_eq!((*sector).floorheight, target);
}

/// The C code never set the kind of a rising stairs step, so saves can hold
/// any number for it.
unsafe fn old_saves_with_rising_stairs_load(dir: &Path) {
    const MARK: c_int = 0x5AFE_57E9;

    load(3);
    let line = (0..numlines as usize)
        .map(|i| lines.add(i))
        .find(|&l| matches!((*l).special, 7 | 8))
        .expect("no stairs line");
    assert_eq!(EV_BuildStairs(line.cast(), StairKind::Build8), 1);
    let steps: Vec<_> = (0..numsectors as usize)
        .filter(|&i| !(*sectors.add(i)).specialdata.is_null())
        .map(|i| {
            let floor = (*sectors.add(i)).specialdata as *mut floormove_t;
            assert_eq!((*floor).r#type, FloorKind::RaiseFloor);
            assert_eq!((*floor).crush, 0);
            (*floor).newspecial = MARK;
            (i, (*floor).floordestheight)
        })
        .collect();
    assert_eq!(steps.len(), 10);

    g_game::G_SaveGame(0, c"test".as_ptr());
    g_game::G_DoSaveGame();
    let path = dir.join("doomsav0.dsg");
    let mut save = std::fs::read(&path).unwrap();
    let marks: Vec<_> = (0..save.len() - 3)
        .filter(|&i| save[i..i + 4] == MARK.to_le_bytes())
        .collect();
    assert_eq!(marks.len(), steps.len());
    for mark in marks {
        // kind, crush, sector, direction, newspecial
        let kind = &mut save[mark - 16..mark - 12];
        assert_eq!(kind, (FloorKind::RaiseFloor as c_int).to_le_bytes());
        kind.copy_from_slice(&0x1234_5678_i32.to_le_bytes());
    }
    std::fs::write(&path, save).unwrap();

    let path = CString::new(path.to_str().unwrap()).unwrap();
    g_game::G_LoadGame(path.as_ptr().cast_mut());
    g_game::G_DoLoadGame();
    run_until(2000, "loaded stairs", || {
        steps
            .iter()
            .all(|&(i, _)| (*sectors.add(i)).specialdata.is_null())
    });
    for (i, height) in steps {
        assert_eq!((*sectors.add(i)).floorheight, height);
    }
}

/// `-skill 0` plays without monsters and items.
unsafe fn skill_zero_has_no_things(dir: &Path) {
    g_game::G_InitNew(None, 1, 1);
    let player = g_game::players[0].mo.cast();
    assert_eq!(mobjs(), [player]);

    save_and_load(dir);
    assert_eq!(g_game::gameskill, None);
    let player = g_game::players[0].mo.cast();
    assert_eq!(mobjs(), [player]);
}

/// The DOS version quit when a save was larger than 180 KB.
unsafe fn big_maps_can_be_saved(dir: &Path) {
    load(1);
    while mobjs().len() < 1200 {
        room::doom::p_mobj::P_SpawnMobj(0, 0, 0, MobjType::Misc0); // armor, which does nothing
    }
    save_and_load(dir);
    assert!(std::fs::metadata(dir.join("doomsav0.dsg")).unwrap().len() > 0x2c000);
    assert_eq!(mobjs().len(), 1200);
}

/// Doors and lifts sound from the middle of their sector.
unsafe fn sector_sounds_come_from_the_middle() {
    use room::doom::p_setup::{numsectors, sectors};
    load(1);
    for i in 0..numsectors as usize {
        let sector = &*sectors.add(i);
        let (mut min, mut max) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        for j in 0..sector.linecount as usize {
            let line = *sector.lines.add(j);
            for v in [*(*line).v1, *(*line).v2] {
                min = (min.0.min(v.x), min.1.min(v.y));
                max = (max.0.max(v.x), max.1.max(v.y));
            }
        }
        let sound = (sector.soundorg.x, sector.soundorg.y);
        assert_eq!(sound, ((min.0 + max.0) / 2, (min.1 + max.1) / 2), "{i}");
    }
}

/// `-solo-net` checks the start spot when the player respawns.
unsafe fn players_respawn_facing_any_direction() {
    load(1);
    let mut start = room::doom::p_setup::playerstarts[0];
    for angle in (-45..=360).step_by(45) {
        start.angle = angle;
        let before = mobjs();
        assert_eq!(g_game::G_CheckSpot(0, (&raw mut start).cast()), 1);
        let new: Vec<_> = mobjs()
            .into_iter()
            .filter(|m| !before.contains(m))
            .map(|m| (*m).type_)
            .collect();
        assert_eq!(
            new,
            [MobjType::TeleportFog],
            "respawning shows teleport fog"
        );
    }
    load(1);
}

/// Player 2 is in the game, but the loop layer no longer lists it.
unsafe fn players_can_leave_except_in_demos() {
    /// Run on the title screen, so that no level code looks at player 2 or
    /// picks up the message.
    unsafe fn title_tics() {
        g_game::gamestate = GameState::DemoScreen;
        d_main::advancedemo = 0;
        d_loop::TryRunTics();
        assert_eq!(g_game::gamestate, GameState::DemoScreen);
    }

    // The slots belong to the recorded game while a demo plays.
    let mut demo = [0u8; 64];
    g_game::demo_p = demo.as_mut_ptr();
    g_game::demoplayback = 1;
    g_game::playeringame[1] = 1;
    g_game::players[1].playerstate = PlayerState::Live; // or the level would restart
    title_tics();
    assert_eq!(g_game::playeringame[1], 1);

    g_game::demoplayback = 0;
    title_tics();
    assert_eq!(g_game::playeringame[1], 0);
    assert_eq!(message(), "Player 2 left the game");
}

/// TNT and Plutonia run as Final Doom but have no fourth demo, and neither does
/// the shareware WAD.
unsafe fn missing_demo4_is_skipped() {
    let version = doomstat::gameversion;
    doomstat::gameversion = GameVersion::Final;
    d_main::demosequence = 5;
    g_game::players[0].playerstate = PlayerState::Reborn;
    d_main::D_DoAdvanceDemo();
    assert_eq!(g_game::players[0].playerstate, PlayerState::Live);
    assert_eq!(d_main::demosequence, 0);
    doomstat::gameversion = version;
}

/// Send a key to the game: pressed or released.
unsafe fn key(key: c_int, pressed: bool) {
    let event = event_t {
        type_: if pressed {
            EventType::KeyDown
        } else {
            EventType::KeyUp
        },
        data1: key,
        data2: 0,
        data3: 0,
        data4: 0,
    };
    g_game::G_Responder((&raw const event).cast_mut().cast());
}

/// Hold a key while the automap runs for some tics.
unsafe fn hold_on_map(code: c_int, tics: usize) {
    key(code, true);
    (0..tics).for_each(|_| am_map::AM_Ticker());
    key(code, false);
}

/// Draw the automap and return its part of the screen.
unsafe fn automap_picture() -> Vec<u8> {
    am_map::AM_Drawer();
    std::slice::from_raw_parts(i_video::I_VideoBuffer, MAP_WIDTH * 168).to_vec()
}

const MAP_WIDTH: usize = i_video::SCREENWIDTH as usize;

/// Columns of all pixels in the white of the player arrow.
fn arrow_columns(picture: &[u8]) -> Vec<usize> {
    const WHITE: u8 = 209;
    let pixels = picture.iter().enumerate();
    pixels
        .filter(|(_, &color)| color == WHITE)
        .map(|(i, _)| i % MAP_WIDTH)
        .collect()
}

unsafe fn automap_shows_the_level() {
    const ML_MAPPED: i16 = 256;
    const REDS: std::ops::Range<u8> = 176..192; // solid walls
    load(1);
    (0..numlines as usize).for_each(|i| (*lines.add(i)).flags |= ML_MAPPED);

    key(m_controls::key_map_toggle, true);
    assert_ne!(am_map::automapactive, 0);
    am_map::AM_Ticker();
    let start = automap_picture();
    let arrow = arrow_columns(&start);
    assert!(!arrow.is_empty(), "no player arrow");
    assert!(start.iter().any(|c| REDS.contains(c)), "no walls");

    // The arrow grows when zooming in. Zooming out as long gets back to about
    // the same size, and then stops where the whole map is visible.
    hold_on_map(m_controls::key_map_zoomin, 60);
    let near = arrow_columns(&automap_picture());
    assert!(near.len() > 2 * arrow.len(), "zoom in");
    hold_on_map(m_controls::key_map_zoomout, 60);
    let back = arrow_columns(&automap_picture());
    assert!(back.len().abs_diff(arrow.len()) <= 3, "zoom out");
    hold_on_map(m_controls::key_map_zoomout, 500);
    let far = automap_picture();
    hold_on_map(m_controls::key_map_zoomout, 10);
    assert_eq!(automap_picture(), far, "zoom out has a limit");
    assert!(far.iter().any(|c| REDS.contains(c)), "no walls from afar");

    // Moving the view to the right moves the player to the left, by F_PANINC
    // pixels per tic. While the map follows the player, it does not move.
    let left = |picture: &[u8]| *arrow_columns(picture).iter().min().unwrap() as i32;
    hold_on_map(m_controls::key_map_east, 5);
    assert_eq!(automap_picture(), far, "follow mode");
    key(m_controls::key_map_follow, true);
    hold_on_map(m_controls::key_map_east, 5);
    let moved = left(&far) - left(&automap_picture());
    assert!((moved - 5 * am_map::F_PANINC).abs() <= 1, "moved {moved}");
    hold_on_map(m_controls::key_map_west, 5);

    // Marks appear on the map and can be removed again.
    let plain = automap_picture();
    key(m_controls::key_map_mark, true);
    assert_eq!(message(), "Marked Spot 0");
    assert_ne!(automap_picture(), plain, "no mark");
    key(m_controls::key_map_clearmark, true);
    assert_eq!(automap_picture(), plain, "mark still there");

    key(m_controls::key_map_follow, true);
    key(m_controls::key_map_toggle, true);
    assert_eq!(am_map::automapactive, 0);
}

/// The next/previous weapon keys go through all owned weapons in order.
unsafe fn weapon_keys_cycle_through_all_weapons() {
    use Weapon::{Chaingun, Fist, Missile, Pistol, Shotgun};
    load(1);
    let (next, prev) = (b'n'.into(), b'p'.into());
    m_controls::key_nextweapon = next;
    m_controls::key_prevweapon = prev;
    let player = &mut *(&raw mut g_game::players[0]);
    player.weaponowned = [1, 1, 1, 1, 1, 0, 0, 0, 0];
    let mut press = |code: c_int| {
        key(code, true);
        let mut cmd: TiccmdT = std::mem::zeroed();
        g_game::G_BuildTiccmd(&mut cmd, 0);
        player.readyweapon = Weapon::ALL[usize::from((cmd.buttons & 0b11_1000) >> 3)];
        player.pendingweapon = None;
        player.readyweapon
    };
    press(prev);
    assert_eq!(
        [next; 6].map(&mut press),
        [Pistol, Shotgun, Chaingun, Missile, Fist, Pistol]
    );
    assert_eq!(
        [prev; 5].map(&mut press),
        [Fist, Missile, Chaingun, Shotgun, Pistol]
    );
    m_controls::key_nextweapon = 0;
    m_controls::key_prevweapon = 0;
    load(1);
}

unsafe fn turning_starts_slowly() {
    load(1);
    key(m_controls::key_left, true);
    let mut turns = Vec::new();
    for _ in 0..8 {
        let mut cmd = std::mem::zeroed();
        g_game::G_BuildTiccmd(&raw mut cmd, 0);
        turns.push(cmd.angleturn);
    }
    key(m_controls::key_left, false);
    assert_eq!(turns, [320, 320, 320, 320, 320, 640, 640, 640]);
}

/// Running straight ahead is allowed; anything faster is reported.
unsafe fn turbo_is_reported() {
    load(1);
    let (netcmds, gametic) = (d_net::netcmds, d_loop::gametic);
    for (speed, reported) in [(0x32, 0), (0x33, 1)] {
        let mut cmds: [TiccmdT; 4] = std::mem::zeroed();
        cmds[0].forwardmove = speed;
        d_net::netcmds = cmds.as_mut_ptr();
        d_loop::gametic = 1; // not a tic that shows the message
        g_game::turbodetected[0] = 0;
        g_game::G_Ticker();
        assert_eq!(g_game::turbodetected[0], reported, "speed {speed}");
    }
    g_game::turbodetected[0] = 0;
    (d_net::netcmds, d_loop::gametic) = (netcmds, gametic);
}

/// The level keeps the last 32 bodies of respawned players.
unsafe fn old_bodies_disappear() {
    load(1);
    // The living player would block the start spot.
    room::doom::p_mobj::P_RemoveMobj(g_game::players[0].mo.cast());
    let mut start = room::doom::p_setup::playerstarts[0];
    let mut bodies = Vec::new();
    for _ in 0..40 {
        let body = room::doom::p_mobj::P_SpawnMobj(0, 0, 0, MobjType::Misc0); // armor, which does nothing
        g_game::players[0].mo = body.cast();
        bodies.push(body as usize);
        assert_eq!(g_game::G_CheckSpot(0, (&raw mut start).cast()), 1);
    }
    let present: Vec<_> = mobjs().into_iter().map(|m| m as usize).collect();
    let kept: Vec<_> = bodies.iter().map(|b| present.contains(b)).collect();
    assert_eq!(kept, [[false; 8].as_slice(), &[true; 32]].concat());
    load(1);
}

/// A 32-bit product overflowed after 17 hours and stopped the game.
#[test]
fn time_does_not_overflow_in_long_sessions() {
    assert_eq!(room::doom::i_timer::tics_from_ms(1000), 35);
    for hours in [17, 18, 35, 500] {
        assert_eq!(
            room::doom::i_timer::tics_from_ms(hours * 3_600_000),
            hours as c_int * 126_000
        );
    }
}

/// One test, because the engine state is global.
#[test]
fn map_specials() {
    let wad = Path::new(env!("CARGO_MANIFEST_DIR")).join("../doom1.wad");
    let wad = wad.canonicalize().expect("doom1.wad not found");

    // Saves go below the current directory; keep them out of the repository.
    let dir = std::env::temp_dir().join(format!("room-map-specials-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_current_dir(&dir).unwrap();

    let args: Vec<CString> = ["room", "-iwad", wad.to_str().unwrap(), "-nosound", "-nogui"]
        .map(|a| CString::new(a).unwrap())
        .into();
    let mut argv: Vec<*mut c_char> = args.iter().map(|a| a.as_ptr().cast_mut()).collect();
    argv.push(std::ptr::null_mut());

    unsafe {
        d_loop::singletics = 1;
        room::doom::doomgeneric::doomgeneric_Create(args.len() as c_int, argv.as_mut_ptr());

        // Every shareware map must pass the map checks.
        (1..=9).for_each(|map| load(map));
        stairs_raise_every_step();
        crushers_keep_moving();
        lowered_ceilings_finish();
        crushing_floor_moves();
        last_baron_lowers_the_floor();
        zone_reuses_freed_memory();
        zone_frees_long_block_lists();
        let saves = dir.join(".savegame/doom.wad");
        saves_restore_the_game(&saves);
        old_saves_with_rising_stairs_load(&saves);
        skill_zero_has_no_things(&saves);
        big_maps_can_be_saved(&saves);
        failed_save_keeps_the_old_one(&saves);
        sector_sounds_come_from_the_middle();
        players_respawn_facing_any_direction();
        automap_shows_the_level();
        weapon_keys_cycle_through_all_weapons();
        turning_starts_slowly();
        turbo_is_reported();
        old_bodies_disappear();
        players_can_leave_except_in_demos();
        missing_demo4_is_skipped();
    }

    std::env::set_current_dir("/").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
