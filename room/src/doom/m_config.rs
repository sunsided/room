//! Rust port of vendor/doomgeneric/m_config.c.
//!
//! Configuration-file interface: binds a static table of named variables to
//! locations in memory and, in the original C, loads / saves them to disk. The variable tables are organised into two
//! collections - `doom_defaults` (the vanilla `.cfg` settings) and
//! `extra_defaults` (chocolate-doom extensions).
//!
//! Notable port-level differences vs. the C source:
//! - The disk I/O code is guarded by `ORIGCODE` upstream and is also a
//!   no-op here; [`M_SaveDefaults`] and [`M_LoadDefaults`] still set up
//!   filenames but do not actually parse or write `.cfg` files.
//! - The Windows-only `GetDefaultConfigDir` resolution paths are skipped;
//!   `GetDefaultConfigDir` always returns `"."`.
//! - Variable definitions are encoded as a `const fn cfg(...)` helper in
//!   place of the C `CONFIG_VARIABLE_*` macros.

#![allow(non_upper_case_globals, non_snake_case, static_mut_refs)]
#![allow(clippy::manual_c_str_literals)]

use crate::i_error;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr;

/// Type tag for a configuration variable.
///
/// Mirrors the C `default_type_t` enum (`DEFAULT_INT`, `DEFAULT_INT_HEX`,
/// `DEFAULT_STRING`, `DEFAULT_FLOAT`, `DEFAULT_KEY`). Only recorded for
/// now, as no config file is read or written.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum DefaultType {
    /// Decimal integer (also accepts `0x` hex when read from disk).
    Int = 0,
    /// Hexadecimal integer (display form `0x...`).
    IntHex,
    /// Heap-allocated null-terminated string.
    String,
    /// Single-precision float number.
    Float,
    /// DOS scancode in the file, internal key code in memory.
    Key,
}

/// Description of a single configuration variable.
///
/// Mirrors the C `default_t` struct, without the fields for reading a file.
#[repr(C)]
struct Default {
    /// Variable name, e.g. `"key_fire\0"`; pointers into `'static` byte
    /// literals supplied by the `cfg` helper.
    name: *const c_char,
    /// Pointer to the in-memory location set by [`M_BindVariable`].
    /// NULL until binding.
    location: *mut c_void,
    /// Data type stored at `location`.
    ty: DefaultType,
}

/// A named group of `Default` entries shared by a single config file.
///
/// Mirrors the C `default_collection_t` struct.
struct DefaultCollection {
    /// Pointer to the first entry of an array of `numdefaults` `Default`s.
    defaults: *mut Default,
    /// Number of entries in the `defaults` array.
    numdefaults: c_int,
    /// Filename used by [`M_LoadDefaults`] / [`M_SaveDefaults`]. NULL until
    /// set, and never freed.
    filename: *mut c_char,
}

/// Construct a `Default` from a NUL-terminated name literal and a type tag.
///
/// `const`-evaluated so the static variable tables below can be declared at
/// module level. Replaces the C `CONFIG_VARIABLE_*` macros.
const fn cfg(name: &'static [u8], ty: DefaultType) -> Default {
    Default {
        name: name.as_ptr() as *const c_char,
        location: ptr::null_mut(),
        ty,
    }
}

extern "C" {
    /// libc `printf`: used for the boot-time status messages.
    fn printf(fmt: *const c_char, ...) -> c_int;
    /// libc `strcmp`: compare two C strings.
    fn strcmp(a: *const c_char, b: *const c_char) -> c_int;
    /// libc `malloc`: used by `GetDefaultConfigDir`.
    fn malloc(n: usize) -> *mut c_void;
}

use crate::doom::m_argv::arg_value;

/// Global configuration directory (mirrors C `char *configdir`).
///
/// Initialised by [`M_SetConfigDir`] from the command line or from
/// `GetDefaultConfigDir`. Read by [`M_LoadDefaults`] and
/// [`M_GetSaveGameDir`]. Exposed with C linkage because legacy C call sites
/// read it directly.
#[no_mangle]
pub static mut configdir: *mut c_char = ptr::null_mut();

/// Filename component for the main `.cfg` file (e.g. `"default.cfg"`).
/// Set by [`M_SetConfigFilenames`].
static mut default_main_config: *mut c_char = ptr::null_mut();
/// Filename component for the extra (chocolate-doom) `.cfg` file. Set by
/// [`M_SetConfigFilenames`].
static mut default_extra_config: *mut c_char = ptr::null_mut();

