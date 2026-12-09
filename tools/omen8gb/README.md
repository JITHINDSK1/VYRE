# OMEN 16 native 1080p experiment

Baseline source commit `f2d29fea48a920b608c2e750d25ebfe06e0288c2`, NVIDIA Windows v1.3.0. The profile requests Series S, 1920×1080, 1/1 title render scale, windowed presentation, full streamed texture detail, a 2,500 MB pool, and no PC upscaler, generated frames, or motion blur.

## What the stock run measured

These five-second samples were recorded on December 9, 2026. The log has no camera-direction markers. The user observed 16–19 FPS walking and about 28 FPS looking down.

| Window end (UTC) | FPS | Draws/frame | Submission preparation (ms/frame) | Recorded GPU wait (ms/frame) | Card busy |
|---|---:|---:|---:|---:|---:|
| 09:08:42 | 16.5 | 11,323 | 13.6 | 0.2 | 89% |
| 09:08:52 | 17.0 | 12,617 | 12.0 | 0.6 | 95% |
| 09:09:33 | 28.4 | 2,994 | 3.9 | 0.0 | 80% |
| 09:10:52 | 4.7 | 3,741 | 15.8 | 102.6 | 100% |

Submission preparation captures a portion of CPU work. GPU wait measures host waiting. Neither measures total shader time. At 09:09:18 the streaming pool reported 27,257,723 budget refusals over one minute and zero arena-space refusals. At 09:10:18 the count had fallen to 75,800. At startup there were 19,371 shader-cache hits and zero misses. Quality/native menu changes kept the title's own renderer selected. Those windows cannot measure a DLSS speedup.

## Changes

The pager now estimates the size of the caller-owned map before acquiring the title lock. The budget test, starvation flag, allocation and rollback remain synchronized. On preflight refusal it releases the lock before updating telemetry. This reduces work inside the critical section. Its effect on frame times needs a matched gameplay run.

With card timing enabled the pager reports interval refusal counts, commit/decommit CPU time, storage-overlap query time, and sampled title-lock acquisition time. Divide acquisition nanoseconds by samples with a positive count. This includes lock-call overhead. The sums across workers can overlap. The optional `targets` timing mode groups raster work by bound targets and first viewport, and compute by pipeline. Target labels describe the first color allocation (or depth for a depth-only pass). A label alone cannot identify the selected mip or temporal-history input.

## A/B procedure

Build from the repository root with `cargo build --release --locked -p larp`. For detailed frame capture build `cargo build --profile diag --locked -p larp --features diagnostics`. Use Windows PowerShell in this folder. Replace the install path below if needed.

```powershell
$install = 'C:\Games\larp-v1.3.0-windows-FULL\Larp'
.\compare.ps1 -InstallRoot $install -Build stock
.\compare.ps1 -InstallRoot $install -Build experimental
.\compare.ps1 -InstallRoot $install -Build experimental -Trace pipelines
.\compare.ps1 -InstallRoot $install -Build experimental -Trace targets
.\compare.ps1 -InstallRoot $install -Build experimental -Trace frame
```

Each invocation is a separate session. The runner copies the release runtime and user data once into `world-walk-lab` in the installation. Both builds share a new lab cache. The title path points to the existing game. Close the game before the initial copy. Warm both builds and load the same manual save for each comparison. The runner restores the profile before each run. Use trace-off runs for performance results. Alternate stock and experimental runs, reversing the order on the second pair.

Hold the camera facing the same street for 30 seconds, face straight down for 30 seconds, then walk the same route for 60 seconds. Record local start/end times. Keep camera, weather, save, input, and visual settings consistent. Compare window p50/p95/p99 and the largest present intervals. Capture full-resolution stills and a pan from the same spot, checking foliage edges, distant signs, pavement mips, pop-in and ghosting. Check responsiveness separately. Use per-frame capture for run-wide 1% and 0.1% lows.

Inspect the unique stdout and stderr logs under `world-walk-lab/logs`. Use pipeline timing to identify expensive graphics/compute programs and queue gaps, and target timing to inspect raster sizes. Timestamp collection adds overhead. In the frame build create an empty file named `now` in the printed capture folder at the test view. Inspect the operations, viewports, resource dimensions, views and temporal pass inputs. Half-resolution copies written by the stock PNG dumper cannot validate image sharpness. For the physical client PNG use `capture-quality.ps1 -InstallRoot $install` and return focus to the game.

For independent Series S quality trials the title exposes grass and object LOD, directional/local shadow quality and water-reflection dimensions. Several controls are marked untested in v1.3.0. Series X equivalence requires reference frames and pass measurements. Keep these controls fixed during the pager comparison.

Return to the installed Series S launcher to leave the lab. To restore motion blur in the original installation, restore the pre-change settings backup. The branch contains no game files, saves, machine logs or shader caches.
