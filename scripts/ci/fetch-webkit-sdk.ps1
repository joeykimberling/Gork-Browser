#Requires -Version 5.1
<#
.SYNOPSIS
  Download and SHA256-verify the keyed WebKit SDK GitHub Release asset.
  Fails fast with an actionable error if the asset is missing.
#>
[CmdletBinding()]
param(
    [string]$WebKitRef,
    [string]$Destination = '',
    [string]$Repo = $env:GITHUB_REPOSITORY,
    [string]$ReleaseTag = '',
    [string]$AssetName = '',
    [switch]$AllowMissing
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

if ([string]::IsNullOrWhiteSpace($Repo)) {
    $Repo = 'joeykimberling/Gork-Browser'
}

$root = Get-GorkRepoRoot
if ([string]::IsNullOrWhiteSpace($Destination)) {
    $Destination = Join-Path $root 'webkit-sdk'
}

$keyJson = & (Join-Path $PSScriptRoot 'compute-webkit-sdk-key.ps1') -WebKitRef $WebKitRef | Select-Object -Last 1
# compute-webkit-sdk-key writes human logs then a JSON object. Recompute locally to avoid parse issues.
$pin = Get-GorkWebKitPin
$ref = Resolve-GorkWebKitRefToSha -RequestedRef $WebKitRef
$info = Complete-GorkWebKitSdkKey (Get-GorkWebKitSdkKey -WebKitRef $ref -ClangClVersion ([string]$pin.clang_cl_version))

# Optional override lets PR CI restore a previously published SDK while a new
# keyed tag is still unpublished. SHA256 verification still uses that release.
if (-not [string]::IsNullOrWhiteSpace($ReleaseTag)) {
    $info.ReleaseTag = $ReleaseTag.Trim()
    if (-not [string]::IsNullOrWhiteSpace($AssetName)) {
        $info.AssetName = $AssetName.Trim()
    }
    elseif ($info.ReleaseTag -like 'webkit-sdk-*') {
        $fallbackKey = $info.ReleaseTag.Substring('webkit-sdk-'.Length)
        $info.AssetName = "webkit-sdk-win-x64-$fallbackKey.zip"
        $info.Key = $fallbackKey
    }
    Write-Host "Using explicit SDK release override tag=$($info.ReleaseTag) asset=$($info.AssetName)"
}

Write-Host "Looking for GitHub Release $($info.ReleaseTag) asset $($info.AssetName) on $Repo"

$gh = Get-Command gh -ErrorAction SilentlyContinue
if (-not $gh) {
    throw "GitHub CLI (gh) is required to download the WebKit SDK release asset."
}

$releaseJson = $null
try {
    $releaseJson = gh release view $info.ReleaseTag --repo $Repo --json tagName,assets,url 2>$null
}
catch {
    $releaseJson = $null
}

if (-not $releaseJson) {
    $msg = @"
WebKit SDK release asset is missing.

Expected:
  tag:   $($info.ReleaseTag)
  asset: $($info.AssetName)
  key material:
$($info.Material)

This CI job never compiles WebKit from source on pull requests.
Trigger the one-time SDK build:
  gh workflow run webkit-sdk.yml --repo $Repo -f webkit_ref=$($info.WebKitRef)

Or open Actions -> webkit-sdk -> Run workflow.
"@
    if ($AllowMissing) {
        Write-Warning $msg
        Write-GorkOutput -Name 'sdk_present' -Value 'false'
        Write-GorkOutput -Name 'sdk_key' -Value $info.Key
        Write-GorkOutput -Name 'sdk_dir' -Value ''
        exit 0
    }
    Write-Error $msg
    exit 2
}

$release = $releaseJson | ConvertFrom-Json
$assetNames = @($release.assets | ForEach-Object { $_.name })
if ($assetNames -notcontains $info.AssetName) {
    $msg = "Release $($info.ReleaseTag) exists but asset $($info.AssetName) is missing. Re-run .github/workflows/webkit-sdk.yml."
    if ($AllowMissing) {
        Write-Warning $msg
        Write-GorkOutput -Name 'sdk_present' -Value 'false'
        exit 0
    }
    Write-Error $msg
    exit 2
}

$downloadDir = Join-Path $root '.webkit-sdk-download'
if (Test-Path $downloadDir) { Remove-Item -Recurse -Force $downloadDir }
New-Item -ItemType Directory -Force -Path $downloadDir | Out-Null

gh release download $info.ReleaseTag --repo $Repo --dir $downloadDir --pattern $info.AssetName --pattern 'SHA256SUMS.txt'
if ($LASTEXITCODE -ne 0) {
    throw "gh release download failed for $($info.ReleaseTag)"
}

$zipPath = Join-Path $downloadDir $info.AssetName
$sumsPath = Join-Path $downloadDir 'SHA256SUMS.txt'
if (-not (Test-Path $zipPath)) {
    throw "Downloaded SDK zip is missing: $zipPath"
}
if (-not (Test-Path $sumsPath)) {
    throw "SHA256SUMS.txt is missing from release $($info.ReleaseTag)"
}

$expected = $null
Get-Content $sumsPath | ForEach-Object {
    if ($_ -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
        $name = $Matches[2].Trim()
        if ($name -eq $info.AssetName -or $name.EndsWith($info.AssetName)) {
            $expected = $Matches[1].ToLowerInvariant()
        }
    }
}
if (-not $expected) {
    throw "SHA256SUMS.txt does not contain an entry for $($info.AssetName)"
}

$actual = Get-GorkSha256File $zipPath
if ($actual -ne $expected) {
    throw "SHA256 mismatch for $($info.AssetName): expected $expected actual $actual"
}
Write-Host "SHA256 verified: $actual"

if (Test-Path $Destination) { Remove-Item -Recurse -Force $Destination }
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
Expand-Archive -Path $zipPath -DestinationPath $Destination -Force

$include = Join-Path $Destination 'include'
$lib = Join-Path $Destination 'lib'
$bin = Join-Path $Destination 'bin'
foreach ($required in @($include, $lib, $bin)) {
    if (-not (Test-Path $required)) {
        throw "Restored SDK is missing required directory: $required"
    }
}
$webkit2 = Join-Path $bin 'WebKit2.dll'
if (-not (Test-Path $webkit2)) {
    throw "Restored SDK is missing WebKit2.dll under $bin"
}

Write-GorkOutput -Name 'sdk_present' -Value 'true'
Write-GorkOutput -Name 'sdk_key' -Value $info.Key
Write-GorkOutput -Name 'sdk_dir' -Value $Destination
Write-GorkOutput -Name 'release_tag' -Value $info.ReleaseTag
Write-Host "WebKit SDK restored to $Destination"
exit 0
