# room

<div align="center">
  <img src=".readme/room.png" alt="room screenshot" />
</div>

The classic DOOM engine in Rust: a complete port of
[doomgeneric](https://github.com/ozkl/doomgeneric), with
[winit](https://github.com/rust-windowing/winit) for the window,
[wgpu](https://github.com/gfx-rs/wgpu) for the picture and
[rodio](https://github.com/RustAudio/rodio) for the sound.

No C engine code is left. The Rust code still follows the C original closely, so
it is not idiomatic yet. Contributions are welcome.

## Quick start

You need:

- [Git LFS](https://git-lfs.com/), because the game data and the soundfont are
  stored with it. GitHub's "Download ZIP" does not contain them.
- A recent stable Rust toolchain (at least 1.87).
- A C compiler, which builds a small helper for the tests.
- On Linux, the ALSA headers: `sudo apt install pkg-config libasound2-dev`.

```bash
git lfs install
git clone https://github.com/sunsided/room.git
cd room
cargo run --release
```

This starts the shareware episode, which is included. To play another game, pass
its WAD file:

```bash
cargo run --release -- -iwad /path/to/doom.wad
```

## Options

Everything after `--` goes to the game. With [Task](https://taskfile.dev), use
`task run -- <options>`.

| Option | Effect |
|--------|--------|
| `-iwad <file>` | Play this WAD file |
| `-fullscreen` | Fill the screen; the picture keeps its shape |
| `-warp <episode> <map>` | Start on this map |
| `-skill <1-5>` | Set the difficulty |
| `-sf2 <file>` | Use another soundfont for the music |
| `-nomusic`, `-nosfx`, `-nosound` | Turn off music, effects or both |

## Controls

| Action | Keyboard | Mouse |
|--------|----------|-------|
| Move forward and back | Up and Down, or `W` and `S` | Move it, or hold the middle button |
| Turn | Left and Right | Move it |
| Step sideways | `A` and `D`, `,` and `.`, or Alt with Left and Right | Hold the right button and move |
| Fire | Ctrl | Left button |
| Open doors, press switches | Space | |
| Run | Shift | |
| Menu | Esc | |

Esc also releases the mouse. Click into the window to capture it again.

## Music

The music is synthesised by
[rustysynth](https://github.com/sinshu/rustysynth) with the bundled
[SC-55 soundfont](https://github.com/GuihongWang/SC55Soundfont).

A good free alternative is
[GeneralUser GS](https://github.com/mrbumpy409/GeneralUser-GS), which follows
Roland's GS standard. Download `GeneralUser-GS.sf2` from there and pass it to the
game:

```bash
cargo run --release -- -sf2 /path/to/GeneralUser-GS.sf2
```

Any other General MIDI soundfont in `.sf2` format should work as well.

## Saved games

Each game has its own folder below the current directory, for example
`.savegame/doom.wad/`, which the shareware episode uses too. Older versions kept
all saves directly in `.savegame/`; move those `doomsav*.dsg` files into the
folder of the game they belong to.

## Known limitations

- Settings such as volume and screen size are reset at every start, and keys
  cannot be changed.
- There is no multiplayer and no joystick support.
- Only the shareware episode is tested regularly.

## Development

| Path | Content |
|------|---------|
| `room/src/doom/` | The engine, one module per original `.c` file |
| `room/src/platform/`, `main.rs`, `gpu.rs` | Window, input and rendering |
| `room/src/audio/` | Sound effects and music |
| `room/tests/` | Tests that run the engine with the shareware WAD |
| `doomgeneric-sys/` | C helper for the struct layout tests |
| `vendor/doomgeneric/` | The original C source, for reference |

`cargo test` runs all tests. One of them replays a demo and compares it with a
recording made by the Rust version. The C engine is not compiled, so no test
compares the two directly.

[AGENTS.md](AGENTS.md) covers memory debugging and how to generate a c2rust
translation for comparison.

## License

The code is licensed under the [GPL-2.0](LICENSE-GPL-2.0). Two bundled files
have their own terms:

- `doom1.wad` is the unmodified Doom shareware data, copyright id Software, and
  is included under the shareware terms. The full games are not included and may
  not be redistributed.
- The SC-55 soundfont has no declared license, and its samples come from a Roland
  device. See [its README](soundfonts/SC55Soundfont-1.2b/README.md) before you
  redistribute it.
