$ErrorActionPreference = 'Stop'
$install = Split-Path -Parent $PSScriptRoot
$gameDir = (Get-Content -LiteralPath (Join-Path $install 'game-dir.txt') -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $title -PathType Leaf)) { throw "Could not find the configured game: $title" }
$exe = Join-Path $PSScriptRoot 'larp-optimized.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Could not find the optimized executable: $exe" }
Get-ChildItem Env:LARP_* | ForEach-Object { Remove-Item "Env:$($_.Name)" }
$env:LARP_DATA_DIR = Join-Path $install 'data'
$env:LARP_CACHE_DIR = Join-Path $install 'cache-optimized'
$env:LARP_DLSS_PATH = Join-Path $PSScriptRoot 'dlss'
$env:LARP_FSR_PATH = Join-Path $PSScriptRoot 'fsr'
$env:LARP_FRAME_RATE = '60'
$env:LARP_UPSCALER = 'dlss'
$env:LARP_UPSCALER_SCALE = 'quality'
$env:LARP_FRAME_GENERATION = 'off'
$env:LARP_RESOLUTION = '1920x1080'
$env:LARP_TEXTURE_DETAIL = 'full'
$env:LARP_DISPLAY_MODE = 'windowed'
$env:LARP_DS_TRIGGERS = '1'
$env:LARP_PROMPTS = 'auto'
$env:LARP_TRAINER = '1'
$logs = Join-Path $install 'logs'
[void][IO.Directory]::CreateDirectory($logs)
[void][IO.Directory]::CreateDirectory($env:LARP_CACHE_DIR)
$log = Join-Path $logs ('optimized-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$args_ = @('run', ('"' + $title + '"'), '--execute', '--console', 'series-s', '--stream-budget', '3000', '--', '-skipToIIS')
Write-Host 'Series S | 1920x1080 | DLSS Quality | frame generation off | 3000 MiB streaming'
$p = Start-Process -FilePath $exe -ArgumentList $args_ -WorkingDirectory $install -Wait -PassThru -NoNewWindow -RedirectStandardOutput "$log.out.log" -RedirectStandardError "$log.err.log"
$sizes = @(Select-String -LiteralPath "$log.err.log" -Pattern 'DLSS: feature made render=(\d+x\d+) output=(\d+x\d+)' |
    ForEach-Object { $_.Matches[0].Groups[1].Value + ' -> ' + $_.Matches[0].Groups[2].Value } | Sort-Object -Unique)
if (!$sizes.Count) { Write-Warning 'No DLSS feature creation was recorded. Image mode could not be verified.' }
elseif ($sizes.Count -eq 1 -and $sizes[0] -eq '1280x720 -> 1920x1080') { Write-Host "Verified DLSS dimensions: $($sizes[0])" }
else { Write-Warning "Unexpected DLSS dimensions: $($sizes -join ', ')" }
if (Select-String -Quiet -LiteralPath "$log.err.log" -Pattern 'frame generation: on,|frame generation: feature made') {
    Write-Warning 'The runtime reported frame generation. Exclude this session from base-FPS comparisons.'
}
Write-Host "Exit $($p.ExitCode). Logs: $log.out.log and $log.err.log"
exit $p.ExitCode
