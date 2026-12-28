# doomgeneric-sys

Test support for the `room` crate, which only uses it as a dev-dependency. The
engine itself is written in Rust and lives in `room/src/doom/`; no C engine code
is compiled here.

- `test_helpers.c` returns constants, enum values and struct sizes from the
  original headers in `../vendor/doomgeneric`. The tests compare them with the
  Rust versions. This is the only C file that is compiled.
- `src/lib.rs` declares these helpers. It also declares `doomgeneric_Create`,
  `doomgeneric_Tick` and `DG_ScreenBuffer`, which are implemented in the `room`
  crate.

Building it needs a C compiler. Set `ASAN=1` to compile the C file with
AddressSanitizer.
