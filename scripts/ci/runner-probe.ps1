#Requires -Version 5.1
<#
.SYNOPSIS
  Log GitHub-hosted Windows runner capabilities used by Gork Browser CI/QA.
#>
[CmdletBinding()]
param(
    [string]$OutFile
)

$ErrorActionPreference = 'Continue'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

function Get-ToolVersion {
    param(
        [string]$Command,
        [string[]]$Arguments = @('--version')
    )
    $cmd = Get-Command $Command -ErrorAction SilentlyContinue
    if (-not $cmd) { return "not found ($Command)" }
    try {
        $out = & $cmd.Source @Arguments 2>&1 | Out-String
        return ($out.Trim() -replace '\s+', ' ')
    }
    catch {
        return "error invoking ${Command}: $($_.Exception.Message)"
    }
}

function Get-DriveFree {
    param([string]$Letter)
    $drive = Get-PSDrive -Name $Letter -ErrorAction SilentlyContinue
    if (-not $drive) { return "$Letter`: not present" }
    $freeGb = [math]::Round(($drive.Free / 1GB), 2)
    $usedGb = [math]::Round(($drive.Used / 1GB), 2)
    return "{0}: free={1} GiB used={2} GiB" -f $Letter, $freeGb, $usedGb
}

$lines = New-Object System.Collections.Generic.List[string]
function Add-Line([string]$Text) { $lines.Add($Text) | Out-Null }

Add-Line "=== Gork Browser runner probe ==="
Add-Line ("timestamp: {0}" -f (Get-Date).ToString('o'))
Add-Line ("hostname: {0}" -f $env:COMPUTERNAME)
Add-Line ("user: {0}" -f $env:USERNAME)
Add-Line ("UserInteractive: {0}" -f [Environment]::UserInteractive)
Add-Line ("session: {0}" -f (Get-Process -Id $PID).SessionId)
Add-Line ("ImageOS: {0}" -f $env:ImageOS)
Add-Line ("ImageVersion: {0}" -f $env:ImageVersion)
Add-Line ("OS: {0}" -f [System.Environment]::OSVersion.VersionString)
try {
    $os = Get-CimInstance Win32_OperatingSystem
    Add-Line ("OS caption: {0} build {1}" -f $os.Caption, $os.BuildNumber)
}
catch {
    Add-Line "OS caption: unavailable"
}

Add-Line ""
Add-Line "=== Visual Studio / MSVC ==="
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path $vswhere) {
    Add-Line ("vswhere: {0}" -f $vswhere)
    $vsPath = & $vswhere -latest -products * -property installationPath
    $vsVer = & $vswhere -latest -products * -property installationVersion
    $vsName = & $vswhere -latest -products * -property displayName
    Add-Line ("VS path: {0}" -f $vsPath)
    Add-Line ("VS version: {0}" -f $vsVer)
    Add-Line ("VS name: {0}" -f $vsName)
}
else {
    Add-Line "vswhere: not found"
}
Add-Line ("VCToolsVersion: {0}" -f $env:VCToolsVersion)
Add-Line ("MSVC toolset dir: {0}" -f (Get-GorkMsvcVersion))

$cl = Get-Command cl.exe -ErrorAction SilentlyContinue
if ($cl) {
    $clOut = cmd.exe /c "cl 2>&1" | Out-String
    Add-Line ("cl: {0}" -f (($clOut.Trim() -split "`n")[0]))
}
else {
    Add-Line "cl: not on PATH (vcvars not loaded yet)"
}

Add-Line ""
Add-Line "=== clang-cl ==="
$clangCandidates = @(
    'C:\Program Files\LLVM\bin\clang-cl.exe',
    'C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\Llvm\x64\bin\clang-cl.exe'
)
$clangOnPath = Get-Command clang-cl.exe -ErrorAction SilentlyContinue
if ($clangOnPath) { $clangCandidates = @($clangOnPath.Source) + $clangCandidates }
$seen = @{}
foreach ($c in $clangCandidates) {
    if (-not $c -or $seen.ContainsKey($c)) { continue }
    $seen[$c] = $true
    if (Test-Path $c) {
        $ver = & $c --version 2>&1 | Select-Object -First 1
        Add-Line ("clang-cl {0}: {1}" -f $c, $ver)
    }
    else {
        Add-Line ("clang-cl missing: {0}" -f $c)
    }
}

