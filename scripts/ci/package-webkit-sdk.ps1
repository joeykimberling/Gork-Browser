#Requires -Version 5.1
<#
.SYNOPSIS
  Package a staged WebKit SDK into webkit-sdk-win-x64-<key>.zip + SHA256SUMS.txt.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$StageDir,
    [string]$WebKitRef,
    [string]$OutDir = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

$root = Get-GorkRepoRoot
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $root 'webkit-sdk-dist'
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

foreach ($required in @('include', 'lib', 'bin')) {
    $p = Join-Path $StageDir $required
    if (-not (Test-Path $p)) {
        throw "Stage dir missing $required/"
    }
}
if (-not (Test-Path (Join-Path $StageDir 'bin\WebKit2.dll'))) {
    throw "Stage dir missing bin\WebKit2.dll"
}

Get-ChildItem -Path $StageDir -Recurse -Filter '*.pdb' -ErrorAction SilentlyContinue | Remove-Item -Force

$pin = Get-GorkWebKitPin
$ref = Resolve-GorkWebKitRefToSha -RequestedRef $WebKitRef
$info = Complete-GorkWebKitSdkKey (Get-GorkWebKitSdkKey -WebKitRef $ref -ClangClVersion ([string]$pin.clang_cl_version))

$zipPath = Join-Path $OutDir $info.AssetName
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }

$manifest = [ordered]@{
    sdk_key        = $info.Key
    webkit_ref     = $info.WebKitRef
    msvc_version   = $info.MsvcVersion
    clang_cl       = $info.ClangCl
    manifest_hash  = $info.ManifestHash
    enable_content_extensions = $info.EnableContentExtensions
    webkit_patches = $info.PatchHash
    packaged_at    = (Get-Date).ToString('o')
    image_os       = $env:ImageOS
    image_version  = $env:ImageVersion
}
($manifest | ConvertTo-Json) | Set-Content -Path (Join-Path $StageDir 'sdk-manifest.json') -Encoding utf8

Compress-Archive -Path (Join-Path $StageDir '*') -DestinationPath $zipPath -CompressionLevel Optimal
$hash = Get-GorkSha256File $zipPath
$sums = Join-Path $OutDir 'SHA256SUMS.txt'
"{0}  {1}" -f $hash, $info.AssetName | Set-Content -Path $sums -Encoding ascii

Write-GorkOutput -Name 'sdk_key' -Value $info.Key
Write-GorkOutput -Name 'release_tag' -Value $info.ReleaseTag
Write-GorkOutput -Name 'asset_name' -Value $info.AssetName
Write-GorkOutput -Name 'zip_path' -Value $zipPath
Write-GorkOutput -Name 'sums_path' -Value $sums
Write-Host "Packaged $zipPath"
Write-Host "SHA256 $hash"
exit 0
