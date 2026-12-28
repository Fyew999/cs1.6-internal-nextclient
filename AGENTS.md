# simona-cs16 — Architecture, Code Quality & Offset Rules (`AGENTS.md`)

This document is mandatory for all agents and contributors working on `simona-cs16`.
Layer violations, duplicated logic, sloppy/monolithic code, speculative offsets, and non-technical comments are **strictly forbidden**.

---

## 1. Layered Architecture (Strict DAG)

```text
linux/  &  windows/   (Pure OS primitives ONLY: memory, modules, GL/SDL/WGL, input)
          |
       system/        (OS-agnostic facade: memory/InlineDetour, platform, input, gl)
          |
    core/offsets.rs   (SINGLE source of truth: all ABI offsets, patterns, symbol resolution)
          |
        sdk/          (GoldSrc ABI structs & safe wrappers — ZERO hardcoded hex offsets)
          |
       hooks/         (Detours & dispatchers: create_move, studio, calc_refdef, ...)
          |
      features/       (Feature logic: aimbot, ragebot, esp, movement, visuals, ...)
          |
        ui/           (Menu & HUD — 100% built on simona-ui widgets & registry)
```

### Hard Layer Rules
- **`linux/`, `windows/`, `system/`**: zero game logic. These modules know nothing about `CL_CreateMove`, `pmove`, `gEngfuncs`, `cl_entity_s`, or CS 1.6. They provide only `make_rwx`, `restore_prot`, `alloc_exec`, `free_exec`, `flush_icache`, `InlineDetour`, `find_module_base`, `find_export`, `module_bytes`, `configs_dir`, render hooks, and input.
- **`core/offsets.rs`**: the ONLY file allowed to hold ABI struct field/vtable offsets (`pub mod cl_entity`, `pub mod extra_info`, `pub mod engine`, `pub mod pmove`, `pub mod local_state`, etc.) and signature patterns (`AddrSig`).
- **`sdk/`**: `#[repr(C)]` types (backed by `size_of`/`offset_of!` tests), bitflags, and safe wrappers sourcing all offsets from `crate::core::offsets::*`.
- **`features/` & `hooks/`**: ZERO `#[cfg(target_os = ...)]`. Every feature and hook must compile and run identically on both Linux i686 and Windows i686.
- **`config/`**: strongly typed structs (`BoolFeature`, `NumberFeature`, `HudConfig`, `EspConfig`, etc.) stored behind `Arc<Config>` with heap-backed per-weapon `Vec` profiles (keeping stack frames small). Zero string-keyed `HashMap`/`BTreeMap` lookups on hot paths. Zero `#[cfg(target_os = ...)]` — delegate OS paths to `system::platform`.
- **`ui/`**: no raw `imgui` widgets (`ui.checkbox`, `ui.text_disabled`, etc.) in menu panels. Use `simona-ui` components (`Window`, `Frame`, `Navigation`, `CollapsibleSection`, `BoolSetting`, `MultiBoolSetting`, `SliderSetting`, `ColorSetting`, `ModeSetting`, `TextFieldSetting`, `Watermark`, `HudContainer`, `TimerWidget`, `DndBoard`, `SettingsWindow`, `NotificationManager`) and `ui/registry.rs`.
- **`#[allow(dead_code)]`**: never blanket-allow dead code on modules (`features`, `hooks`, `core`). Delete unused code instead of silencing warnings.

---

## 2. Code Quality, Zero Duplication & Blazing-Fast Performance

- **Zero logic duplication**: never copy-paste inline detour boilerplate, math helpers, targeting scans, or UI row wiring. Extract shared primitives (e.g. `system::memory::InlineDetour`, `core::silent_angles::SilentAngles`, `features::targeting`, `ui::registry::SectionList`, `Vec3::cross`).
- **No monolithic files or god-functions**: keep functions focused, flat, and readable. Split distinct responsibilities into small, pure, testable helpers.
- **Zero-overhead hot paths**: `CL_CreateMove`, `V_CalcRefdef`, `StudioDrawPlayer`, `HUD_DrawTransparentTriangles`, and `render_frame` execute hundreds of times per second:
  - Avoid unnecessary per-frame heap allocations (`Vec`, `String`, `format!`) and redundant full-`Config` clones in hot loops; reuse scratch buffers or stack arrays where practical.
  - Never scan module memory (`Offsets::resolve_all()`) on every frame; resolve once and only retry when a required module (`client`) is not yet loaded with bounded backoff.
  - Pass `&Offsets` into hook `install(offsets: &Offsets)` functions instead of re-resolving per hook.
  - Keep stack frames small (never place multi-kilobyte arrays/structs on the stack in i686 hooks).
  - Never hold a `Mutex` across engine callbacks, GL draws, or nested hook invocations (deadlock hazard).