/// Static table backing the vanilla `doom_defaults` collection.
///
/// Order and names are kept verbatim from the C source so that on-disk
/// `.cfg` files remain compatible. Entries become live once
/// [`M_BindVariable`] attaches a memory location.
static mut DOOM_DEFAULTS_LIST: [Default; 76] = [
    cfg(b"mouse_sensitivity\0", DefaultType::Int),
    cfg(b"sfx_volume\0", DefaultType::Int),
    cfg(b"music_volume\0", DefaultType::Int),
    cfg(b"show_talk\0", DefaultType::Int),
    cfg(b"voice_volume\0", DefaultType::Int),
    cfg(b"show_messages\0", DefaultType::Int),
    cfg(b"key_right\0", DefaultType::Key),
    cfg(b"key_left\0", DefaultType::Key),
    cfg(b"key_up\0", DefaultType::Key),
    cfg(b"key_down\0", DefaultType::Key),
    cfg(b"key_strafeleft\0", DefaultType::Key),
    cfg(b"key_straferight\0", DefaultType::Key),
    cfg(b"key_useHealth\0", DefaultType::Key),
    cfg(b"key_jump\0", DefaultType::Key),
    cfg(b"key_flyup\0", DefaultType::Key),
    cfg(b"key_flydown\0", DefaultType::Key),
    cfg(b"key_flycenter\0", DefaultType::Key),
    cfg(b"key_lookup\0", DefaultType::Key),
    cfg(b"key_lookdown\0", DefaultType::Key),
    cfg(b"key_lookcenter\0", DefaultType::Key),
    cfg(b"key_invquery\0", DefaultType::Key),
    cfg(b"key_mission\0", DefaultType::Key),
    cfg(b"key_invPop\0", DefaultType::Key),
    cfg(b"key_invKey\0", DefaultType::Key),
    cfg(b"key_invHome\0", DefaultType::Key),
    cfg(b"key_invEnd\0", DefaultType::Key),
    cfg(b"key_invleft\0", DefaultType::Key),
    cfg(b"key_invright\0", DefaultType::Key),
    cfg(b"key_invLeft\0", DefaultType::Key),
    cfg(b"key_invRight\0", DefaultType::Key),
    cfg(b"key_useartifact\0", DefaultType::Key),
    cfg(b"key_invUse\0", DefaultType::Key),
    cfg(b"key_invDrop\0", DefaultType::Key),
    cfg(b"key_lookUp\0", DefaultType::Key),
    cfg(b"key_lookDown\0", DefaultType::Key),
    cfg(b"key_fire\0", DefaultType::Key),
    cfg(b"key_use\0", DefaultType::Key),
    cfg(b"key_strafe\0", DefaultType::Key),
    cfg(b"key_speed\0", DefaultType::Key),
    cfg(b"use_mouse\0", DefaultType::Int),
    cfg(b"mouseb_fire\0", DefaultType::Int),
    cfg(b"mouseb_strafe\0", DefaultType::Int),
    cfg(b"mouseb_forward\0", DefaultType::Int),
    cfg(b"mouseb_jump\0", DefaultType::Int),
    cfg(b"use_joystick\0", DefaultType::Int),
    cfg(b"joyb_fire\0", DefaultType::Int),
    cfg(b"joyb_strafe\0", DefaultType::Int),
    cfg(b"joyb_use\0", DefaultType::Int),
    cfg(b"joyb_speed\0", DefaultType::Int),
    cfg(b"joyb_jump\0", DefaultType::Int),
    cfg(b"screenblocks\0", DefaultType::Int),
    cfg(b"screensize\0", DefaultType::Int),
    cfg(b"detaillevel\0", DefaultType::Int),
    cfg(b"snd_channels\0", DefaultType::Int),
    cfg(b"snd_musicdevice\0", DefaultType::Int),
    cfg(b"snd_sfxdevice\0", DefaultType::Int),
    cfg(b"snd_sbport\0", DefaultType::Int),
    cfg(b"snd_sbirq\0", DefaultType::Int),
    cfg(b"snd_sbdma\0", DefaultType::Int),
    cfg(b"snd_mport\0", DefaultType::Int),
    cfg(b"usegamma\0", DefaultType::Int),
    cfg(b"savedir\0", DefaultType::String),
    cfg(b"messageson\0", DefaultType::Int),
    cfg(b"back_flat\0", DefaultType::String),
    cfg(b"nickname\0", DefaultType::String),
    cfg(b"chatmacro0\0", DefaultType::String),
    cfg(b"chatmacro1\0", DefaultType::String),
    cfg(b"chatmacro2\0", DefaultType::String),
    cfg(b"chatmacro3\0", DefaultType::String),
    cfg(b"chatmacro4\0", DefaultType::String),
    cfg(b"chatmacro5\0", DefaultType::String),
    cfg(b"chatmacro6\0", DefaultType::String),
    cfg(b"chatmacro7\0", DefaultType::String),
    cfg(b"chatmacro8\0", DefaultType::String),
    cfg(b"chatmacro9\0", DefaultType::String),
    cfg(b"comport\0", DefaultType::Int),
];

