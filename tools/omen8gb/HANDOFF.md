# VYRE v0.3.0 — Performance Engineering Overhaul Handoff

## 1. Current Build, Deployment & Validation Status

- **Foundation**: Option C — cleanly rebased onto `upstream/main` (`eb95c2e`, 167 upstream commits ahead of `f2d29fe`), reapplying proven VYRE optimizations alongside high-impact open upstream PRs on branch `experiment/vyre-v0.3.0`.
- **Binary Commit**: `b9ee6f9` (`LARP_BUILD=vyre-v0.3.0`, clean non-dirty tree during compile)
- **Deployed Executable (`bin\larp.exe`)**: `larp 0.3.0 (LarpCity v1.3.0)`, SHA-256 `F6FC8EAA94ADA6D5E9556B27918412D4F3F93156B390B8B729073CAE78B132C2`
- **Deployed Replacement Shaders (`bin\shader-replace\`)**: 243 compiled DXIL/view/interface files synced from `source-v1.3.0\target\shader-replace\` (includes upstream `#5475` RT replacement optimizations)
- **Deployed Scripts & Launchers**:
  - `bin\launch-optimized.ps1` (SHA-256 `60F92C5ABFFE2689501DF6B0B55282D74B685D23D6242967621A008A210EC3F3`)
  - `Play-Optimized.cmd` (SHA-256 `E0FB7786A238619710D155664A88E1B32731BF6F5FFD3A86CF3B643CFFE670E7`)
  - `bin\reset-omen-preset.ps1` (SHA-256 `B1346049D2055DF9AEA7E15773C52D5D713938ACC245BFF4DDCC094ACD87EBFC`)
  - `Reset-OMEN-RTX5050-Preset.cmd` (SHA-256 `858F3CCCA279B020953B5D4F38A904FC18956F8E1985281A86A7C177CB8C76`)
- **Preserved State**:
  - `data\7952987A\` game saves and storage untouched.
  - `cache-optimized\` (`dstorage`, `images`, `pipelines`, `shaders`) preserved in place.
  - Rollback backups intact in `backups\vyre-v0.2.0-before-v0.3\` (v0.2.0 EXE `B9BF068D7949B9D1C29C99437B213364C1C4853FFE8FFD0DB9052FF4D76FD622` + old `shader-replace\`) and `backups\vyre-v0.1.0-before-v0.2\`.
- **Manual Gameplay Acceptance**: **PENDING USER BENCHMARK RUN** (no automated driving replay harness exists in workspace; offline unit, shader, and D3D12 hardware tests are verified below, while sustained in-world FPS must be measured interactively with `.\Play-Optimized.cmd -Measure` with Frame Generation OFF).

---

## 2. Why VYRE v0.1.0 and v0.2.0 Failed (~13–17 FPS, 64–73% GPU Busy)

Analysis of the v0.2.0 runtime log (`logs\optimized-20261210-193224-316.err.log`), `v0.1.0` baseline (`logs\optimized-20261210-191931-222.{out,err}.log`), and CPU/GPU architecture identified three compounding failure modes:

1. **Severe CPU Core-Pinning Starvation (`placement.rs` `Mode::Fast`)**:
   - Without `LARP_CORES=free`, `placement.rs` defaulted to `Mode::Fast`, binding 68 title threads and 8 recording threads onto mask `0x3333` (`bound="0-1, 4-5, 8-9, 12-13"` — only half the physical cores on Ryzen AI 7 350), even though all 4 Zen 5 + 4 Zen 5c cores share a **single unified 16 MiB L3 cache** (`Mask=0xFFFF`).
   - This directly explains the 6–13 ms CPU preparation time and 13.92 ms/frame GPU unsent command-queue starvation gap.
   - **Fix**: `launch-optimized.ps1` now sets `$env:LARP_CORES = 'free'` and `$env:LARP_SUBRENDER_WORKERS = '8'`, freeing Windows scheduler placement across all 16 logical processors without cross-L3 penalty.
2. **12,998,082 Streaming Budget Refusals per 60s (`stream_budget = 3000`)**:
   - Both `options.ini` and `data\7952987A\menu_style.ini` capped `stream_budget = 3000` (vs Series S native `3977 MB`). `logs\optimized-20261210-193224-316.err.log` recorded **12,998,082 budget refusals in 60s** (`in use 2999.9 MB of a 3000.0 MB budget`) alongside `907–1,035 MiB` DXGI shared memory spill.
   - **Fix**: Added `3500 MB` choice in `crates/larp-hle/src/settings/extra.rs`, raised `stream_budget = 3500` in `options.ini` & `data\7952987A\menu_style.ini`, enabled `residency::alias_pool` Critical priority on `<10 GiB` GPUs (`c8a496b`), and integrated upstream O(N²) alias-pool packing (`#5409`) and sparse unmap batching (`#5408`).
3. **Old Codebase Foundation (`v1.3.0` `f2d29fe`)**:
   - Building custom tweaks atop v1.3.0 missed 167 upstream `main` fixes (plus upstream `#4584` FP16 interpolation, `#3951` parallel archive handles, `#4014`/`#5356`/`#5461`, `#5497` static root SRVs, `#5573` thread-affine command allocators, `#5470`, `#5488`, `#5145`, `#4499`, `#5504`, `#5507`, `#5484`) and major open performance PRs integrated here (`#5408`, `#5409`, `#5591`, `#5479`, `#5502`, `#5501`, `#5476`, `#5498`, `#5477`, `#5449`, `#5475`, `#5513`, `#5515`–`#5518`).

---

## 3. Architecture & Commit Inventory (`upstream/main` `eb95c2e..HEAD`)

| Commit | Change | Upstream PR / Origin |
|---|---|---|
| `0871b00` | 4-pool size segregation & 64-entry TLS texture allocation layout cache (`texheap.rs`, `d3d12ma/shim.cpp`) | VYRE cherry-pick (`dfcbe90`) |
| `6b62a8b` | Skip unchanged small-page index rebuilds & rescanning successful resource maps (`pager.rs`) | VYRE cherry-pick (`4c70c94`) |
| `67e7bfd` | `FastHash` HashMaps & in-place `reshow` (`texevents.rs`) | VYRE cherry-pick (`e33be6d`) |
| `d3d38df` | Hardware-gated native FP16 arithmetic alongside upstream `#4584` interp fix | `#3600` (with `-WideShaderMath` toggle) |
| `1d43824` | Skip monotonic clock reads in `pager.rs` unless diagnostics/debug active | VYRE custom |
| `de11d8f` | Thread-local 64-slot `TRACK_CACHE` and 32-slot `SHADOW_VIEW_CACHE` (`subrender.rs`) | VYRE custom |
| `4bd3cb7` | Reuse `draw.rs` scratch `Vec`s & atomic `CARD_DIRTY_PENDING` fast skip (`shadow.rs`, `host.rs`) | VYRE custom |
| `66abb32` | Remove list state mutexes (`RwLock`), `dedup_kept`/`last_tex` barriers, unlocked sparse alloc & 500ms batched unmaps | Upstream `#5408` |
| `5f6a93e` | Batch `fillclose`, lock-free `hudless` cache, O(N²) `poolheap` packing, indexed `pieces::FreeRuns` | Upstream `#5409` |
| `5c30e6e` | Balance open write locks on null-resource and post-leave unlocks (`bufobj.rs`, `wcheap.rs`) | Upstream `#5591` |
| `69f8b52` | GPU compute 2D BC mip detiling (`detile_gpu.rs`, `mips.rs`, `host.rs`) | Upstream `#5479` |
| `f9abe5d` | Preserve `LAYOUT_SHADER_RESOURCE` (DCC/HTILE) with targeted copy brackets (`barriers.rs`, `dlss*`, `fsr`, `host.rs`, `texture.rs`) | Upstream `#5502` |
| `334b3bf` | Scoped Enhanced Texture barriers for `depth_and_unordered` twins (`barriers.rs`) | Upstream `#5501` |
| `ef88282` | Overlap `object_send`, unlocked `ownedslab` `CreateHeap`, `buffer_barriers`, RT `LiveBuffer` + `PREFER_FAST_TRACE`, targeted UAVs (`#5476`, `#5498`) | Upstream `#5476`, `#5498` |
| `cbd973c` | Emit compute `UAVMemoryFence` only on barriers bridging UAV writes (`lower.rs`) | Upstream `#5513` |
| `5923feb` | Replace `norm_quotient` UDiv/URem loop with bit-exact 2-op float split (`lower.rs`) | Upstream `#5515` |
| `ba0ea41` | Hoist `memory()` fault-ring `URem` into cold missing-page branch (`lower.rs`) | Upstream `#5518` |
| `fbb033e` | Optimize RT replacement shaders (`RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES`, `float16_t`, `Load4`, gate `LARP_RT_COUNTS`) | Upstream `#5475` |
| `a70ac1a` | Lower bitfield extracts to native DXIL `Ubfe`/`Ibfe` (`lower.rs`, `buffer_tests.rs`) | Upstream `#5516` |
| `46eb42a` | Elide `buffer_load_ushort` straddle load when byte offset cannot be 3 mod 4 (`bitcode.rs`, `lower.rs`) | Upstream `#5517` |
| `e849340` + `4ad9800` | Run mesh shaders whose lanes never meet as 1 wave32 + `v_mbcnt` fold + tests | Upstream `#5449` |
| `bf92796` | Unified Root Signatures (`Mesh`, `Vertex`, `Compute`, 25 `TITLE_SAMPLERS`) for non-AMD GPUs (`#5497`-safe) | Upstream `#5477` |
| `c8a496b` | Prioritize shared alias-pool heaps as Critical on `<10 GiB` GPUs (`residency.rs`, `poolheap.rs`) | VYRE custom |
| `78acb27` | Overlap buffer DMA before `texture_send` + opt-in `CaptureWindow` 50ms / 21 FPS / 33.3ms budget counters | VYRE custom (`#2253` + stats) |
| `990f608` | Clean duplicate `Mutex` import in `draw.rs::picks_tests` & add `tools/omen8gb` scripts/INIs | VYRE v0.3.0 |
| `b9ee6f9` | VYRE v0.3.0 branding (`header.rs`, `main.rs`) and `3500 MB` `stream_budget` UI choice (`extra.rs`) | VYRE v0.3.0 |

### Rejected / Excluded Upstream PRs
- **`#5478`**: Massive `9,877`-line compiler/IR refactor conflicting heavily with `#3600`, `#5449`, `#5477`, and `#5513`–`#5518`.
- **`#5531` (`LARP_LDS_MEET_ALL`)**: AMD RDNA wave64-specific optimization; inapplicable to NVIDIA Blackwell wave32 RTX 5050.
- **`#5499` whole-geometry residency**: Upstream `main` already restricts `GEOMETRY_WHOLE_VRAM` to cards `>= 14 GiB`; deliberately kept inactive on 8 GiB VRAM.

---

## 4. Section 8 Selective Quality Adjustments (Applied to `data\7952987A\settings.ini`)

To keep GPU execution safely inside the 50 ms driving / 33.33 ms interior frame budgets on the 115W RTX 5050 Laptop GPU without sacrificing textures or clarity:

- **Preserved Full-Fidelity Settings**: `resolution = 1920x1080`, `frame_rate = 60`, `upscaler = dlss`, `upscaler_mode = quality` (Preset M), `upscaler_sharpening = 0.3`, `frame_generation = off`, `reflex = boost`, `texture_detail = full`, `grass_lod = 0.75`, `object_detail_distance = default`, `rt_directional_shadows = default`, `global_illumination_quality = default`, `lighting_quality = default`.
- **Selective Quality Reductions (`[untested]`)**:
  - `bvh_quality = low`
  - `rt_dynamic_shadows = off` (moving-object RT shadows)
  - `rt_lod_light_shadows = off` (distant RT light shadows)
  - `rt_local_shadows = medium`
  - `directional_shadow_quality = medium`
  - `volumetrics_quality = medium`
  - `volumetrics_lighting_quality = medium`
  - `reflection_quality = medium`
  - `ssro_sample_count = 2`
  - `water_lighting_quality = medium`
- **Streaming Cap**: `stream_budget = 3500` in `options.ini` and `data\7952987A\menu_style.ini`.

---

## 5. Verified Release Tests & Hardware Checks

Executed offline in `--release` mode (`-j 2`, `LARP_DXC_JOBS=1`, `RUST_TEST_THREADS=2` / `1` for D3D12) with zero running compilers during deployment:

- `cargo test --release --locked --offline -j 2 -p larp-shader --features host --lib --tests`:
  - `larp-shader` `--lib`: **145 passed; 0 failed; 4 ignored** (14.05s)
  - `scalar_codes`: **15 passed; 0 failed**
  - `sources`: **3 passed; 0 failed**
  - `sources_completeness`: **2 passed; 0 failed**
  - `tiled_shadows`: **1 passed; 0 failed**
  - `page_boundaries`: **0 passed; 2 ignored**
- `cargo test --release --locked --offline -j 2 -p larp-hle --lib`: **355 passed; 0 failed; 8 ignored** (1.63s)
- `cargo test --release --locked --offline -j 2 -p larp-gpu --lib`: **562 passed; 0 failed; 35 ignored** (3.09s)
- `cargo test --release --locked --offline -j 2 -p larp --bin larp`: **126 passed; 0 failed; 0 ignored** (0.06s)
- **Targeted `larp-gpu` verification**:
  - `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` (`#376`): **ok**
  - `unified_root_signatures_serialize_and_stay_within_64_dwords` (`#5477`): **ok**
  - `alias_pool_defaults_on_for_small_cards_and_opt_in_otherwise`: **ok**
- **RTX 5050 Hardware D3D12 (`--ignored`)**:
  - `copyback::readbacks::tests::readback_write_ranges_on_hardware` (`NVIDIA GeForce RTX 5050 Laptop GPU 0x10de:0x2d98`, driver `621.01`, `7142 MB` budget): **ok**
  - `texheap::repeated_texture_layouts_match_the_driver` (`14336` layout queries: `elapsed_us=10807` uncached -> `elapsed_us=4632` cached): **ok**
- **PowerShell & Localization**: `bin\launch-optimized.ps1` and `bin\reset-omen-preset.ps1` syntax valid; all 11 `locales/*.json` valid JSON; `bin\larp.exe --version` printed `larp 0.3.0 (LarpCity v1.3.0)`.

---

## 6. Cache & SSD Protection

- Integrating `upstream/main` shader improvements plus `#3600`, `#4584`, `#5449`, `#5477`, and `#5513`–`#5518` updates the content-addressed shader translation key cleanly **once** for v0.3.0 (`0dbca36395773da09a79b527893ffdae43d919cc21d4238ea67f368c414b314b`). Future builds that do not modify `larp-shader` or `shader_cache.rs` reuse all compatible `shaders\`, `blobs-*\`, and `created-*` entries automatically.
- Diagnostic telemetry (`LARP_TITLE_FRAME_STATS`, `LARP_CARD_TIMES`) is **OFF by default** in `Play-Optimized.cmd` to eliminate disk/timestamp overhead during normal gameplay.

### Selective Cache Audit & Garbage Collection (`bin\vyre-cache-gc.exe`)
- Implemented `tools/omen8gb/cache-gc` (`bin\vyre-cache-gc.exe`) outside `apps/larp` so `bin\larp.exe` and `warm-manifest-v1.bin` (`a8e21abd...`) are never rebuilt or invalidated.
- **2026-12-10 Audit & Cleanup (`cache-optimized\`)**:
  - **Before GC**: `212,668` files / **`12,760.73 MB` (`12.46 GiB`)**:
    - Reusable core (`dstorage` `4,375.46 MB` + `images` `116.64 MB` + `created-*` inputs `240.07 MB` + `v0.3.0` `748` shaders `41.61 MB` + `v0.3.0` `707` PSOs & `warm-manifest-v1.bin` `56.01 MB`): **`4,829.80 MB` (`4.72 GiB`)**, `1,467` files.
    - Rollback-compatible `v0.2.0` (`backups\vyre-v0.2.0-before-v0.3`, build `47b7059a...`, `19,470` shaders `879.16 MB` + `627` PSOs `109.41 MB`): **`988.57 MB` (`0.97 GiB`)**, `20,097` files.
    - Obsolete & recoverable (`v0.1.0` `6d27b65` + pre-v0.1 Dec 9: `38,937` shaders `1,769.83 MB` + `152,167` PSOs `5,172.54 MB`): **`6,942.37 MB` (`6.78 GiB`)**, `191,104` files.
  - **Executed GC (`bin\vyre-cache-gc.exe --collect`)**: Deleted **`191,104` obsolete files (`6,942.37 MB` / `6.78 GiB`, 0 errors)** while preserving `dstorage\`, `images\`, `created-*` (`19,088` shader containers, `88,937` PSO records), `warm-manifest-v1.bin` (`684/684` verified), active `v0.3.0`, and `v0.2.0` rollback caches, and recorded `vyre-compat-epochs.tsv` so future non-shader builds keep all compatible PSO eras.
  - Pass `--audit` for dry-run inspection or `--collect --prune-rollback` if `v0.2.0` rollback caches (`0.97 GiB`) are no longer needed. Refuse-guards block collection if `larp.exe`, `cargo.exe`, `rustc.exe`, or `dxc.exe` are running.

---

## 7. Gameplay Validation & Rollback

### Launch & Benchmark Commands
- **Normal play** (no profiling overhead, FG OFF by default):
  ```powershell
  .\Play-Optimized.cmd
  ```
- **Benchmarking** (enables genuine title-present interval reporting & 50 ms / 33.33 ms budget counters in `logs\optimized-*.err.log`):
  ```powershell
  .\Play-Optimized.cmd -Measure
  ```
- *(Optional GPU diagnosis only — adds GPU timestamp overhead)*: `.\Play-Optimized.cmd -Measure -GpuTimings`

Ensure `Frame Generation` stays `OFF` in `F10` during acceptance timing. Warm a driving route once first, then drive for ~150s and walk indoors/city outdoors for ~150s and inspect `title present interval` in the latest `logs\optimized-*.err.log`.

### Rollback to VYRE v0.2.0 (`backups\vyre-v0.2.0-before-v0.3\`)
Close the game and run from `C:\Games\larp-v1.3.0-windows-FULL\Larp`:
```powershell
$backup = '.\backups\vyre-v0.2.0-before-v0.3'
Copy-Item -LiteralPath "$backup\larp.exe" -Destination '.\bin\larp.exe' -Force
Copy-Item -LiteralPath "$backup\launch-optimized.ps1" -Destination '.\bin\launch-optimized.ps1' -Force
Copy-Item -LiteralPath "$backup\Play-Optimized.cmd" -Destination '.\Play-Optimized.cmd' -Force
Remove-Item -LiteralPath '.\bin\shader-replace' -Recurse -Force
Copy-Item -LiteralPath "$backup\shader-replace" -Destination '.\bin\shader-replace' -Recurse -Force
(Get-FileHash -Algorithm SHA256 '.\bin\larp.exe').Hash
```
Expected SHA-256 for v0.2.0 rollback: `B9BF068D7949B9D1C29C99437B213364C1C4853FFE8FFD0DB9052FF4D76FD622`.
