<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.png">
    <img alt="Simona CS 1.6" src="assets/banner-dark.png" height="72">
  </picture>

  <p>Cross-platform Rust internal for Counter-Strike 1.6 (GoldSrc) on Linux and Windows.</p>

  <p>
    <img alt="Rust" src="https://img.shields.io/badge/Rust-2024%20(i686)-1f2328?style=flat&labelColor=0d1117">
    <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/License-MIT-1f2328?style=flat&labelColor=0d1117"></a>
  </p>

  <img alt="In-game overlay and ESP preview" src="assets/preview.jpg" width="840">
</div>

## Overview

- **Combat**: Legit Aimbot, Triggerbot, RCS, Silent Aim, Ragebot, Anti-Aim, FakeLag, Backtrack.
- **Visuals**: ESP with drag-and-drop preview, Chams, OOF Arrows, Sound ESP, Trails, Nightmode, World Fog, Skybox Changer, Thirdperson, Viewmodel Offset.
- **Movement**: Bhop, Air Strafer, Fast Run, Double Duck, JumpBug.
- **HUD & Configs**: Watermark, Keybinds, Spectators, Bomb Timer ([`simona-ui`](https://github.com/simonahq/simona-ui)), configs in `~/.simona/cs-1-6`.

## Build

Requires Rust with `i686-unknown-linux-gnu` (and `i686-pc-windows-msvc` + `cargo-xwin` for Windows cross-compilation):

```sh
# Linux (.so -> dist/libsimona_cs16.so)
cargo xtask build linux

# Windows (.dll -> dist/simona_cs16.dll)
cargo xtask build windows

# Tests & lints
cargo test --workspace --target i686-unknown-linux-gnu
cargo clippy --workspace --all-targets --target i686-unknown-linux-gnu -- -D warnings
```

## Injection

Requires binaries from [`theremila/Lancet`](https://github.com/theremila/Lancet) placed next to the script:

- **Linux / Proton**: `lancet` + `./inject.sh`
- **Windows**: `lancet32.exe` + `inject.bat`

## License

[MIT License](LICENSE)
