# VYRE — VRAM Yield & Rendering Efficiency

**Less overhead. More frames.**

`VYRE v0.1.0-alpha` is an independent, performance-focused fork of [LarpCity](https://github.com/larpcity/larp) (`v1.3.0`), specialized for GPUs with **8 GB VRAM or less**, particularly laptop GPUs.

> **Independent Fork Notice:** VYRE is maintained independently at `github.com/JITHINDSK1/VYRE` and is not an official release from the upstream `larpcity/larp` project. Original copyright notices, `GPL-3.0-or-later` licensing, and contributor attributions are preserved in full.

---

## Why VYRE Exists

8 GB VRAM laptops face tight headroom across three separate limits at once: local DXGI video memory budget, system commit headroom, and streaming/CPU submission overhead on the render workers. VYRE focuses on:

- **Genuine rendering performance** (base frame rate first, with frame generation always optional).
- **Efficient CPU execution and GPU submission** across command-list recording and residency tracking.
- **Reduced VRAM fragmentation and allocation overhead** via size-segregated texture pools and layout caching.
- **Consistent frame pacing** and optional interval tail-latency telemetry (`-Measure`).
- **Rendering correctness and visual fidelity** (preserving full textures, Series S/X fidelity options, and NVIDIA constant-buffer correctness).
- **Complete user control** over F10 settings without hidden launcher overrides resetting your configuration.

---

## Target Hardware & Validation Status

| Hardware Role | Specification | Status |
|---|---|---|
| **Development Hardware** | AMD Ryzen AI 7 350, NVIDIA RTX 5050 Laptop GPU (8 GB GDDR7, 115 W), 24 GB DDR5-5600, Windows 11, 1920×1200 | **Active development platform** (unit + live D3D12 tests verified; matched interactive gameplay benchmark still pending) |
| **Other <= 8 GB GPUs (RTX 3050/4050/4060, RX 6600/7600, desktop/laptop)** | 4–8 GB VRAM class | **Unvalidated** — community testing welcome via the Performance Report issue template |

---

## Implemented Optimizations

> **Verification Distinction:** All items below are **implemented in source and covered by automated unit/D3D12 tests**. End-to-end interactive gameplay FPS gains over the stock baseline have **not** yet been claimed and require matched route captures with `-Measure`.

- **CPU submission optimizations (`crates/larp-gpu/src/shadow.rs`, `host.rs`)**:
  - Atomic dirty and in-flight tracking (`CARD_DIRTY_PENDING`, `CARD_DIRTY_IN_FLIGHT`, `HAS_PLANNED`, `Deferred::has_gpu_write`) and reusable `ITEMS_SCRATCH` avoid scanning clean `CARDED` entries, flight lists, and `QUEUE_ORDER` history every submission.
  - Added 60-second `title submit breakdown` stage timing logs when measurement mode is active.
- **Streaming pager improvements (`crates/larp-gpu/src/pager.rs`)**:
  - Estimates caller-owned span sizes before acquiring the title lock (`a0a1c59`).
  - Serializes delta budget-refusal counter updates under the existing writer lock and skips idle commit/overlap clock reads when telemetry/GPU timings are off (`3af51e7`).
  - Aggregates block and chunk counts in a single pass during successful resource maps and skips redundant small-page free-run bucket updates when the longest run does not change bucket (`4c70c94`).
- **Descriptor heap correctness fixes (`crates/larp-gpu/src/draw.rs`, `descriptor/host.rs`)**:
  - Tracks indexed buffer view refreshes per descriptor heap with per-heap completion stamps and recorder mutexes published after scheduling (`bb96656`), avoiding missed first refreshes across multiple live descriptor heaps on one command list.
- **NVIDIA foliage rendering fix (`crates/larp-shader`, `crates/larp-gpu`)**:
  - Integrated upstream `#2811` (`3c11ff2`) adding dynamic-zero (`USER_ZERO`) row addressing on NVIDIA graphics/mesh constant-buffer loads while keeping compute paths unchanged and separating cache identity flags.
- **Texture allocation caching (`crates/larp-gpu/d3d12ma/shim.cpp`, `texheap.rs`)**:
  - Bounded per-thread (64-entry) exact-description driver texture layout cache (`dfcbe90`) validated against uncached driver queries (`texheap::repeated_texture_layouts_match_the_driver`: 14,336 queries reduced from `10.5–11.8 ms` to `4.7–4.8 ms` in unit testing).
- **Size-segregated texture heaps (`crates/larp-gpu/d3d12ma/shim.cpp`, `texheap.rs`)**:
  - Segregates D3D12MA custom texture pools into four size/usage classes (`<= 2 MiB` in 16 MiB blocks, RT/DS in 64 MiB blocks, `4K <= 128 KiB` in 8 MiB blocks, and `> 2 MiB` in 64 MiB blocks) to reduce small/large heap fragmentation.
- **Reduced lock contention (`crates/larp-gpu/src/watch.rs`, `pager.rs`)**:
  - Collapses `ask_once_uncovered` guard inspection to a single `guards()` lock acquisition alongside shorter streaming-pager lock scopes.
- **Draw scratch-memory reuse (`crates/larp-gpu/src/draw.rs`)**:
  - Hoists `viewed` and `kinds` scratch buffers into persistent `State.scratch` storage across `table_lists` / `stage_lists`.
- **Advanced graphics settings & persistent user control (`crates/larp-hle`, `locales/`, `tools/omen8gb/`)**:
  - Restores full persistent F10 control across restarts (`settings.ini`, `menu_style.ini`) with no forced launcher overrides.
  - Exposes additional `[untested]` / console tuning settings, adds the **VYRE OMEN RTX 5050 Optimized** preset, and includes `Reset-OMEN-RTX5050-Preset.cmd` (which backs up active INIs before restoring defaults without touching saves or shader caches).
- **Frame-time measurement functionality (`Play-Optimized.cmd`, `host.rs`, `perf_flags.rs`)**:
  - Optional `-Measure` (`LARP_TITLE_FRAME_STATS=1`) and `-GpuTimings` flags log genuine title-present intervals (`title present interval`: average FPS, median/p95/p99/worst ms, 1% / 0.1% lows) and submission stage breakdowns without altering normal gameplay runs.

---

## Automated Verification & Test Status

Verified locally on `Windows 11` with `NVIDIA GeForce RTX 5050 Laptop GPU` (driver `621.01`) after final source and locale edits:

- **Core test set referenced in release check (`656 passed; 0 failed`)**:
  - `cargo test --locked --release -p larp-gpu --lib`: **469 passed**, 0 failed (35 ignored hardware/benchmark tests)
  - `cargo test --locked --release -p larp-gpu --lib -- --ignored --exact` (live D3D12 suite: `draw::every_rebound_stride_table_lives_until_the_list_is_released`, `texheap::repeated_texture_layouts_match_the_driver`, `texheap::segregated_texture_pools_place_all_size_classes`): **3 passed**, 0 failed
  - `cargo test --locked --release -p larp --bins`: **101 passed**, 0 failed (1 ignored)
  - `cargo test --locked --release -p larp-shader --features host --lib`: **83 passed**, 0 failed (4 ignored)
- **Additional workspace suites verified in the same run (`345 passed; 0 failed`)**:
  - `cargo test --locked --release -p larp-core --lib` (includes i18n locale catalog validation across all 11 locales): **33 passed**, 0 failed
  - `cargo test --locked --release -p larp-hle --lib`: **312 passed**, 0 failed (8 ignored)

---

## Installation & Building from Source

### Compatibility Notes

To preserve existing saves, warmed shader caches, NVIDIA driver profiles (`"Larp (shader heap)"`), and `LARP_*` environment variable compatibility, VYRE intentionally retains:
- Internal binary filename: `bin\larp.exe`
- Internal Rust crate names (`larp`, `larp-gpu`, `larp-hle`, `larp-shader`, etc.)
- `LARP_*` environment variables, `data\` save/INI structure, and cache directory layouts

### Build Instructions

1. Install the Rust toolchain pinned in `rust-toolchain.toml` (`1.98.1`, target `x86_64-pc-windows-msvc`) plus Visual Studio C++ build tools / Windows SDK required by upstream LarpCity.
2. Build the release binary:
   ```powershell
   cargo build --locked --release -p larp
   ```
   *(For local offline toolchains with cached dependencies, add `--offline`.)*
3. Copy `target\release\larp.exe` to your installation's `bin\larp.exe` (back up your existing `bin\larp.exe` first).
4. Optional OMEN RTX 5050 scripts live under `tools/omen8gb/` (`Play-Optimized.cmd`, `launch-optimized.ps1`, `Reset-OMEN-RTX5050-Preset.cmd`, `reset-omen-preset.ps1`).

---

## Benchmark Methodology

When measuring VYRE performance or submitting a report:

1. Warm the shader/translation cache completely before recording (`Play-Optimized.cmd` uses `cache-optimized\` cleanly).
2. Fix save slot, weather, time of day, camera path, power plan, and F10 settings.
3. Disable **Frame Generation** in F10 while collecting **Base FPS**; report Frame-Generated FPS separately.
4. Run `.\Play-Optimized.cmd -Measure` for matched >= 150 s segments (indoors, light outdoor walk, dense city driving) and inspect `title present interval` lines in `logs\optimized-*.err.log`.
5. For deeper bottleneck diagnosis, run a separate capture with `.\Play-Optimized.cmd -Measure -GpuTimings` or ETW/WPA (`wpr -start CPU -start GPU -filemode`).

---

## Known Limitations

- **Source-only initial release:** No prebuilt binary release is published yet until matched gameplay validation and SDK redistribution checks are completed.
- **Single tested GPU so far:** Only tested on an RTX 5050 Laptop (8 GB GDDR7); AMD Radeon, Intel Arc, Linux/Proton, and other NVIDIA GPUs remain **unvalidated**.
- **Unclaimed gameplay FPS deltas:** CPU submission, pager, layout-cache, and segregated-pool improvements are verified by unit/D3D12 tests, while actual FPS and 1% low deltas in world driving still await interactive benchmark runs.
- **8 GB VRAM physical limits:** Exceeding local DXGI budget (for example, heavy Series X settings or uncapped streaming pools on 8 GB cards) can still induce Windows/driver paging.

---

## Roadmap

- Matched gameplay benchmark validation (`-Measure` + ETW) across indoors, walking, and dense driving on RTX 5050 Laptop.
- Foliage stability visual capture comparisons (stationary and slow panning).
- Validate idle pool shrinking / hysteresis safely for 6–8 GB GPUs.
- Gather community reports across 4 GB, 6 GB, and 8 GB GPUs before preparing an `v0.1.0-alpha` binary release.

---

## Upstream Credits & License

VYRE is forked from **[LarpCity](https://github.com/larpcity/larp)** (`v1.3.0`, upstream commit `f2d29fe` / branch history preserved). Full credit goes to the LarpCity authors and upstream contributors, including `@vanya890`, `CNF`, `VIctory`, `Darner`, `XCL`, and every contributor in the upstream Git history.

Licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [LICENSE](LICENSE).
