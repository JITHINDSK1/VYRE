$ErrorActionPreference = 'Stop'
$install = Split-Path -Parent $PSScriptRoot
$profileDir = Join-Path $install 'data\7952987A'
$settingsPath = Join-Path $profileDir 'settings.ini'
$menuPath = Join-Path $profileDir 'menu_style.ini'

if (Get-Process larp -ErrorAction SilentlyContinue) {
    throw 'VYRE (larp.exe) is currently running. Close the game before resetting settings.'
}
if (!(Test-Path -LiteralPath $profileDir -PathType Container)) {
    [void][IO.Directory]::CreateDirectory($profileDir)
}

# Back up current configuration before resetting.
$bakDir = Join-Path $install ('backups\preset-reset-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
[void][IO.Directory]::CreateDirectory($bakDir)
if (Test-Path -LiteralPath $settingsPath -PathType Leaf) {
    Copy-Item -LiteralPath $settingsPath -Destination (Join-Path $bakDir 'settings.ini') -Force
}
if (Test-Path -LiteralPath $menuPath -PathType Leaf) {
    Copy-Item -LiteralPath $menuPath -Destination (Join-Path $bakDir 'menu_style.ini') -Force
}

$picturePreset = [ordered]@{
    language = 'default'
    resolution = '1920x1080'
    frame_rate = '60'
    upscaler = 'dlss'
    upscaler_mode = 'quality'
    upscaler_sharpening = '0.3'
    hud_placement = 'default'
    hud_scale = 'default'
    exposure = '0.0'
    frame_generation = 'off'
    frame_generator = 'dlss'
    reflex = 'boost'
    texture_detail = 'full'
    nvapi_cvv = 'default'
    first_person = 'off'
    scaling_mode = '1/1'
    taa = 'default'
    motion_blur = 'off'
    motion_blur_limit = 'default'
    motion_blur_scale = 'default'
    gamma = 'default'
    sync_interval = 'default'
}

$untestedPreset = @{
    desired_fps = '30'
    directional_shadow_quality = 'medium'
    reflection_quality = 'medium'
    volumetrics_quality = 'medium'
    bvh_quality = 'low'
    grass_lod = '0.75'
    rt_local_shadows = 'medium'
    rt_lod_light_shadows = 'off'
    rt_dynamic_shadows = 'off'
    ssro_sample_count = '2'
    volumetrics_lighting_quality = 'medium'
    water_lighting_quality = 'medium'
}

if (Test-Path -LiteralPath $settingsPath -PathType Leaf) {
    $lines = [System.Collections.Generic.List[string]]::new()
    $section = ''
    $seenPicture = @{}
    foreach ($line in Get-Content -LiteralPath $settingsPath) {
        $trimmed = $line.Trim()
        if ($trimmed -match '^\[([^\]]+)\]$') {
            $section = $matches[1].ToLowerInvariant()
            $lines.Add($line)
            continue
        }
        if ($trimmed -and -not $trimmed.StartsWith(';') -and -not $trimmed.StartsWith('#') -and $line -match '^\s*([A-Za-z0-9_]+)\s*=(.*)$') {
            $k = $matches[1]
            $rhs = $matches[2]
            $comment = ''
            if ($rhs -match '([;#].*)$') { $comment = ' ' + $matches[1].TrimEnd() }
            if ($section -eq 'picture' -and $picturePreset.Contains($k)) {
                $seenPicture[$k] = $true
                $lines.Add("$k = $($picturePreset[$k])$comment")
                continue
            }
            if ($section -eq 'untested') {
                $val = if ($untestedPreset.ContainsKey($k)) { $untestedPreset[$k] } else { 'default' }
                $lines.Add("$k = $val$comment")
                continue
            }
        }
        $lines.Add($line)
    }
    foreach ($k in $picturePreset.Keys) {
        if (-not $seenPicture.ContainsKey($k)) {
            $lines.Add("$k = $($picturePreset[$k])")
        }
    }
    [IO.File]::WriteAllText($settingsPath, ($lines -join "`r`n") + "`r`n", [Text.UTF8Encoding]::new($false))
} else {
    $out = [System.Collections.Generic.List[string]]::new()
    $out.Add('[picture]')
    foreach ($k in $picturePreset.Keys) { $out.Add("$k = $($picturePreset[$k])") }
    [IO.File]::WriteAllText($settingsPath, ($out -join "`r`n") + "`r`n", [Text.UTF8Encoding]::new($false))
}

$resetMenuKeys = @(
    'card_budget', 'stretch', 'no_tearing', 'hdr', 'dlss_preset', 'fg_backend',
    'mfg_unlocker', 'fg_hudless', 'fg_pace_made', 'reflex_sleep', 'kept_mips_mb',
    'keep_drawn_pipelines', 'keep_world_load', 'residency_priority',
    'residency_alias_pool', 'audio_lock', 'cores', 'wait_spin_us',
    'pipeline_wait_ms', 'dstorage_staging_mb', 'opt_fence_wait',
    'descriptor_stripes', 'texture_at_cache', 'copy_memo',
    'performance_preset_backup', 'performance_preset_backup_upscaler_mode',
    'performance_preset_backup_texture_detail'
)

$menuMap = [ordered]@{}
if (Test-Path -LiteralPath $menuPath -PathType Leaf) {
    foreach ($line in Get-Content -LiteralPath $menuPath) {
        if ($line -match '^\s*([^=;#]+?)\s*=\s*(.*?)\s*$') {
            $k = $matches[1].Trim()
            $v = $matches[2].Trim()
            if ($k -and $v) { $menuMap[$k] = $v }
        }
    }
}
foreach ($rk in $resetMenuKeys) {
    if ($menuMap.Contains($rk)) { $menuMap.Remove($rk) }
}
$menuMap['console'] = 'series-s'
$menuMap['display_mode'] = 'borderless'
$menuMap['stream_budget'] = '3500'

$menuLines = foreach ($k in $menuMap.Keys) { "$k = $($menuMap[$k])" }
[IO.File]::WriteAllText($menuPath, ($menuLines -join "`r`n") + "`r`n", [Text.UTF8Encoding]::new($false))

Write-Host 'VYRE v0.3.0 | OMEN RTX 5050 Balanced Performance preset restored:'
Write-Host '  Console: Series S | Display: Borderless (1920x1080) | Frame cap: 60'
Write-Host '  Upscaler: DLSS Quality (0.3 sharp) | Frame Gen: Off | Reflex: Boost'
Write-Host '  Texture detail: Full | Stream budget: 3500 MB | Grass LOD: 0.75'
Write-Host '  Effects: Volumetrics/Sun Shadows/Reflections/Water/RT Local = Medium; Moving/Distant RT Shadows = Off; BVH = Low; SSRO = 2'
Write-Host "  Backup saved to: $bakDir"
Write-Host '  Saves, storage, and cache-optimized\ were untouched.'