/// Collection wrapper around [`DOOM_DEFAULTS_LIST`] for the vanilla config
/// file. Mirrors C `static default_collection_t doom_defaults`.
static mut doom_defaults: DefaultCollection = DefaultCollection {
    defaults: unsafe { &mut DOOM_DEFAULTS_LIST as *mut _ },
    numdefaults: 76,
    filename: ptr::null_mut(),
};

/// Static table backing the chocolate-doom `extra_defaults` collection.
///
/// Holds the extended (non-vanilla) settings - video, joystick, mouse and
/// extra key bindings. Order matches the C source.
static mut EXTRA_DEFAULTS_LIST: [Default; 119] = [
    cfg(b"graphical_startup\0", DefaultType::Int),
    cfg(b"autoadjust_video_settings\0", DefaultType::Int),
    cfg(b"fullscreen\0", DefaultType::Int),
    cfg(b"aspect_ratio_correct\0", DefaultType::Int),
    cfg(b"startup_delay\0", DefaultType::Int),
    cfg(b"screen_width\0", DefaultType::Int),
    cfg(b"screen_height\0", DefaultType::Int),
    cfg(b"screen_bpp\0", DefaultType::Int),
    cfg(b"grabmouse\0", DefaultType::Int),
    cfg(b"novert\0", DefaultType::Int),
    cfg(b"mouse_acceleration\0", DefaultType::Float),
    cfg(b"mouse_threshold\0", DefaultType::Int),
    cfg(b"snd_samplerate\0", DefaultType::Int),
    cfg(b"snd_cachesize\0", DefaultType::Int),
    cfg(b"snd_maxslicetime_ms\0", DefaultType::Int),
    cfg(b"snd_musiccmd\0", DefaultType::String),
    cfg(b"opl_io_port\0", DefaultType::IntHex),
    cfg(b"show_endoom\0", DefaultType::Int),
    cfg(b"png_screenshots\0", DefaultType::Int),
    cfg(b"vanilla_savegame_limit\0", DefaultType::Int),
    cfg(b"vanilla_demo_limit\0", DefaultType::Int),
    cfg(b"vanilla_keyboard_mapping\0", DefaultType::Int),
    cfg(b"video_driver\0", DefaultType::String),
    cfg(b"window_position\0", DefaultType::String),
    cfg(b"joystick_index\0", DefaultType::Int),
    cfg(b"joystick_x_axis\0", DefaultType::Int),
    cfg(b"joystick_x_invert\0", DefaultType::Int),
    cfg(b"joystick_y_axis\0", DefaultType::Int),
    cfg(b"joystick_y_invert\0", DefaultType::Int),
    cfg(b"joystick_strafe_axis\0", DefaultType::Int),
    cfg(b"joystick_strafe_invert\0", DefaultType::Int),
    cfg(b"joystick_physical_button0\0", DefaultType::Int),
    cfg(b"joystick_physical_button1\0", DefaultType::Int),
    cfg(b"joystick_physical_button2\0", DefaultType::Int),
    cfg(b"joystick_physical_button3\0", DefaultType::Int),
    cfg(b"joystick_physical_button4\0", DefaultType::Int),
    cfg(b"joystick_physical_button5\0", DefaultType::Int),
    cfg(b"joystick_physical_button6\0", DefaultType::Int),
    cfg(b"joystick_physical_button7\0", DefaultType::Int),
    cfg(b"joystick_physical_button8\0", DefaultType::Int),
    cfg(b"joystick_physical_button9\0", DefaultType::Int),
    cfg(b"joyb_strafeleft\0", DefaultType::Int),
    cfg(b"joyb_straferight\0", DefaultType::Int),
    cfg(b"joyb_menu_activate\0", DefaultType::Int),
    cfg(b"joyb_prevweapon\0", DefaultType::Int),
    cfg(b"joyb_nextweapon\0", DefaultType::Int),
    cfg(b"mouseb_strafeleft\0", DefaultType::Int),
    cfg(b"mouseb_straferight\0", DefaultType::Int),
    cfg(b"mouseb_use\0", DefaultType::Int),
    cfg(b"mouseb_backward\0", DefaultType::Int),
    cfg(b"mouseb_prevweapon\0", DefaultType::Int),
    cfg(b"mouseb_nextweapon\0", DefaultType::Int),
    cfg(b"dclick_use\0", DefaultType::Int),
    cfg(b"key_pause\0", DefaultType::Key),
    cfg(b"key_menu_activate\0", DefaultType::Key),
    cfg(b"key_menu_up\0", DefaultType::Key),
    cfg(b"key_menu_down\0", DefaultType::Key),
    cfg(b"key_menu_left\0", DefaultType::Key),
    cfg(b"key_menu_right\0", DefaultType::Key),
    cfg(b"key_menu_back\0", DefaultType::Key),
    cfg(b"key_menu_forward\0", DefaultType::Key),
    cfg(b"key_menu_confirm\0", DefaultType::Key),
    cfg(b"key_menu_abort\0", DefaultType::Key),
    cfg(b"key_menu_help\0", DefaultType::Key),
    cfg(b"key_menu_save\0", DefaultType::Key),
    cfg(b"key_menu_load\0", DefaultType::Key),
    cfg(b"key_menu_volume\0", DefaultType::Key),
    cfg(b"key_menu_detail\0", DefaultType::Key),
    cfg(b"key_menu_qsave\0", DefaultType::Key),
    cfg(b"key_menu_endgame\0", DefaultType::Key),
    cfg(b"key_menu_messages\0", DefaultType::Key),
    cfg(b"key_menu_qload\0", DefaultType::Key),
    cfg(b"key_menu_quit\0", DefaultType::Key),
    cfg(b"key_menu_gamma\0", DefaultType::Key),
    cfg(b"key_spy\0", DefaultType::Key),
    cfg(b"key_menu_incscreen\0", DefaultType::Key),
    cfg(b"key_menu_decscreen\0", DefaultType::Key),
    cfg(b"key_menu_screenshot\0", DefaultType::Key),
    cfg(b"key_map_toggle\0", DefaultType::Key),
    cfg(b"key_map_north\0", DefaultType::Key),
    cfg(b"key_map_south\0", DefaultType::Key),
    cfg(b"key_map_east\0", DefaultType::Key),
    cfg(b"key_map_west\0", DefaultType::Key),
    cfg(b"key_map_zoomin\0", DefaultType::Key),
    cfg(b"key_map_zoomout\0", DefaultType::Key),
    cfg(b"key_map_maxzoom\0", DefaultType::Key),
    cfg(b"key_map_follow\0", DefaultType::Key),
    cfg(b"key_map_grid\0", DefaultType::Key),
    cfg(b"key_map_mark\0", DefaultType::Key),
    cfg(b"key_map_clearmark\0", DefaultType::Key),
    cfg(b"key_weapon1\0", DefaultType::Key),
    cfg(b"key_weapon2\0", DefaultType::Key),
    cfg(b"key_weapon3\0", DefaultType::Key),
    cfg(b"key_weapon4\0", DefaultType::Key),
    cfg(b"key_weapon5\0", DefaultType::Key),
    cfg(b"key_weapon6\0", DefaultType::Key),
    cfg(b"key_weapon7\0", DefaultType::Key),
    cfg(b"key_weapon8\0", DefaultType::Key),
    cfg(b"key_prevweapon\0", DefaultType::Key),
    cfg(b"key_nextweapon\0", DefaultType::Key),
    cfg(b"key_arti_all\0", DefaultType::Key),
    cfg(b"key_arti_health\0", DefaultType::Key),
    cfg(b"key_arti_poisonbag\0", DefaultType::Key),
    cfg(b"key_arti_blastradius\0", DefaultType::Key),
    cfg(b"key_arti_teleport\0", DefaultType::Key),
    cfg(b"key_arti_teleportother\0", DefaultType::Key),
    cfg(b"key_arti_egg\0", DefaultType::Key),
    cfg(b"key_arti_invulnerability\0", DefaultType::Key),
    cfg(b"key_message_refresh\0", DefaultType::Key),
    cfg(b"key_demo_quit\0", DefaultType::Key),
    cfg(b"key_multi_msg\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer1\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer2\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer3\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer4\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer5\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer6\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer7\0", DefaultType::Key),
    cfg(b"key_multi_msgplayer8\0", DefaultType::Key),
];

