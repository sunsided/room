//! Damaged WAD files and savegames must end the program with a clear message.
//!
//! An engine error exits the process, so every case runs in a child process.

#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, CStr, CString};
use std::path::Path;
use std::process::Command;

use room::doom::d_mode::Skill;
use room::doom::d_player::Armor;
use room::doom::g_game;
use room::doom::p_saveg::P_SaveGameFile;

// Platform callbacks the engine expects from its host.
#[no_mangle]
pub extern "C" fn DG_Init() {}
#[no_mangle]
pub extern "C" fn DG_DrawFrame() {}
#[no_mangle]
pub extern "C" fn DG_SleepMs(_ms: u32) {}
#[no_mangle]
pub extern "C" fn DG_GetTicksMs() -> u32 {
    1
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

/// Names the WAD to load in the child process.
const WAD_VARIABLE: &str = "ROOM_TEST_WAD";

/// The armor number that the child process puts into a savegame.
const ARMOR_VARIABLE: &str = "ROOM_TEST_ARMOR";

fn i32_at(wad: &[u8], at: usize) -> usize {
    i32::from_le_bytes(wad[at..at + 4].try_into().unwrap()) as usize
}

fn put(wad: &mut [u8], at: usize, bytes: &[u8]) {
    wad[at..at + bytes.len()].copy_from_slice(bytes);
}

/// Position of the directory entry of lump `name`.
fn entry(wad: &[u8], name: &str) -> usize {
    let mut padded = [0u8; 8];
    padded[..name.len()].copy_from_slice(name.as_bytes());
    (0..i32_at(wad, 4))
        .map(|i| i32_at(wad, 8) + 16 * i)
        .find(|&at| wad[at + 8..at + 16] == padded)
        .unwrap_or_else(|| panic!("no lump {name}"))
}

fn lump(wad: &[u8], name: &str) -> usize {
    i32_at(wad, entry(wad, name))
}

/// The first texture and the first patch that it uses.
fn first_texture_and_patch(wad: &[u8]) -> (usize, usize) {
    let textures = lump(wad, "TEXTURE1");
    let texture = textures + i32_at(wad, textures + 4);
    let index = u16::from_le_bytes([wad[texture + 26], wad[texture + 27]]) as usize;
    let name = &wad[lump(wad, "PNAMES") + 4 + 8 * index..][..8];
    let name = String::from_utf8_lossy(name).to_uppercase();
    (texture, lump(wad, name.trim_end_matches('\0')))
}

type Damage = fn(&mut Vec<u8>);

const CASES: [(&str, Damage, &str); 12] = [
    ("short header", |w| w.truncate(8), "IWAD or PWAD id"),
    (
        // The size of the directory wraps around to 16 bytes.
        "lump count",
        |w| put(w, 4, &0x1000_0001i32.to_le_bytes()),
        "is damaged",
    ),
    (
        "negative lump count",
        |w| put(w, 4, &(-1i32).to_le_bytes()),
        "is damaged",
    ),
    (
        "directory position",
        |w| put(w, 8, &(-16i32).to_le_bytes()),
        "is damaged",
    ),
    ("cut off file", |w| w.truncate(w.len() - 16), "is damaged"),
    (
        "negative lump size",
        |w| {
            let at = entry(w, "PLAYPAL") + 4;
            put(w, at, &(-1i32).to_le_bytes());
        },
        "is damaged",
    ),
    (
        "patch name count",
        |w| {
            let at = lump(w, "PNAMES");
            put(w, at, &0x2000_0000i32.to_le_bytes());
        },
        "PNAMES lump is damaged",
    ),
    (
        "texture count",
        |w| {
            let at = lump(w, "TEXTURE1");
            put(w, at, &(-1i32).to_le_bytes());
        },
        "TEXTURE1 lump is damaged",
    ),
    (
        "texture position",
        |w| {
            let at = lump(w, "TEXTURE1") + 4;
            put(w, at, &(-100i32).to_le_bytes());
        },
        "bad texture directory",
    ),
    (
        "patches in a texture",
        |w| {
            let at = first_texture_and_patch(w).0 + 20;
            put(w, at, &i16::MAX.to_le_bytes());
        },
        "damaged texture",
    ),
    (
        "patch number",
        |w| {
            let at = first_texture_and_patch(w).0 + 26;
            put(w, at, &(-5i16).to_le_bytes());
        },
        "Missing patch",
    ),
    (
        "column position",
        |w| {
            let at = first_texture_and_patch(w).1 + 8;
            put(w, at, &0x7000_0000i32.to_le_bytes());
        },
        "damaged patch",
    ),
];

/// Start the engine with the WAD named by [`WAD_VARIABLE`]. Does nothing when
/// the variable is not set, so a normal test run passes.
#[test]
fn start_engine() {
    let Ok(wad) = std::env::var(WAD_VARIABLE) else {
        return;
    };
    let args = ["room", "-iwad", &wad, "-nosound", "-nogui"].map(|a| CString::new(a).unwrap());
    let mut argv = args.each_ref().map(|a| a.as_ptr().cast_mut());
    unsafe {
        room::doom::d_loop::singletics = true;
        room::doom::doomgeneric::doomgeneric_Create(argv.len() as c_int, argv.as_mut_ptr());
        if let Ok(armor) = std::env::var(ARMOR_VARIABLE) {
            load_save_with_armor(armor.parse().unwrap());
        }
    }
}

/// Save a game, replace the armor number in the file, and load it.
unsafe fn load_save_with_armor(number: u8) {
    g_game::G_InitNew(Some(Skill::Medium), 1, 1);
    let path = CStr::from_ptr(P_SaveGameFile(0)).to_owned();
    let file = path.to_str().unwrap();
    let save = |armor| {
        g_game::players[0].armortype = armor;
        g_game::players[0].message = std::ptr::null_mut(); // it is saved too
        g_game::G_SaveGame(0, c"test".as_ptr());
        g_game::G_DoSaveGame();
        std::fs::read(file).unwrap()
    };

    // Only the armor differs between these two, which shows where it is.
    let (none, mut bytes) = (save(Armor::None), save(Armor::Blue));
    let differences: Vec<usize> = (0..none.len()).filter(|&i| none[i] != bytes[i]).collect();
    let [at] = differences[..] else {
        panic!("the saves differ at {differences:?}");
    };
    bytes[at] = number;
    std::fs::write(file, bytes).unwrap();

    g_game::G_LoadGame(path.as_ptr().cast_mut());
    g_game::G_DoLoadGame();
    assert_eq!(g_game::players[0].armortype as u8, number);
}

#[test]
fn damaged_armor_in_a_save_is_reported() {
    let wad = Path::new(env!("CARGO_MANIFEST_DIR")).join("../doom1.wad");
    let wad = wad.canonicalize().expect("doom1.wad not found");
    let dir = std::env::temp_dir().join(format!("room-damaged-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let refused = (255, "Bad savegame");
    for (armor, (code, message)) in [("1", (0, "")), ("3", refused), ("7", refused)] {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "start_engine", "--nocapture"])
            .env(WAD_VARIABLE, &wad)
            .env(ARMOR_VARIABLE, armor)
            .current_dir(&dir)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(code), "armor {armor}: {errors}");
        assert!(errors.contains(message), "armor {armor}: {errors}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn damaged_wads_are_reported() {
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../doom1.wad");
    let original = std::fs::read(original).expect("doom1.wad not found");
    let root = std::env::temp_dir().join(format!("room-damaged-wads-{}", std::process::id()));

    let undamaged: (&str, Damage, &str) = ("undamaged", |_| (), "");
    for (i, (name, damage, message)) in CASES.into_iter().chain([undamaged]).enumerate() {
        // The engine recognises the game by the file name.
        let dir = root.join(i.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doom1.wad");
        let mut wad = original.clone();
        damage(&mut wad);
        std::fs::write(&path, wad).unwrap();

        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "start_engine", "--nocapture"])
            .env(WAD_VARIABLE, &path)
            .current_dir(&dir)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        let expected_code = if message.is_empty() { 0 } else { 255 };
        assert_eq!(
            output.status.code(),
            Some(expected_code),
            "{name}: {errors}"
        );
        assert!(errors.contains(message), "{name}: {errors}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}
