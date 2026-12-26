#Requires -Version 5.1
<#
.SYNOPSIS
  Fail if CEF/Blink binaries are present in a staging directory or zip.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Path
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

$forbidden = Get-GorkForbiddenEngineNames
$scanRoot = $Path
$temp = $null

if (-not (Test-Path $Path)) {
    Write-Error "Path not found: $Path"
    exit 2
}

if ((Get-Item $Path).PSIsContainer -eq $false -and $Path.ToLowerInvariant().EndsWith('.zip')) {
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("gork-cef-scan-" + [guid]::NewGuid().ToString('n'))
    New-Item -ItemType Directory -Force -Path $temp | Out-Null
    Expand-Archive -Path $Path -DestinationPath $temp -Force
    $scanRoot = $temp
}

$hits = @()
Get-ChildItem -Path $scanRoot -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object {
    if ($forbidden -contains $_.Name) {
        $hits += $_.FullName
    }
}

if ($temp) {
    Remove-Item -Recurse -Force $temp
}

if ($hits.Count -gt 0) {
    Write-Error ("CEF/Blink binaries are forbidden in the WebKit-only package:`n - " + ($hits -join "`n - "))
    exit 1
}

Write-Host "No CEF/Blink binaries found under $Path ($($forbidden -join ', '))"
exit 0
