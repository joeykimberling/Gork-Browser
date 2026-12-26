#Requires -Version 5.1
<#
.SYNOPSIS
  Capture a Win32 window to PNG via PrintWindow(PW_RENDERFULLCONTENT),
  falling back to CopyFromScreen. Fails if the frame is nearly uniform.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][long]$Hwnd,
    [Parameter(Mandatory = $true)][string]$OutPath,
    [double]$UniformThreshold = 0.99,
    [switch]$AllowUniform
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

if (-not ('GorkCaptureNative' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class GorkCaptureNative {
    public const uint PW_RENDERFULLCONTENT = 2;
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
}
"@
}

function Test-UniformBitmap {
    param(
        [System.Drawing.Bitmap]$Bitmap,
        [double]$Threshold
    )
    $w = $Bitmap.Width
    $h = $Bitmap.Height
    if ($w -le 0 -or $h -le 0) { return $true }

    $stepX = [Math]::Max(1, [int]($w / 64))
    $stepY = [Math]::Max(1, [int]($h / 64))
    $counts = @{}
    $total = 0
    for ($y = 0; $y -lt $h; $y += $stepY) {
        for ($x = 0; $x -lt $w; $x += $stepX) {
            $c = $Bitmap.GetPixel($x, $y)
            $key = '{0:X2}{1:X2}{2:X2}' -f $c.R, $c.G, $c.B
            if ($counts.ContainsKey($key)) { $counts[$key]++ } else { $counts[$key] = 1 }
            $total++
        }
    }
    if ($total -eq 0) { return $true }
    $max = ($counts.Values | Measure-Object -Maximum).Maximum
    $ratio = [double]$max / [double]$total
    Write-Host ("uniform-check samples={0} dominant={1:P2} threshold={2:P2}" -f $total, $ratio, $Threshold)
    return ($ratio -ge $Threshold)
}

function Save-BitmapPng {
    param([System.Drawing.Bitmap]$Bitmap, [string]$Path)
    $dir = Split-Path -Parent $Path
    if ($dir -and -not (Test-Path $dir)) {
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
    }
    $Bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
}

$hwndPtr = [IntPtr]$Hwnd
if (-not [GorkCaptureNative]::IsWindow($hwndPtr)) {
    Write-Error "HWND $Hwnd is not a valid window"
    exit 2
}

$rect = New-Object GorkCaptureNative+RECT
if (-not [GorkCaptureNative]::GetWindowRect($hwndPtr, [ref]$rect)) {
    Write-Error "GetWindowRect failed for HWND $Hwnd"
    exit 2
}
$width = [Math]::Max(1, $rect.Right - $rect.Left)
$height = [Math]::Max(1, $rect.Bottom - $rect.Top)

$method = 'printwindow'
$bmp = New-Object System.Drawing.Bitmap $width, $height
$gfx = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $gfx.GetHdc()
$printed = $false
try {
    $printed = [GorkCaptureNative]::PrintWindow($hwndPtr, $hdc, [GorkCaptureNative]::PW_RENDERFULLCONTENT)
}
finally {
    $gfx.ReleaseHdc($hdc)
    $gfx.Dispose()
}

$needsFallback = (-not $printed) -or (Test-UniformBitmap -Bitmap $bmp -Threshold $UniformThreshold)
if ($needsFallback) {
    Write-Host "PrintWindow capture missing or uniform; falling back to CopyFromScreen"
    $bmp.Dispose()
    [void][GorkCaptureNative]::ShowWindow($hwndPtr, 9)
    [void][GorkCaptureNative]::SetForegroundWindow($hwndPtr)
    Start-Sleep -Milliseconds 200
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        $gfx.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size $width, $height))
        $method = 'copyfromscreen'
    }
    finally {
        $gfx.Dispose()
    }
}

$uniform = Test-UniformBitmap -Bitmap $bmp -Threshold $UniformThreshold
$finalPath = $OutPath
if ($OutPath -notmatch '_(printwindow|copyfromscreen)\.png$') {
    $base = [System.IO.Path]::ChangeExtension($OutPath, $null).TrimEnd('.')
    $finalPath = '{0}_{1}.png' -f $base, $method
}

Save-BitmapPng -Bitmap $bmp -Path $finalPath
$bmp.Dispose()
Write-Host "Wrote $finalPath method=$method uniform=$uniform"

if ($uniform -and -not $AllowUniform) {
    Write-Error "Captured frame is nearly uniform (black/blank screen detector)"
    exit 1
}
exit 0
