# VYRE v0.2.0 experimental — driving benchmark handoff

## Current build and acceptance

Base `6d27b65` (VYRE v0.1.0-alpha); candidate `96d4def`, branch `experiment/vyre-v0.2-driving`. The executable at the start of this experiment had SHA-256 `BFE8C80C5375B31A592A8E1A9F8F655B5138CC2BEB95D5932206312E2087123F`. Its verified rollback files are under `backups/vyre-v0.1.0-before-v0.2/`. Use this directory to return to v0.1.0. The December 10 morning backup described below is an older binary.

The driving floor is 21 genuine FPS (47.619 ms/frame). Ordinary walking requires 30 FPS (33.333 ms/frame). Keep DLSS Quality, full textures, the user's F10 settings and FG off for measurement. Qualify with the compiler idle and GPU timestamps disabled. Build and tests alone cannot qualify this candidate.

### Resume checkpoint — read before replacing the active build

**Completed.** Source changes are committed on the candidate branch. The release-mode shader suite passed 87 tests (4 ignored). The GPU library suite passed 470 tests (35 ignored by default). Three normally ignored tests were run explicitly and passed on this machine: the D3D12 two-heap rebind, cached texture layout versus the driver, and hardware readback ranges including guest-address reuse. The first two are recorded in `.build-tools/v02-device.log`, the third in `.build-tools/v02-readback.log`. Shader and GPU library logs are `.build-tools/v02-shader.log` and `.build-tools/v02-gpu.log`. The launcher passed PowerShell syntax validation. There are no known outstanding compilation errors.

**Release verified.** The final two-job offline release build succeeded in 3m 09s. The smoke test printed `larp 0.2.0-experimental (LarpCity v1.3.0)`. Candidate SHA-256 is `B9BF068D7949B9D1C29C99437B213364C1C4853FFE8FFD0DB9052FF4D76FD622`. Build transcript: `.build-tools/v02-release.log`. No further compile is needed for this candidate.

**Deployment status (updated 2026-12-10 19:28 IST).** VYRE v0.2.0-experimental (`bin/larp.exe`, SHA-256 `B9BF068D7949B9D1C29C99437B213364C1C4853FFE8FFD0DB9052FF4D76FD622`) and `bin/launch-optimized.ps1` (SHA-256 `CA0DF8A9532423C72F991EB2CC432F2169B07CC3FE25F8F3911C59F1B67BA205`) are deployed and verified against `source-v1.3.0/target/release/larp.exe` (`larp 0.2.0-experimental (LarpCity v1.3.0)`). The v0.1.0 rollback files (`larp.exe` `BFE8C80C5375B31A592A8E1A9F8F655B5138CC2BEB95D5932206312E2087123F`, `launch-optimized.ps1` `1C12F65656A4BB61745B188D7ADEAA2B7CD24C1946B6317B1854CD0A4EBE6B82`, `Play-Optimized.cmd` `E0FB7786A238619710D155664A88E1B32731BF6F5FFD3A86CF3B643CFFE670E7`) are verified in `backups/vyre-v0.1.0-before-v0.2/`. Top-level `Play-Optimized.cmd`, F10 settings (`data/7952987A/settings.ini`), saves, and `cache-optimized/` were preserved untouched.

**Pending / unverified.** Candidate v0.2.0 gameplay benchmark (matched FG-off walking and driving routes), visual sign-off, and proven FPS gain. The full workspace/all-features matrix has not been run. Both the profiled v0.1.0 run and the unprofiled v0.1.0 baseline (`logs/optimized-20261210-191931-222.{out,err}.log`) missed the driving and walking targets. Record the candidate log filenames and start/end wall-clock times before comparing, and allow shaders/PSOs to warm on the first pass (since `LARP_FP16_FULL=1` uses a distinct translation cache key). Do not advance to wider shader or scheduler experiments before this comparison.