/// Collection wrapper around [`EXTRA_DEFAULTS_LIST`] for the extended
/// chocolate-doom config file. Mirrors C `static default_collection_t
/// extra_defaults`.
static mut extra_defaults: DefaultCollection = DefaultCollection {
    defaults: unsafe { &mut EXTRA_DEFAULTS_LIST as *mut _ },
    numdefaults: 119,
    filename: ptr::null_mut(),
};

/// Linear search for the entry named `name` in a [`DefaultCollection`].
///
/// Returns a raw pointer to the matching entry or NULL if no match exists.
/// Mirrors C `SearchCollection`.
///
/// # Safety
///
/// `collection` must point to a valid, initialised [`DefaultCollection`].
/// `name` must be a valid NUL-terminated C string.
unsafe fn search_collection(
    collection: *const DefaultCollection,
    name: *const c_char,
) -> *mut Default {
    let collection = &*collection;
    for i in 0..collection.numdefaults {
        let def = collection.defaults.add(i as usize);
        if strcmp(name, (*def).name) == 0 {
            return def;
        }
    }
    ptr::null_mut()
}

/// Find the named entry in either the main or extra collection.
///
/// Searches [`doom_defaults`] first and falls back to [`extra_defaults`];
/// aborts via [`crate::i_error!`] if no match is found (an unknown
/// configuration variable is a fatal programming error). Mirrors C
/// `GetDefaultForName`.
///
/// # Safety
///
/// `name` must be a valid NUL-terminated C string.
unsafe fn get_default_for_name(name: *const c_char) -> *mut Default {
    let mut result = search_collection(&doom_defaults, name);
    if result.is_null() {
        result = search_collection(&extra_defaults, name);
    }
    if result.is_null() {
        i_error!(
            "Unknown configuration variable: '{}'",
            std::ffi::CStr::from_ptr(name).to_string_lossy()
        );
    }
    result
}

