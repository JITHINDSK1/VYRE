# Run after loading a save. Return to the game during the ten-second countdown.
param([ValidateSet('stationary','pan','borderless')][string]$View = 'stationary',
      [Parameter(Mandatory)][string]$InstallRoot)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $InstallRoot).Path
$paths = @('bin/larp.exe','world-walk-lab/bin/larp.exe','world-walk-lab/bin/larp-experimental.exe') |
    ForEach-Object { [IO.Path]::GetFullPath((Join-Path $root $_)) }
$games = @(Get-Process larp,larp-experimental -ErrorAction SilentlyContinue | Where-Object { $_.Path -in $paths })
if ($games.Count -ne 1) { throw 'Start the installed Series S build and load the test save first.' }
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
public static class LarpQualityWindow {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int left, top, right, bottom; }
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
    [DllImport("user32")] public static extern bool GetClientRect(IntPtr w, out Rect r);
    [DllImport("user32")] public static extern bool ClientToScreen(IntPtr w, ref Point p);
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
}
'@ -ReferencedAssemblies System.Drawing
Write-Host 'Return to the game. Capturing the visible client area in 10 seconds.'
Start-Sleep -Seconds 10
$previous = [LarpQualityWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ($previous -eq [IntPtr]::Zero) { throw 'Could not enable physical-pixel measurement.' }
try {
    $window = [LarpQualityWindow]::GetForegroundWindow()
    [uint32]$owner = 0
    [void][LarpQualityWindow]::GetWindowThreadProcessId($window,[ref]$owner)
    if ($owner -ne $games[0].Id) { throw 'The game must be in the foreground.' }
    $rect = New-Object LarpQualityWindow+Rect
    $origin = New-Object Drawing.Point
    if (!([LarpQualityWindow]::GetClientRect($window,[ref]$rect)) -or !([LarpQualityWindow]::ClientToScreen($window,[ref]$origin))) { throw 'Could not measure the game window.' }
    $area = New-Object Drawing.Rectangle($origin.X,$origin.Y,$rect.right,$rect.bottom)
    $monitor = [Windows.Forms.Screen]::FromHandle($window).Bounds
    Write-Host "Physical game client $($area.Width)x$($area.Height), monitor $($monitor.Width)x$($monitor.Height)"
    if (!$monitor.Contains($area)) { throw 'Part of the game client is off screen. Move it fully onto the panel and retry.' }
    $image = New-Object Drawing.Bitmap($area.Width,$area.Height)
    try {
        $graphics = [Drawing.Graphics]::FromImage($image)
        try { $graphics.CopyFromScreen($origin,[Drawing.Point]::Empty,$area.Size) } finally { $graphics.Dispose() }
        if ([LarpQualityWindow]::GetForegroundWindow() -ne $window) { throw 'Focus changed during capture.' }
        $directory = Join-Path $root 'logs\quality'
        [void][IO.Directory]::CreateDirectory($directory)
        $name = '{0}-{1}-{2}x{3}.png' -f (Get-Date -Format 'yyyyMMdd-HHmmss-fff'),$View,$area.Width,$area.Height
        $path = Join-Path $directory $name
        $image.Save($path,[Drawing.Imaging.ImageFormat]::Png)
        Write-Host $path
    } finally { $image.Dispose() }
} finally { [void][LarpQualityWindow]::SetThreadDpiAwarenessContext($previous) }