- **Comments & documentation**:
  - Write comments in **concise, dry, technical English** explaining *why* (invariants, ABI layout, engine quirks, safety preconditions), never *what* obvious code does.
  - Delete noisy, conversational, promotional, emphatic (`!`), or redundant comments.
  - **Strictly forbidden**: never mention external/third-party cheat projects, other games, or unrelated repositories in code or comments (standard technical names like GoldSrc, CS 1.6, OpenGL, ImGui, SDL2, Win32, POSIX, and `simona-ui` are allowed).

---

## 3. Exact Offset & Pattern Discovery (Zero Guessing)

**Iron rule**: never compute struct offsets mentally or copy numbers by eye. Every offset and signature **must** be verified against real CS 1.6 binaries:
- Linux: `hw.so`, `cstrike/cl_dlls/client.so`
- Windows: `hw.dll`, `cstrike/cl_dlls/client.dll`

### Verification Checklist
- **`cl_enginefunc_t` / `triangleapi_t` / `event_api_t` / `efx_api_t`**: verify slot offsets directly from the `.data` function tables in `hw.so` / `hw.dll`.
- **`cl_entity_s` & `entity_state_s`**: cross-check against at least two functions (e.g. `R_DrawEntitiesOnList` and `HUD_AddEntity`).
- **`extra_player_info_t` (`g_PlayerExtraInfo`)**: verify stride (`0x74`), `TEAMNUMBER` (`0x2A`), `DEAD` (`0x3C`), `HEALTH` (`0x44`), and base adjustment (`-0x48` when matching `location[32]` xrefs on both Linux and Windows).
- **`playermove_s` & `local_state_t`**: verify with `gcc -m32` `offsetof(...)` against GoldSrc headers and cross-check with `objdump` (`PM_Jump`, `PM_Init`, `HUD_PostRunCmd`).
- **Every `AddrSig` pattern** must produce **exactly 1 unique match** in its target binary (`client.so`, `hw.so`, `client.dll`, `hw.dll`) and resolve to a valid in-image address (`normalize_pe_runtime_addr` on Windows). Never use raw hardcoded RVAs in place of `AddrSig` or `platform::find_export`.

---

## 4. `unsafe` & Inline Detour Safety

- All inline detours **must** use `crate::system::memory::InlineDetour`:
  - Follows up to 4 unconditional jump thunks (`E9`, `EB`, `FF 25`).
  - Measures whole x86-32 instructions via `measure_x86_prologue` (never hardcode byte counts).
  - Automatically relocates `E8 rel32` calls inside the copied prologue and safely bails out (`false`) on returns (`C3`/`C2`) or short/conditional branches.
  - Publishes trampoline and metadata (`Ordering::Release`) **before** patching target bytes.
  - Restores original page protection via `restore_prot` after patching and flushes instruction cache (`flush_icache`) on Windows.
  - Frees allocated RWX memory on any error path and restores original bytes + page protection on `uninstall()`.
- Protect vtable / function-table slot writes with `make_rwx` + `restore_prot`.
- Never execute engine/GL/SDL calls or full shutdown inside `DllMain(DLL_PROCESS_DETACH)` when `lpvReserved != NULL`.
- `Config` is shared via `OnceLock<Mutex<Arc<Config>>>` in `core/runtime.rs` so render and gameplay hooks read lock-free snapshots (`Arc::clone`).

---

## 5. Mandatory Pre-Commit Verification

```sh
cargo test --workspace --target i686-unknown-linux-gnu
cargo clippy --workspace --all-targets --target i686-unknown-linux-gnu -- -D warnings
cargo xtask build all
python3 ~/.gemini/config/skills/clean-git/scripts/secret_scan.py
```

- Tests placing 32-bit pointers into GoldSrc structs must be gated with `#[cfg(target_pointer_width = "32")]`.
- **0 warnings** under `clippy --all-targets -- -D warnings` and **100% passing tests** are required, and both `dist/libsimona_cs16.so` and `dist/simona_cs16.dll` must build cleanly.
- Commits: single-line Conventional Commits (`feat: ...`, `fix: ...`, `refactor: ...`, `docs: ...`).
- Never commit `target/`, `dist/`, injector binaries (`lancet`), `inject.bat`, `TODO*.md`, or local `MEMORY.md`.