/// Record the default `.cfg` filenames used by [`M_LoadDefaults`].
///
/// Mirrors C `M_SetConfigFilenames`. Stores the pointers without copying;
/// the caller owns the underlying buffers and must keep them alive for the
/// remainder of the program.
#[no_mangle]
pub extern "C" fn M_SetConfigFilenames(main_config: *mut c_char, extra_config: *mut c_char) {
    unsafe {
        default_main_config = main_config;
        default_extra_config = extra_config;
    }
}

/// Write configuration to disk - no-op on this port.
///
/// In the C source the body of `SaveDefaultCollection` is gated behind
/// `#if ORIGCODE`, which is undefined in the chocolate-doom build used
/// here, so the original is also a no-op at runtime.
#[no_mangle]
pub extern "C" fn M_SaveDefaults() {
    // No-op: ORIGCODE is undefined, so the file-I/O body is never compiled
    // in the original C either.
}

/// Joins two C strings into a new one that is never freed.
unsafe fn join(a: *const c_char, b: *const c_char) -> *mut c_char {
    let bytes = [CStr::from_ptr(a).to_bytes(), CStr::from_ptr(b).to_bytes()].concat();
    CString::new(bytes).unwrap().into_raw()
}

/// Compute filenames for the main/extra config files and announce them.
///
/// Mirrors C `M_LoadDefaults` up to (but not including) the actual file
/// parsing step (`LoadDefaultCollection`), which is itself gated by
/// `ORIGCODE` and so is a no-op upstream. `-config` and `-extraconfig`
/// command-line flags override the default filename construction. The
/// resulting filenames are stored in `doom_defaults.filename` and
/// `extra_defaults.filename` for any future call to [`M_SaveDefaults`].
#[no_mangle]
pub extern "C" fn M_LoadDefaults() {
    unsafe {
        if let Some(name) = arg_value("-config") {
            doom_defaults.filename = name.as_ptr().cast_mut();
            printf(c"\tdefault file: %s\n".as_ptr(), doom_defaults.filename);
        } else {
            doom_defaults.filename = join(configdir, default_main_config);
        }

        printf(c"saving config in %s\n".as_ptr(), doom_defaults.filename);

        if let Some(name) = arg_value("-extraconfig") {
            extra_defaults.filename = name.as_ptr().cast_mut();
            printf(
                c"        extra configuration file: %s\n".as_ptr(),
                extra_defaults.filename,
            );
        } else {
            extra_defaults.filename = join(configdir, default_extra_config);
        }

        // No-ops because ORIGCODE is undefined
        let _ = &doom_defaults;
        let _ = &extra_defaults;
    }
}

