param([switch]$Intro, [switch]$Measure, [switch]$GpuTimings, [switch]$WideShaderMath)
$ErrorActionPreference = 'Stop'
$install = Split-Path -Parent $PSScriptRoot
$gameDir = (Get-Content -LiteralPath (Join-Path $install 'game-dir.txt') -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $title -PathType Leaf)) { throw "Could not find the configured game: $title" }
$exe = Join-Path $PSScriptRoot 'larp.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Could not find executable: $exe" }

# Clear inherited LARP_* vars so only F10 / INI settings control graphics & performance.
Get-ChildItem Env:LARP_* | ForEach-Object { Remove-Item "Env:$($_.Name)" }

$env:LARP_DATA_DIR = Join-Path $install 'data'
$env:LARP_CACHE_DIR = Join-Path $install 'cache-optimized'
$env:LARP_DLSS_PATH = Join-Path $PSScriptRoot 'dlss'
$env:LARP_FSR_PATH = Join-Path $PSScriptRoot 'fsr'
$env:LARP_TRAINER = '1'
# Ryzen AI 7 350 shares a single 16 MiB L3 cache across all 8 cores (4 Zen 5 + 4 Zen 5c).
# Keep threads unpinned across all 16 logical processors instead of saturating 4 cores (0x3333).
$env:LARP_CORES = 'free'
# Match the 8 physical cores without oversubscribing when unpinned across all 16 LPs.
$env:LARP_SUBRENDER_WORKERS = '8'
# Only guest half operations supported by the translator use native hardware half.
if (-not $WideShaderMath) { $env:LARP_FP16_FULL = '1' }
if ($Measure) { $env:LARP_TITLE_FRAME_STATS = '1' }
if ($GpuTimings) { $env:LARP_CARD_TIMES = 'targets' }

$logs = Join-Path $install 'logs'
[void][IO.Directory]::CreateDirectory($logs)
[void][IO.Directory]::CreateDirectory($env:LARP_CACHE_DIR)
$log = Join-Path $logs ('optimized-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))

$args_ = @('run', ('"' + $title + '"'), '--execute', '--')
if (-not $Intro) { $args_ += '-skipToIIS' }

Write-Host 'VYRE v0.3.0 (LarpCity v1.3.0 fork)'
Write-Host 'CPU: all 16 LPs unlocked (LARP_CORES=free, 8 recording workers) | Settings: data\7952987A\'
$p = Start-Process -FilePath $exe -ArgumentList $args_ -WorkingDirectory $install -Wait -PassThru -NoNewWindow -RedirectStandardOutput "$log.out.log" -RedirectStandardError "$log.err.log"

$sizes = @(Select-String -LiteralPath "$log.err.log" -Pattern 'DLSS: feature made render=(\d+x\d+) output=(\d+x\d+)' |
    ForEach-Object { $_.Matches[0].Groups[1].Value + ' -> ' + $_.Matches[0].Groups[2].Value } | Sort-Object -Unique)
if ($sizes.Count) {
    Write-Host "Active DLSS dimensions: $($sizes -join ', ')"
}
Write-Host "Exit $($p.ExitCode). Logs: $log.out.log and $log.err.log"
exit $p.ExitCode