Add-Line ""
Add-Line "=== Rust ==="
Add-Line ("rustc: {0}" -f (Get-ToolVersion rustc @('-V')))
Add-Line ("cargo: {0}" -f (Get-ToolVersion cargo @('-V')))
Add-Line ("rustfmt: {0}" -f (Get-ToolVersion rustfmt @('--version')))
Add-Line ("clippy: {0}" -f (Get-ToolVersion cargo @('clippy', '--version')))

Add-Line ""
Add-Line "=== Disk ==="
Add-Line (Get-DriveFree 'C')
Add-Line (Get-DriveFree 'D')

Add-Line ""
Add-Line "=== Desktop / DPI ==="
try {
    Add-Type -AssemblyName System.Windows.Forms -ErrorAction Stop
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    Add-Line ("primary screen: {0}x{1}" -f $bounds.Width, $bounds.Height)
}
catch {
    Add-Line "primary screen: unavailable ($($_.Exception.Message))"
}
try {
    if (-not ('GorkDpiNative' -as [type])) {
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class GorkDpiNative {
    [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
}
"@
    }
    Add-Line ("GetDpiForSystem: {0}" -f [GorkDpiNative]::GetDpiForSystem())
}
catch {
    Add-Line "DPI: unavailable ($($_.Exception.Message))"
}

Add-Line ""
Add-Line "=== QA tools ==="
Add-Line ("pktmon: {0}" -f (Get-ToolVersion pktmon @('/?')))
$procdump = Get-Command procdump.exe, procdump64.exe -ErrorAction SilentlyContinue | Select-Object -First 1
if ($procdump) {
    Add-Line ("ProcDump: {0}" -f $procdump.Source)
}
else {
    $pdPaths = @(
        'C:\Tools\Procdump\procdump64.exe',
        'C:\Tools\procdump64.exe',
        'C:\Sysinternals\procdump64.exe'
    )
    $foundPd = $pdPaths | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($foundPd) { Add-Line ("ProcDump: {0}" -f $foundPd) }
    else { Add-Line "ProcDump: not found" }
}

Add-Line ""
Add-Line "=== Media Foundation codecs ==="
try {
    $h264 = Get-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows Media Foundation\HardwareMFT' -ErrorAction SilentlyContinue
    Add-Line ("MF HardwareMFT key present: {0}" -f [bool]$h264)
}
catch {
    Add-Line "MF HardwareMFT: unavailable"
}

$codecHints = @(
    @{ Name = 'H.264 decoder'; Path = 'HKLM:\SOFTWARE\Microsoft\Windows Media Foundation\ByteStreamHandlers\.mp4' },
    @{ Name = 'AAC decoder'; Path = 'HKLM:\SOFTWARE\Classes\MediaFoundation\Transforms' }
)
foreach ($hint in $codecHints) {
    Add-Line ("{0} registry present: {1}" -f $hint.Name, (Test-Path $hint.Path))
}

try {
    $mf = Join-Path $env:SystemRoot 'System32\mf.dll'
    $mfplat = Join-Path $env:SystemRoot 'System32\mfplat.dll'
    Add-Line ("mf.dll: {0}" -f (Test-Path $mf))
    Add-Line ("mfplat.dll: {0}" -f (Test-Path $mfplat))
    $h264mft = Get-ChildItem "$env:SystemRoot\System32" -Filter '*h264*' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name
    $aac = Get-ChildItem "$env:SystemRoot\System32" -Filter '*aac*' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name
    Add-Line ("System32 *h264*: {0}" -f (($h264mft -join ', ')))
    Add-Line ("System32 *aac*: {0}" -f (($aac -join ', ')))
}
catch {
    Add-Line "codec file probe failed: $($_.Exception.Message)"
}

Add-Line ""
Add-Line "=== qwinsta ==="
try {
    $qw = qwinsta 2>&1 | Out-String
    Add-Line $qw.TrimEnd()
}
catch {
    Add-Line "qwinsta unavailable"
}

$text = ($lines -join [Environment]::NewLine) + [Environment]::NewLine
Write-Host $text

if (-not $OutFile) {
    $artifactRoot = Join-Path (Get-GorkRepoRoot) 'qa-artifacts'
    if (-not (Test-Path $artifactRoot)) {
        New-Item -ItemType Directory -Force -Path $artifactRoot | Out-Null
    }
    $OutFile = Join-Path $artifactRoot 'runner-env.txt'
}
$outDir = Split-Path -Parent $OutFile
if ($outDir -and -not (Test-Path $outDir)) {
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
}
Set-Content -Path $OutFile -Value $text -Encoding utf8
Write-Host "Wrote $OutFile"
exit 0
