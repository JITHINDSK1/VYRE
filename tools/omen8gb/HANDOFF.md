# LarpCity v1.3.0 — maintainer handoff, December 10, 2026

## Start here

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