| Commit | Modified files relative to the source checkout |
|---|---|
| `1a5f2ad` | `crates/larp-gpu/src/{host.rs,pipeline/manifest.rs,shader_cache.rs}`, `crates/larp-shader/src/lib.rs`, `crates/larp-shader/src/emit/{bitcode.rs,bitcode/opt.rs,buffer_tests.rs,lower.rs,mod.rs,shader.rs}`, `docs/environment-variables.md` |
| `e33be6d` | `crates/larp-gpu/src/texevents.rs` |
| `654d8e5` | `crates/larp-gpu/src/host.rs` |
| `96d4def` | `apps/larp/src/{header.rs,main.rs}`, `crates/larp-gpu/src/host.rs`, `tools/omen8gb/launch-optimized.ps1` |
| Handoff and launcher documentation | `tools/omen8gb/{HANDOFF.md,README.md}` |

**Exact resume commands.** In PowerShell from the installation root, first check the transcripts. Repeat a build or test only if missing, failed, or affected by subsequent code changes. Keep at most one Cargo command running.

```powershell
Get-Content .build-tools/v02-release.log -Tail 6
Get-Process larp,cargo,rustc -ErrorAction SilentlyContinue
$root = (Get-Location).Path
$env:RUSTUP_HOME = Join-Path $root '.build-tools/rustup'
$env:CARGO_HOME = Join-Path $root '.build-tools/cargo'
$env:PATH = (Join-Path $env:CARGO_HOME 'bin') + ';' + $env:PATH
$env:LARP_DXC_JOBS = '1'
$env:RUST_TEST_THREADS = '2'
Set-Location source-v1.3.0
git status --short --branch
git log --oneline 6d27b65..HEAD
cargo test --release --locked --offline -j 2 -p larp-shader --features host --lib
cargo test --release --locked --offline -j 2 -p larp-gpu --lib
cargo test --release --locked --offline -j 2 -p larp-gpu --lib -- --ignored --exact draw::every_rebound_stride_table_lives_until_the_list_is_released texheap::repeated_texture_layouts_match_the_driver copyback::readbacks::tests::readback_write_ranges_on_hardware --test-threads=1
cargo build --release --locked --offline -j 2 -p larp
.\target\release\larp.exe --version
Get-FileHash .\target\release\larp.exe
```

### Driving evidence on v0.1.0

Source: `logs/optimized-20261210-190430-743.err.log`. FG went off at **19:06:27 IST** and stayed off through the final reports at 19:08:34. This yields about 127 seconds of FG-off telemetry. The archive has no driving markers. The complete 19:06:45.616–19:07:47.376 interval lies inside that span. The other two minute reports include startup, loading or FG changes. DLSS reported 1280×720 to 1920×1080, preset M. Eight render workers were active and the layer logged async compute off.

| FG-off measure | Result |
|---|---:|
| Genuine title rate | 919 frames / 61.760 s = 14.88 FPS |
| Mean / median / p95 / p99 / worst | 67.20 / 64.63 / 91.89 / 109.54 / 144.28 ms |
| 1% / 0.1% low | 8.17 / 6.93 FPS |
| Marked graphics execution / gaps between lists | 50.14 / 16.95 ms per frame |
| No submission sent yet / sent behind a copy wait | 13.92 / 1.60 ms per frame, both inside the gaps |
| Six-color-target + depth / three-color-target + depth at 720p | 13.99 / 3.15 ms per frame |
| Compute dispatches `a53a7977fe762268` / `2fe078146e7045ff` on the graphics queue | 1.82 / 1.53 ms per frame |
| DLSS / ray-tracing structure builds | 2.54 / 0.76 ms per frame |
| Host preparation / time inside title ExecuteCommandLists | 12.99 / 16.32 ms per frame |
| Small buffers, heap uploads and sparse work / texture preparation / deferred steps | 6.48 / 5.10 / 1.27 ms per frame |
| Instrumented timestamp readback gap estimate | 0.95 ms per frame, part of the gaps |

The queue means weight twelve approximately five-second reports by their frame counts (919 total). Graphics execution plus its gaps explains about 67.09 ms of 67.20 ms/frame. The CPU stages, driver calls and GPU timestamps overlap. The unsent bucket identifies a producer-side shortage. Separating simulation, recording threads and the driver within it requires CPU sampled stacks. A six-target draw group is a render-target signature, not proof of a particular shader or lighting effect. The separate compute queue recorded zero work. Ray-tracing build time excludes effects that trace rays inside shaders.

