# VYRE v0.2.0 experimental — OMEN RTX 5050 Launcher & Tooling Notes

> Independent optimization fork (`JITHINDSK1/VYRE`) based on [LarpCity](https://github.com/larpcity/larp) v1.3.0.

The installed launcher reads user settings from the F10 menu and persisted INI files (`settings.ini` and `menu_style.ini`) without forcing graphics overrides on startup.

For the current driving measurements, code changes, cache behavior, validation commands and v0.1 rollback, see the [driving benchmark handoff](HANDOFF.md). Use `Play-Optimized.cmd -Measure` for performance acceptance. Add `-GpuTimings` only for a separate diagnostic pass. Use `-WideShaderMath` to isolate native half arithmetic on the same executable.

## Launchers & Scripts

- `Play-Optimized.cmd` → `bin/launch-optimized.ps1` → `bin/larp.exe`: launches VYRE with your persisted F10 preferences, saves, and private warmed cache (`cache-optimized\`). Keeps the internal `larp.exe` binary name to preserve NVIDIA driver profile (`"Larp (shader heap)"`) compatibility.
- `-Measure`: optional flag (`.\Play-Optimized.cmd -Measure`) enabling genuine title-present interval reporting (`title present interval` and `title submit breakdown` every 60s in timestamped `logs/optimized-*.err.log`).
- `-GpuTimings`: optional diagnostic flag (`.\Play-Optimized.cmd -Measure -GpuTimings`) enabling per-target queue timestamps and sampled pager timings (adds diagnostic overhead).
- `Reset-OMEN-RTX5050-Preset.cmd` → `bin/reset-omen-preset.ps1`: backs up current `settings.ini` and `menu_style.ini` under `backups\preset-reset-*` and restores the **VYRE OMEN RTX 5050 Optimized** preset (Series S profile, borderless 1920x1080, 60 FPS cap, DLSS Quality, Frame Generation Off [user-controlled], Reflex On, Full textures, 3000 MB streaming budget) without touching saves, storage, or `cache-optimized\`.
- `capture-quality.ps1`: foreground DPI-aware PNG capture helper for side-by-side foliage/sharpness validation.

## Rollback

See [HANDOFF.md](HANDOFF.md) for historical March/December engineering baselines, exact benchmark validation procedure, and rollback instructions (`backups/architecture-20261210/`).