/// Bind the named configuration variable to a memory `location`.
///
/// After binding, [`M_LoadDefaults`] (and the chocolate-doom config UI)
/// can read and write the value at the supplied pointer. Aborts via
/// `I_Error` if the name is unknown. Mirrors C `M_BindVariable`.
#[no_mangle]
pub extern "C" fn M_BindVariable(name: *mut c_char, location: *mut c_void) {
    unsafe {
        let variable = get_default_for_name(name as *const c_char);
        (*variable).location = location;
    }
}

/// Return a fresh malloc'd `"."` string as the fallback configuration
/// directory.
///
/// Used when [`M_SetConfigDir`] is called with NULL. The C source has
/// elaborate per-platform discovery; this port keeps only the
/// "current directory" fallback. The returned pointer must be freed by
/// the caller (or, in practice, leaks for the lifetime of the program).
///
/// # Safety
///
/// Relies on libc `malloc` succeeding; the result is not null-checked,
/// matching the C source.
unsafe fn GetDefaultConfigDir() -> *mut c_char {
    let result = malloc(2) as *mut c_char;
    *result = b'.' as c_char;
    *result.offset(1) = 0;
    result
}

/// Create the directory `path`. Errors are ignored: usually it already exists,
/// and otherwise saving reports the problem.
fn make_directory(path: &str) {
    let _ = std::fs::create_dir(path);
}

/// Set the global [`configdir`] and create the directory if needed.
///
/// Passing NULL falls back to `GetDefaultConfigDir`. A non-empty path is
/// echoed to the console. The path is created (recursive parents are NOT
/// created - matches C semantics) via [`make_directory`]. Mirrors C
/// `M_SetConfigDir`.
#[no_mangle]
pub extern "C" fn M_SetConfigDir(dir: *mut c_char) {
    unsafe {
        if !dir.is_null() {
            configdir = dir;
        } else {
            configdir = GetDefaultConfigDir();
        }

        if strcmp(configdir, c"".as_ptr()) != 0 {
            printf(
                c"Using %s for configuration and saves\n".as_ptr(),
                configdir,
            );
        }

        make_directory(&CStr::from_ptr(configdir).to_string_lossy());
    }
}

/// Compute and create the directory used to store save games.
///
/// Returns a path of the form
/// `"<configdir>/.savegame/<iwadname>/"`, so games do not share save slots.
/// Returns an empty string if `configdir` is empty (Windows-style "no config
/// dir" mode). The string is never freed.
///
/// Older versions kept all saves directly in `.savegame/`. Which game those
/// belong to is unknown, so they are left alone and only reported.
pub fn M_GetSaveGameDir(iwadname: &CStr) -> *mut c_char {
    let config = unsafe { CStr::from_ptr(configdir) }.to_string_lossy();
    if config.is_empty() {
        return CString::default().into_raw();
    }
    let top = format!("{config}/.savegame/");
    make_directory(&top);
    let dir = format!("{top}{}/", iwadname.to_string_lossy());
    make_directory(&dir);

    println!("Using {dir} for savegames");
    if (0..8).any(|slot| std::path::Path::new(&format!("{top}doomsav{slot}.dsg")).exists()) {
        println!("Saves from an older version found in {top}. Move them to {dir} to use them.");
    }
    CString::new(dir).unwrap().into_raw()
}