The fed heap averaged about 7,156 copy commands and 32.36 MB per frame. The pager refused 6,068,675 attempts for budget and zero for arena room. It spent 2.56 aggregate worker-seconds in commit/decommit, 35.8 ms in storage-overlap queries, and 0.242 ms acquiring the sampled lock across 6,025 samples. These counts do not measure unique assets. At minute three DXGI reported 6,118/7,142 MiB local and 938 MiB shared. During load, system commit headroom briefly reached 1,118 MiB. This capture does not establish sustained VRAM eviction or pager-lock contention. The recorded host GPU wait rounded to 0.0 ms even as the GPU executed about 50 ms/frame.

#### Unprofiled v0.1.0 FG-off baseline (`optimized-20261210-191931-222`)

Source: `logs/optimized-20261210-191931-222.{out,err}.log` (started `19:19:33 IST`, after release compilation finished at `19:19:19 IST`; unprofiled `LARP_TITLE_FRAME_STATS=1`, `LARP_FAST_HEAP_TABLES=true`). Series S, 1920×1080 borderless, DLSS Quality (`1280×720 -> 1920×1080`, preset M), full textures, `grass_lod=0.75`, FG off from startup through exit, 8 subrender workers (`bound="0-1, 4-5, 8-9, 12-13"`, async compute off).

- **Menu/loading (`19:19:33–19:20:39 IST`)**: `title present interval` `37.98 FPS` (`2,311` frames in `60.855 s`, `p50=27.42 ms`, `p99=33.83 ms`, `worst=548.20 ms`).
- **World entry (`19:20:42–19:20:55 IST`)**: Three 5 s windows during transition measured `31.3`, `29.1`, `34.0 FPS` (`882–2,997` draws/frame).
- **World / driving (`19:21:00–19:22:39 IST`)**: All twenty 5 s windows ran at **12.6–17.5 FPS** (`57.3–79.3 ms/frame`, `7.3–16.2 ms` preparing, `6,761–9,851` draws/frame, GPU `64–98%` busy). The `13:51:42Z` `title present interval` (covering transition + first minute in world) reported `19.58 FPS` (`1,224` frames in `62.504 s`, `p50=56.36 ms`, `p95=79.96 ms`, `p99=95.08 ms`, `worst=1,469.11 ms`, `1% low=4.53 FPS`). `session watch` minute 2 (`13:51:40Z`) reported `17.1 FPS` and minute 3 (`13:52:41Z`) reported **`13.8 FPS`** (`0.0 ms` host GPU wait, `6,319/7,142 MiB` VRAM, `872 MiB` shared, `374 MiB` ray tracing, `712 MiB` layer host memory).
- **Memory & termination**: Pager logged `6,714,147` budget refusals in 60 s (`3,000.0/3,000.0 MB`) and `0` arena-room refusals. At `19:21:07 IST`, pipeline retention paused when Windows commit headroom hit `1,256 MiB` (`33,588/34,845 MiB`). At `19:22:46 IST`, the title hit an unhandled Breakpad `0x80000003` with `memory.load_percent=98` (`system.memory.free=382,380 KB`, `system.memory.swap.free=1,262,420 KB`).

### v0.2 changelog

