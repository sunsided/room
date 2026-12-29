//! Damaged WAD files must end the program with a clear message.
//!
//! An engine error exits the process, so every case runs in a child process.

#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, CString};
use std::path::Path;
use std::process::Command;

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
    }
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
