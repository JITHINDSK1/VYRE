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
    reflex = 'on'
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
            $comment = ''
            if ($matches[2] -match '([;#].*)$') { $comment = ' ' + $matches[1].TrimEnd() }
            if ($section -eq 'picture' -and $picturePreset.Contains($k)) {
                $seenPicture[$k] = $true
                $lines.Add("$k = $($picturePreset[$k])$comment")
                continue
            }
            if ($section -eq 'untested') {
                $lines.Add("$k = default$comment")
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
$menuMap['stream_budget'] = '3000'

$menuLines = foreach ($k in $menuMap.Keys) { "$k = $($menuMap[$k])" }
[IO.File]::WriteAllText($menuPath, ($menuLines -join "`r`n") + "`r`n", [Text.UTF8Encoding]::new($false))

Write-Host 'VYRE v0.1.0-alpha | VYRE OMEN RTX 5050 Optimized preset restored:'
Write-Host '  Console: Series S | Display: Borderless (1920x1080) | Frame cap: 60'
Write-Host '  Upscaler: DLSS Quality | Frame Gen: Off (user-controlled) | Reflex: On'
Write-Host '  Texture detail: Full | Stream budget: 3000 MB | [untested]: Series S defaults'
Write-Host "  Backup saved to: $bakDir"
Write-Host '  Saves, storage, and cache-optimized\ were untouched.'