- `1a5f2ad` backports the guarded half-precision shader path. Only supported guest half operations use native hardware half arithmetic. Software adapters and incapable devices keep the existing lowering. Conversion and multiply-add edge cases retain their tested rounding. The launcher enables the candidate path, and `-WideShaderMath` selects the old lowering on the same executable for isolation. The existing NVIDIA foliage workaround remains. [Upstream implementation](https://github.com/larpcity/larp/pull/3600)
- `e33be6d` avoids repeated texture-slot tree lookups and updates repeated placements in place under the registry lock. Address-ordered lookups retain the ordered map. [Upstream streaming work](https://github.com/larpcity/larp/pull/4495)
- `654d8e5` enqueues and signals independent buffer DMA before CPU texture preparation. Readback-object uploads remain on the graphics queue after mip/texture work. Sparse tile dependencies and the consumer fence stay in place. This can overlap part of the measured 1.60 ms copy-related gap. It does not remove the whole 13.92 ms unsent gap. [Queue ordering change](https://github.com/larpcity/larp/pull/2253)
- `96d4def` makes the candidate identifiable and adds exact counts of present intervals exceeding the 21 and 30 FPS budgets to `-Measure`. Shader translations use a changed content key. Old files stay available and native-half and wide modes warm independently. Time the second traversal after pipelines settle.

### Next measurement and rollback

1. Run `.\Play-Optimized.cmd -Measure` from the installation directory. Start with FG off. Warm the same route, note local clock times, and drive for 150 s. A separate 150 s walking segment tests the 30 FPS requirement. Keep weather, traffic, camera, resolution, power mode and F10 settings comparable. Give the owner the exact measured misses and p99 from full windows inside each scene. Repeated runs are needed for scene variability. One trace cannot certify every possible route.
2. If the candidate misses, compare a separate `-Measure -GpuTimings` capture of the same stretch to the table. If the unsent gap dominates, use an elevated `wpr -start CPU -start GPU -filemode`, drive one minute, then `wpr -stop "$PWD\logs\v02-drive.etl"`. Inspect readiness and stacks of render/submit threads in WPA. If active GPU time still exceeds budget, collect per-shader timings before changing visible effects. Bandwidth, occupancy and register pressure require hardware counters. Capture timings alone cannot choose a universally optimal worker count.
3. To roll back with the game closed, copy `larp.exe` and `launch-optimized.ps1` from `backups/vyre-v0.1.0-before-v0.2/` to `bin/`. The top-level `Play-Optimized.cmd` is also backed up. Verify the v0.1 hash above. No INI, save, cache or game file restoration is required.

### Other upstream candidates

The current stable upstream release was v1.3.0 at inspection. #3458 spans root signatures, binding lifetimes and shader generation, and its review includes fixes beyond the PR head. #1509 concerns raw loads and provable clamps; #3758 changes CFGs and translation identity. This target-group capture lacks per-shader data to justify stacking them. #1959 changes submission threading and hazards across lists; the fork already signals copies before final submission. #1485 concerns global-barrier deduplication and has no isolated benefit measured here. #1466 describes copy-queue wait attribution. #2634 and #5071 address different reset/lifetime problems. #4651 is an Intel Arc bug report. #4684 changes residency priority; the existing fork already assigns priorities, and this capture did not prove paging. GPU scatter #2883 was expressly disabled upstream on native Windows after a regression. [Root SRVs](https://github.com/larpcity/larp/pull/3458) · [Raw loads](https://github.com/larpcity/larp/pull/1509) · [CFG](https://github.com/larpcity/larp/pull/3758) · [Queue worker](https://github.com/larpcity/larp/pull/1959) · [Barriers](https://github.com/larpcity/larp/pull/1485) · [Copy waits](https://github.com/larpcity/larp/issues/1466) · [Alias heaps](https://github.com/larpcity/larp/pull/2634) · [GPU-owned spans](https://github.com/larpcity/larp/pull/5071) · [Arc issue](https://github.com/larpcity/larp/issues/4651) · [Residency](https://github.com/larpcity/larp/pull/4684) · [GPU scatter](https://github.com/larpcity/larp/pull/2883)

## Archived v0.1 engineering notes


The owner wants one playable `Play-Optimized.cmd`, full Series S detail, DLSS Quality and persistent, user-controlled F10 settings. Frame generation is available for play. Disable it in F10 for measurements. The acceptance targets are 30–40 genuine FPS indoors, 25+ in light outdoor scenes and 20+ through demanding drives. Visual correctness, input response and frame-time tails are acceptance criteria. The new build still needs a matched gameplay run.

| Item | Location relative to the installation root |
|---|---|
| Installation root | `<VYRE installation root>` |
| Active entry point | `Play-Optimized.cmd` → `bin/launch-optimized.ps1` → `bin/larp.exe` |
| Source | `source-v1.3.0`, branch `experiment/architecture-20261210` |
| Previous source checkpoint | `f2495a4` on the same branch |
| Working rollback and pre-change state | `backups/architecture-20261210/` |
| Baseline log | `logs/optimized-20261210-095821-839.err.log` |
| Build and validation evidence | `.build-tools/architecture-*.log` |
| User state | `data/` and `cache-optimized/`; the separate game installation is read-only |

### Implemented commits

| Commit | Change | How to verify or isolate it |
|---|---|---|
| `3c11ff2` | NVIDIA constant-buffer addressing fix and cache identity | Shader regression tests, then stationary and panning foliage captures |
| `3af51e7` | Remove two locked counter updates per budget rejection and unused clock reads | Compare lock timing, refusal count and CPU sampled stacks on the same drive |
| `bb96656` | Per-heap refresh completion and lifetime handling | D3D12 two-heap rebind test and an in-world draw comparison |
| `4c70c94` | Fewer pager index updates and successful-map memory reads | Fragmented small-page regression and repeated driving run |
| `dfcbe90` | Bounded texture layout cache with exact driver compatibility check | D3D12 direct-versus-cached test |
| `fdcc7da`, `2dd4d20` | Optional measurement launcher flags and title-present tail reporting | Run with `-Measure` and inspect timestamped intervals |

### Next actions for the continuing AI

1. Start with the newest **completed** measured session and the owner's location/time markers. Determine which complete intervals cover each scene. Report measured FPS, p95/p99, lows and worst spike next to the corresponding targets. Record whether foliage flickers while stationary, only on camera motion, or only after crossing a streaming boundary.
2. If a drive still exceeds 50 ms per genuine frame, match its time range to the GPU-timing run and ETW stacks. Prioritize the component that delays the next frame. High retry counts alone cannot distinguish expensive retries, useful title work or a queue starved for submissions. Check how much of the 3,000 MiB limit is in use and whether local GPU paging or Windows commit pressure accompanies the drop.
3. If foliage disappears with quiet streaming, capture the same camera view on the rollback binary and this build. Check mesh-stage user data, descriptor refreshes, LOD and resource residency in that order as evidence warrants. Keep the tested compiler fix isolated from future CFG changes.
4. Make one evidence-backed change at a time. Keep the job limit at two while the owner is playing. Deploy only after the game closes and the candidate passes its tests. Preserve the backups, saves, full textures, user settings and cache contents.

To reproduce the targeted build, start PowerShell in the installation root:

```powershell
$root = (Get-Location).Path
$env:RUSTUP_HOME = Join-Path $root '.build-tools/rustup'
$env:CARGO_HOME = Join-Path $root '.build-tools/cargo'
$env:PATH = (Join-Path $env:CARGO_HOME 'bin') + ';' + $env:PATH
$env:LARP_DXC_JOBS = '1'
$env:RUST_TEST_THREADS = '2'
Set-Location source-v1.3.0
git status --short --branch
cargo +1.98.1-x86_64-pc-windows-msvc test --locked --offline --release -j 2 -p larp-shader --features host --lib
cargo +1.98.1-x86_64-pc-windows-msvc test --locked --offline --release -j 2 -p larp-gpu --lib
cargo +1.98.1-x86_64-pc-windows-msvc test --locked --offline --release -j 2 -p larp-gpu --lib -- --ignored --exact draw::every_rebound_stride_table_lives_until_the_list_is_released texheap::repeated_texture_layouts_match_the_driver --nocapture --test-threads=1
cargo +1.98.1-x86_64-pc-windows-msvc build --locked --offline --release -j 2 -p larp
```

Run each command only after the preceding one succeeds. The release executable and symbols are in `target/release` under the source checkout.

## Baseline and scope

The installed v1.3.0-derived executable was SHA-256 `5e61b05181afe358358b5f776286d05204ed4100bcdc6143e98de58a5cc7eeac`. Commit `f2495a4` checkpoints the local source, including 29 previously uncommitted files. The installed binary is the rollback authority. A source checkpoint alone does not prove bit-for-bit reproducibility of an existing executable.

The archived 09:58 local-time session selected the RTX 5050 and created DLSS Quality at 1280×720 into 1920×1080, preset M. Frame generation changed during the session. It has no matched route or frame-generation-off before/after pair. The owner's observations remain the baseline: about 24 FPS indoors, 19–25 outdoors, 14–15 in heavy driving and a 12 FPS 1% low. The driving target requires reducing roughly 67–71 ms to 50 ms per genuine frame.

## Rendering and submission

The loader maps the title for native x86-64 execution. HLE replaces selected platform and graphics calls. The title records lists through its render workers. LARP tracks resource views, stage bindings and memory copies, translates console shaders to DXIL, builds PSOs and sends graphics, compute and copy work to D3D12. At present, the title's rendered frame reaches the upscaler and, if selected, the separate frame generation path. Total CPU utilization includes simulation, recording, driver and streaming workers. The host's GPU wait field covers only time spent in the measured wait.

- **NVIDIA graphics user data.** Integrated upstream `038c34e` with the fork's existing NVIDIA float-mode detection and both cache identities. A dynamic zero supplied by the host makes the graphics-stage constant-buffer row address depend on a runtime value. This addresses a demonstrated stale-read path on NVIDIA that can corrupt otherwise valid draws. Compute keeps its original addressing. Tracking the host's NVIDIA flag separately from optional float transforms prevents incompatible cache reuse. Local foliage needs an in-world check. Streaming starvation and the title's native LOD/alpha transitions can independently affect the same view. [Driver reproduction and patch](https://github.com/larpcity/larp/pull/2811) · [Visual defect](https://github.com/larpcity/larp/issues/433) · [Foliage report](https://github.com/larpcity/larp/issues/3220)
- **Indexed views.** In `draw.rs`, one process-wide frame stamp and one list-wide sentinel could suppress the first refresh of a *different* descriptor heap. The stamp could also become visible before scheduling completed. Each host heap now owns its completion stamp and recorder mutex. The release store follows refresh scheduling. The second heap's partial range of a shared buffer gets its own refresh. The regression exercises two live heaps on one D3D12 list and checks both passes, retention until release and removal on destruction. Ordering between submitted command lists still follows the existing scheduler.
- **Existing changes.** Retained the published-span cache, concurrent shader-compile deduplication, fence wait/wake path, and thread-local cache of pointers to shared atomic tracking cells. The latter only serves the added recording contexts and retains cells for distinct record addresses. Session monitoring is diagnostic. Menu/preset, hook, save-setting and locale changes are part of the preserved checkpoint. Alias-heap priority is an OS residency hint. Reclaiming resources in flight or globally promoting heaps would require stronger evidence. [Heap spans](https://github.com/larpcity/larp/pull/4178) · [Pipeline workers](https://github.com/larpcity/larp/pull/4434) · [Fence waits](https://github.com/larpcity/larp/pull/4477)
- **Shader CFG.** Upstream merged branch pruning, block coalescing and trampoline threading. Its source changes trigger translation-cache invalidation. The captures here lack per-pass GPU time and local shader-equivalence evidence for this backport. It remains a separate experiment after the foliage comparison. Increasing the five render workers also activates additional title context handling and disables async compute on that path. A forced worker count or affinity mask could lose concurrency. [CFG patch and cache impact](https://github.com/larpcity/larp/pull/3758)

## Streaming and limited memory

Console addresses can refer to memory accessible to both processors. On this laptop the pager backs its arena with committed system pages. GPU geometry pieces, placed textures, shadows of title buffers and staging allocations have separate lifetimes. DirectStorage tracks overlapping destinations through completion, which protects pages from reuse while reads are outstanding. GPU fences protect submitted resources. The title streaming limit, Windows commit headroom and the DXGI local-memory budget are three different constraints.

- The log recorded 8,446,775 budget refusals in 60 s with 2,999.9 MiB used out of 3,000 and zero arena-room refusals. Repeated attempts count repeatedly. Minute 21 had 6,913/7,142 MiB local use, 1,087 MiB shared and 1,027 MiB free *inside* the layer's GPU heaps, including 438 MiB in streamed-texture heaps. Internal free space is size- and pool-dependent. The log does not identify physically evicted bytes or show that the 3,000 MiB cap can safely be raised.
- On the budget-refusal path both counter updates now use the writer serialization already supplied by the title lock. Sampling reads cumulative deltas. Ordinary play skips clock reads for commit/decommit and storage overlap timing when neither debug logging nor GPU profiling consumes them. The allocator still checks the budget and sets the starvation flag on every affected preflight.
- Successful resource maps now aggregate block charges and CPU/GPU chunk counts during allocation. They no longer reread every guest chunk in a separate accounting pass. Failed maps unwind their partial allocations as before. Small-page bookkeeping skips removal/reinsertion when the longest free run stays in the same bucket. Allocation order, page sizes and texture data are preserved.
- An exact-description, per-thread cache in the D3D12MA shim reuses successful driver allocation-layout answers for repeated texture shapes. Each entry includes device identity, and comparisons cover alignment, dimensions, format, sample count and quality, layout and flags. It holds at most 64 entries per calling thread and owns no textures or heaps. Heap growth policy, the 4 KiB placement fallback and GPU lifetime tracking still execute. A D3D12 test compares answers to direct driver queries including collisions and alternate formats.
- The need for a structural memory change depends on the next drive. At 8 GB, correlate retry rates and frame times with DXGI paging packets, free blocks and system commit. At 6 GB, test the existing automatic budget on a real adapter and measure retained mips at the same visual settings. At 4 GB, identify the mandatory live set and largest required contiguous heap before tuning retention. Prototype shrinking *idle* pools only after fences retire them, with hysteresis and a regrowth counter. Reserve headroom for Windows and protect visible mips. These are validation gates for future work, with no performance claim for untested GPUs.

## Gameplay capture

1. Open F10, select Series S, full textures, DLSS Quality at 1920×1080, and turn frame generation off. Keep weather, time, save, camera, power mode and all other settings fixed. Allow the first shader rebuild and drive the route once to warm it.
2. From the installation folder run `.\Play-Optimized.cmd -Measure`. Spend at least 150 seconds each in the same interior, a repeatable outdoor walk, and a dense high-speed drive. Note wall-clock start/end times and repeat the same route. Use only complete roughly one-minute intervals inside a segment. Record a stationary view and slow pan of the same trees. Reject a run with missing foliage, new pop-in, crashes or worse responsiveness.
3. In the matching timestamped `logs/optimized-*.err.log`, search for `title present interval`. Each line reports genuine title-present FPS, median/p95/p99 and worst milliseconds, plus FPS from the mean of the slowest 1% and 0.1% of intervals. A 0.1% low represents very few samples per minute. Longer route repetitions improve confidence. A single slowest interval over 50 ms misses a strict per-frame driving target for that interval.
4. For diagnosis repeat the problem segment separately using `.\Play-Optimized.cmd -Measure -GpuTimings`. This enables asynchronous per-target and queue timestamp reporting and sampled pager timings. It adds overhead. For CPU attribution, in elevated PowerShell run `wpr -start CPU -start GPU -filemode` after loading the route, drive for 60 seconds, then run `wpr -stop "$PWD\logs\drive.etl"` from the installation folder. WPA CPU sampled stacks, thread ready/wait time, GPU queue timelines and video-memory paging events distinguish a delayed recorder from shader execution or paging. Keep the matching release PDB under `source-v1.3.0/target/release`. ETW can contain activity from other processes, so keep the trace local.
5. For the rollback binary use the same save, F10 settings and route, with F9 medium and identical ETW capture. The historical binary predates the text interval reporter. Archive both logs and any lossless screenshots. Runtime responsiveness and foliage behavior require this interactive comparison.

## Cache and rollback

The translation cache is content-addressed. The translated shader sources and cache identity changed for the correctness fix, so the first run can retranslate shaders. Allow it to finish before measuring. Retain the existing cache for compatible content. Driver PSO reuse depends on resulting bytecode and adapter/driver identity. A later rollback can require warmup.

Close the game. From the installation root in PowerShell:

```powershell
$backup = '.\backups\architecture-20261210'
(Get-FileHash "$backup\larp.exe").Hash
Copy-Item -LiteralPath "$backup\larp.exe" -Destination '.\bin\larp.exe' -Force
Copy-Item -LiteralPath "$backup\launch-optimized.ps1" -Destination '.\bin\launch-optimized.ps1' -Force
Copy-Item -LiteralPath "$backup\Play-Optimized.cmd" -Destination '.\Play-Optimized.cmd' -Force
(Get-FileHash '.\bin\larp.exe').Hash
```

Both hashes should equal the baseline above. The three copies restore the former executable and launcher and preserve current F10 preferences, saves and cache. The pre-change INIs are archived separately for intentional settings recovery.
