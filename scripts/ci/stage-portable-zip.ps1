#Requires -Version 5.1
<#
.SYNOPSIS
  Stage a WebKit-only portable layout and zip it as gork-browser-win-x64.zip.
#>
[CmdletBinding()]
param(
    [string]$StageDir = '',
    [string]$ZipPath = '',
    [string]$SdkDir = '',
    [string]$BackendDir = '',
    [string]$ShellExe = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

$root = Get-GorkRepoRoot
if ([string]::IsNullOrWhiteSpace($StageDir)) { $StageDir = Join-Path $root 'dist\gork-browser-win-x64' }
if ([string]::IsNullOrWhiteSpace($ZipPath)) { $ZipPath = Join-Path $root 'gork-browser-win-x64.zip' }

if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

function Copy-IfExists([string]$Src, [string]$DstDir) {
    if ($Src -and (Test-Path $Src)) {
        Copy-Item -Force $Src $DstDir
        Write-Host "staged $(Split-Path -Leaf $Src)"
        return $true
    }
    return $false
}

# Shell
if ([string]::IsNullOrWhiteSpace($ShellExe)) {
    $candidates = @(
        (Join-Path $root 'target\x86_64-pc-windows-msvc\release\gork-browser.exe'),
        (Join-Path $root 'target\release\gork-browser.exe'),
        (Join-Path $root 'shell\target\release\gork-browser.exe')
    )
    $ShellExe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
[void](Copy-IfExists $ShellExe $StageDir)

# Backend DLLs
if ([string]::IsNullOrWhiteSpace($BackendDir)) {
    $backendCandidates = @(
        (Join-Path $root 'build\backend\Release'),
        (Join-Path $root 'build\backend'),
        (Join-Path $root 'backend\build\Release'),
        (Join-Path $root 'backend\build')
    )
    $BackendDir = $backendCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if ($BackendDir -and (Test-Path $BackendDir)) {
    Get-ChildItem -Path $BackendDir -Recurse -Include 'gork_backend.dll', 'gork_engine_wk.dll' -ErrorAction SilentlyContinue |
        ForEach-Object { Copy-Item -Force $_.FullName $StageDir }
}

# WebKit runtime from restored SDK
if ([string]::IsNullOrWhiteSpace($SdkDir)) {
    $SdkDir = Join-Path $root 'webkit-sdk'
}
$sdkBin = Join-Path $SdkDir 'bin'
if (Test-Path $sdkBin) {
    $runtimeNames = @(
        'WebKit2.dll',
        'WebKitWebProcess.exe',
        'WebKitNetworkProcess.exe',
        'WebKitGPUProcess.exe',
        'JavaScriptCore.dll',
        'WTF.dll',
        'libEGL.dll',
        'libGLESv2.dll',
        'MiniBrowserInjectedBundle.dll'
    )
    Get-ChildItem -Path $sdkBin -File | ForEach-Object {
        $ext = $_.Extension.ToLowerInvariant()
        if ($ext -in @('.dll', '.exe', '.dat', '.pak')) {
            Copy-Item -Force $_.FullName $StageDir
        }
    }
    $srcResources = Join-Path $sdkBin 'WebKit.resources'
    if (Test-Path $srcResources) {
        # Published SDK zips currently nest resources at
        # bin/WebKit.resources/WebKit.resources/{icons,media-controls,WebInspectorUI,...}.
        # Flatten that layout into <stage>/WebKit.resources/, and keep working
        # when a future SDK zip already has a flat bin/WebKit.resources/.
        $nestedResources = Join-Path $srcResources 'WebKit.resources'
        $copyFrom = $srcResources
        if (Test-Path $nestedResources) {
            $copyFrom = $nestedResources
        }
        $dstResources = Join-Path $StageDir 'WebKit.resources'
        if (Test-Path $dstResources) {
            Remove-Item -Recurse -Force $dstResources
        }
        New-Item -ItemType Directory -Force -Path $dstResources | Out-Null
        $resourceChildren = @(Get-ChildItem -LiteralPath $copyFrom -Force -ErrorAction SilentlyContinue)
        if ($resourceChildren.Count -gt 0) {
            Copy-Item -Recurse -Force -Path (Join-Path $copyFrom '*') -Destination $dstResources
        }
        Write-Host "staged WebKit.resources from $copyFrom"
    }
    foreach ($name in $runtimeNames) {
        $p = Join-Path $sdkBin $name
        if (Test-Path $p) { Copy-Item -Force $p $StageDir }
    }
}

# Bootstrap marker so QA jobs can download a package before the shell lands.
$marker = Join-Path $StageDir 'OPS_BOOTSTRAP.txt'
@"
Gork Browser portable staging
generated_at=$((Get-Date).ToString('o'))
commit=$($env:GITHUB_SHA)
shell_present=$(Test-Path (Join-Path $StageDir 'gork-browser.exe'))
backend_present=$(Test-Path (Join-Path $StageDir 'gork_backend.dll'))
engine_present=$(Test-Path (Join-Path $StageDir 'gork_engine_wk.dll'))
webkit_present=$(Test-Path (Join-Path $StageDir 'WebKit2.dll'))
"@ | Set-Content -Path $marker -Encoding utf8

if (Test-Path (Join-Path $root 'LICENSE')) {
    Copy-Item -Force (Join-Path $root 'LICENSE') $StageDir
}

& (Join-Path $PSScriptRoot 'check-no-cef.ps1') -Path $StageDir
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path (Join-Path $StageDir '*') -DestinationPath $ZipPath -CompressionLevel Optimal

& (Join-Path $PSScriptRoot 'check-no-cef.ps1') -Path $ZipPath
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-GorkOutput -Name 'stage_dir' -Value $StageDir
Write-GorkOutput -Name 'zip_path' -Value $ZipPath
Write-Host "Wrote $ZipPath"
exit 0
