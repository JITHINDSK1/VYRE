# Run with Windows PowerShell. Both builds use the same private data and cache.
param(
    [Parameter(Mandatory)][string]$InstallRoot,
    [ValidateSet('stock','experimental')][string]$Build = 'experimental',
    [ValidateSet('off','pipelines','targets','frame')][string]$Trace = 'off'
)
$ErrorActionPreference = 'Stop'
$install = (Resolve-Path -LiteralPath $InstallRoot).Path
$lab = Join-Path $install 'world-walk-lab'
$bin = Join-Path $lab 'bin'
$experiment = Join-Path $PSScriptRoot '../../target/release/larp.exe'
if ($Trace -eq 'frame') { $experiment = Join-Path $PSScriptRoot '../../target/diag/larp.exe' }
$game = Join-Path ((Get-Content -LiteralPath (Join-Path $install 'game-dir.txt') -TotalCount 1).Trim()) 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $game -PathType Leaf)) { throw 'Configured title executable is missing.' }
if ($Build -eq 'experimental' -and !(Test-Path -LiteralPath $experiment)) { throw 'Build the experimental release first.' }
if ($Build -eq 'stock' -and $Trace -in 'targets','frame') { throw 'Target or frame inspection requires the experimental build.' }
[void][IO.Directory]::CreateDirectory($lab)
$lock = [IO.File]::Open((Join-Path $lab 'run.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
try {
    foreach ($folder in 'data','bin') {
        $to = Join-Path $lab $folder
        if (!(Test-Path -LiteralPath $to)) {
            $stage = Join-Path $lab ([guid]::NewGuid().ToString())
            Copy-Item -LiteralPath (Join-Path $install $folder) -Destination $stage -Recurse
            Move-Item -LiteralPath $stage -Destination $to
        }
    }
    $titleData = Join-Path $lab 'data/7952987A'
    foreach ($file in 'settings.ini','menu_style.ini') {
        $to = Join-Path $titleData $file
        if (Test-Path -LiteralPath $to) {
            Copy-Item -LiteralPath $to -Destination ($to + '.' + [guid]::NewGuid() + '.bak')
        }
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $to -Force
    }
    $exe = Join-Path $bin 'larp.exe'
    if ($Build -eq 'experimental') {
        $exe = Join-Path $bin 'larp-experimental.exe'
        Copy-Item -LiteralPath $experiment -Destination $exe -Force
    }
    $cache = Join-Path $lab 'cache'
    $logs = Join-Path $lab 'logs'
    foreach ($folder in $cache,$logs) { [void][IO.Directory]::CreateDirectory($folder) }
    Get-ChildItem Env:LARP_* | ForEach-Object { Remove-Item "Env:$($_.Name)" }
    $env:LARP_CACHE_DIR = $cache
    $env:LARP_DATA_DIR = Join-Path $lab 'data'
    $env:LARP_FRAME_RATE = '60'
    $env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
    $env:LARP_FSR_PATH = Join-Path $bin 'fsr'
    $env:LARP_DS_TRIGGERS = '1'
    $env:LARP_PROMPTS = 'auto'
    $env:LARP_TRAINER = '1'
    if ($Trace -eq 'targets') { $env:LARP_CARD_TIMES = 'targets' }
    if ($Trace -eq 'pipelines') { $env:LARP_CARD_TIMES = '1' }
    if ($Trace -eq 'frame') {
        $env:LARP_CAPTURE = Join-Path $logs ('frame-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
        [void][IO.Directory]::CreateDirectory($env:LARP_CAPTURE)
        Write-Host "At the test view press F7, or create a file named now in $env:LARP_CAPTURE."
    }
    $log = Join-Path $logs ("{0}-{1}-{2}" -f (Get-Date -Format 'yyyyMMdd-HHmmss-fff'),$Build,$Trace)
    $args_ = @('run', ('"' + $game + '"'), '--execute', '--console', 'series-s', '--stream-budget', '2500', '--', '-skipToIIS')
    $p = Start-Process -FilePath $exe -WorkingDirectory $lab -ArgumentList $args_ -PassThru -Wait -NoNewWindow -RedirectStandardOutput "$log.out.log" -RedirectStandardError "$log.err.log"
    Write-Host "Exit $($p.ExitCode). Logs: $log.out.log and $log.err.log"
    exit $p.ExitCode
} finally { $lock.Dispose() }
