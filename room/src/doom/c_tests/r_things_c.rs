//! Tests for `r_things.c` — sprite-projection and rendering globals.
//!
//! `r_things.c` manages sprite projection (thing → screen), clipping, and
//! drawing.  The module also initialises the sprite definition table during
//! `R_InitSprites`, which requires the WAD to be loaded.
//!
//! These tests cover:
//!   * Struct layout of `spriteframe_t` (matches r_defs.h)
//!   * Constants derived from the C source (`MINZ`, `BASEYCENTER`)
//!   * Array sizes for `negonearray` and `screenheightarray` (= SCREENWIDTH)

#![allow(non_snake_case)]

use crate::doom::c_ffi;
use crate::doom::i_video::SCREENWIDTH;
use crate::doom::m_fixed::FRACUNIT;
use crate::doom::r_things;

// ---------------------------------------------------------------------------
// Constants derived from r_things.c / r_defs.h
// ---------------------------------------------------------------------------

/// `MINZ` is the nearest depth at which a sprite is projected.
/// C source: `#define MINZ (FRACUNIT*4)`.
#[test]
fn minz_is_four_fracunits() {
    assert_eq!(c_ffi::MINZ, FRACUNIT * 4);
    assert_eq!(c_ffi::MINZ, 4 * 65536);
}

/// `BASEYCENTER` is the pixel row used as the vertical origin for sprite
/// projection.  C source: `#define BASEYCENTER 100`.
#[test]
fn baseycenter_is_100() {
    assert_eq!(c_ffi::BASEYCENTER, 100);
}

// ---------------------------------------------------------------------------
// spriteframe_t layout
// ---------------------------------------------------------------------------

/// The C layout of `spriteframe_t` (r_defs.h) is:
///   boolean rotate  (int,   4 bytes)  at offset  0
///   short   lump[8] (short[8], 16 bytes) at offset  4
///   byte    flip[8] (u8[8],   8 bytes) at offset 20
/// Total: 28 bytes, alignment 4.
#[test]
fn spriteframe_t_size_is_28() {
    assert_eq!(std::mem::size_of::<c_ffi::spriteframe_t>(), 28);
}

/// `spriteframe_t` alignment is 4 (dictated by the leading `int rotate` field).
#[test]
fn spriteframe_t_align_is_4() {
    assert_eq!(std::mem::align_of::<c_ffi::spriteframe_t>(), 4);
}

/// The `lump` field starts at offset 4 (after the 4-byte `rotate` int).
#[test]
fn spriteframe_t_lump_offset_is_4() {
    let frame = c_ffi::spriteframe_t {
        rotate: 0,
        lump: [0; 8],
        flip: [0; 8],
    };
    let base = &frame as *const _ as usize;
    let lump_addr = frame.lump.as_ptr() as usize;
    assert_eq!(lump_addr - base, 4, "lump[] should be at offset 4");
}

/// The `flip` field starts at offset 20 (= 4 + 16).
#[test]
fn spriteframe_t_flip_offset_is_20() {
    let frame = c_ffi::spriteframe_t {
        rotate: 0,
        lump: [0; 8],
        flip: [0; 8],
    };
    let base = &frame as *const _ as usize;
    let flip_addr = frame.flip.as_ptr() as usize;
    assert_eq!(flip_addr - base, 20, "flip[] should be at offset 20");
}

// ---------------------------------------------------------------------------
// Clipping arrays – length == SCREENWIDTH
// ---------------------------------------------------------------------------

/// `negonearray` is `short negonearray[SCREENWIDTH]`; used to initialise the
/// bottom-clip array for psprite rendering.
#[test]
fn negonearray_length_is_screenwidth() {
    unsafe {
        assert_eq!(r_things::negonearray.len(), SCREENWIDTH as usize);
    }
}

/// `screenheightarray` is `short screenheightarray[SCREENWIDTH]`; used to
/// initialise the top-clip array for psprite rendering.
#[test]
fn screenheightarray_length_is_screenwidth() {
    unsafe {
        assert_eq!(r_things::screenheightarray.len(), SCREENWIDTH as usize);
    }
}

// ---------------------------------------------------------------------------
// sprtemp – temporary sprite build buffer
// ---------------------------------------------------------------------------

/// `sprtemp[29]` holds per-frame data while `R_InitSprites` builds sprite
/// definitions.  It must have exactly 29 elements (hard-coded in the C source
/// for the maximum frame count of any sprite, '0' through '\\').
#[test]
fn sprtemp_has_29_elements() {
    unsafe {
        assert_eq!(r_things::sprtemp.len(), 29);
    }
}
