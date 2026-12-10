# VYRE v0.3.0 — OMEN RTX 5050 Launcher & Tooling Notes

> Independent optimization fork (`JITHINDSK1/VYRE`) based on [LarpCity](https://github.com/larpcity/larp) (`upstream/main` rebased + selective VYRE v0.3.0 optimizations).

The installed launcher reads user settings from the F10 menu and persisted INI files (`settings.ini`, `menu_style.ini`, and `options.ini`) without enabling diagnostic profiling by default.

For architecture changes, rebase history, selective quality adjustments, verification tests, cache behavior, validation commands and rollback instructions, see the [VYRE v0.3.0 handoff](HANDOFF.md). Use `Play-Optimized.cmd -Measure` for performance acceptance. Add `-GpuTimings` only for a separate diagnostic pass. Use `-WideShaderMath` to isolate native half arithmetic on the same executable.

## Launchers & Scripts

- `Play-Optimized.cmd` → `bin/launch-optimized.ps1` → `bin/larp.exe`: launches VYRE v0.3.0 with `LARP_CORES=free` (all 16 LPs across the Ryzen AI 7 350's shared 16 MiB L3), 8 subrender recording workers, `LARP_FP16_FULL=1`, persisted F10 preferences, saves, and private warmed cache (`cache-optimized\`). Keeps `larp.exe` binary name to preserve NVIDIA driver profile (`"Larp (shader heap)"`) compatibility.
- `-Measure`: optional flag (`.\Play-Optimized.cmd -Measure`) enabling genuine title-present interval reporting (including missed 50 ms / 21 FPS / 33.3 ms budgets and stage breakdowns in `logs/optimized-*.err.log`).
- `-GpuTimings`: optional diagnostic flag (`.\Play-Optimized.cmd -Measure -GpuTimings`) enabling per-target queue timestamps and sampled pager timings (adds diagnostic overhead).
- `Reset-OMEN-RTX5050-Preset.cmd` → `bin/reset-omen-preset.ps1`: backs up current `settings.ini` and `menu_style.ini` under `backups\preset-reset-*` and restores the **VYRE v0.3.0 OMEN RTX 5050 Balanced Performance** preset (Series S profile, borderless 1920x1080, 60 FPS cap, DLSS Quality, Frame Generation Off, Reflex Boost, Full textures, 3500 MB streaming budget, `bvh_quality=low`, `rt_dynamic_shadows=off`, `rt_lod_light_shadows=off`, medium shadows/volumetrics/reflections, `ssro_sample_count=2`) without touching saves, storage, or `cache-optimized\`.
- `bin/vyre-cache-gc.exe` (`tools/omen8gb/cache-gc`): read-only audit (`--audit`) and safe selective garbage collection (`--collect`) using exact shader `CacheKey` identities, `warm-manifest-v1.bin`, `VICBLOB1` validation, and `vyre-compat-epochs.tsv`. Preserves active v0.3.0 caches, v0.2.0 rollback compatibility (`--prune-rollback` optional), `created-*` inputs, `dstorage\`, and `images\`, and refuses deletion while `larp.exe` or compilers run.
- `capture-quality.ps1`: foreground DPI-aware PNG capture helper for side-by-side foliage/sharpness validation.

## Rollback

See [HANDOFF.md](HANDOFF.md) for v0.1.0 / v0.2.0 rollback backups (`backups/vyre-v0.1.0-before-v0.2/`, `backups/vyre-v0.2.0-before-v0.3/`) and exact validation procedure.
