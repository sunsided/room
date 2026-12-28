//! Unit tests for the ported modules.
//!
//! They compare tables and struct layouts with values taken from the C headers,
//! and check pure functions. No original C game function is compiled or called; only
//! `doomgeneric-sys/test_helpers.c` is. Gameplay behaviour is covered by the
//! integration tests in `room/tests/`.

mod g_game_c;
mod harness;
mod hu_stuff_c;
mod map_data_structs;
mod p_enemy_c;
mod p_inter_c;
mod p_maputl_c;
mod r_draw_c;
mod r_things_c;
mod struct_layouts;
mod wrapping_arithmetic;
