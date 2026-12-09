# OMEN 16 RTX 5050 optimized build

Baseline source commit `f2d29fea48a920b608c2e750d25ebfe06e0288c2`, NVIDIA Windows v1.3.0. The profile requests Series S, 1920×1080, DLSS Quality, windowed presentation, full streamed texture detail, stock grass distance, a 3,000 MiB pool, and disabled frame generation and motion blur. DLSS Quality requests 1280×720 internally for 1920×1080 output. The launcher fixes the quality mode and frame-generation setting for the process.

## What the stock run measured

These historical 2,500 MiB samples predate the DLSS Quality profile. The five-second samples were recorded on December 9, 2026. The log has no camera-direction markers. The user observed 16–19 FPS walking and about 28 FPS looking down.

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

## Play

Open `Play-Optimized.cmd` in the installed LARP folder. It starts `bin/larp.exe`, uses the existing saves, and writes to a private warmed cache and timestamped logs. The deployment backup contains the verified original executable. Keeping the active filename preserves the NVIDIA application profile. GPU profiling is disabled during normal gameplay.

For a source rebuild use the pinned Rust toolchain and `cargo build --locked --release -p larp`. Back up the original executable before copying the build to `bin/larp.exe`, the CMD file to the installation root and `launch-optimized.ps1` to its bin directory. Back up existing INIs before applying the profile. Preserve unrelated personal settings. Seed `cache-optimized` from the stock cache with the game closed.

## Validation

Compare the optimized run with the archived stock windows above. Record the start and end of an ordinary walk, a dense city drive, and a lighter scene. Inspect the feature-creation line for DLSS Quality and 1920×1080 output, and confirm frame generation is off. Compare sharpness on distant signs, foliage stability, texture pop-in and motion response. The original log has no scene markers, so it provides historical context rather than a matched performance delta.

The 3,000 MiB stock session logged 24.4 million budget refusals in one minute, while Windows commit headroom fell to 1,631 MiB at another point. The GPU upload path was already active on the RTX 5050. Keep memory headroom and stream refusal rates in view alongside frame times. The normal, dense and lighter-scene targets are 30, 25 and 35–45 genuine FPS respectively. Qualification requires new gameplay measurements.

Selective fidelity controls include grass and object distance, directional/local shadow quality and water-reflection size. The title exposes these separately from the Series X profile. Equivalence with Series X and the cost in a particular scene need captures. The supplied profile restores the title grass distance and retains full textures, lighting and reflection defaults.

For rollback, close the game, restore the original executable from the deployment backup to `bin/larp.exe`, restore the original settings.ini, and use the stock launcher. Reverting the executable requires no cache deletion.
