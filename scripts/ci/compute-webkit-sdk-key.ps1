#Requires -Version 5.1
<#
.SYNOPSIS
  Compute the deterministic WebKit SDK key used by webkit-sdk.yml and ci.yml.
#>
[CmdletBinding()]
param(
    [string]$WebKitRef,
    [string]$MsvcVersion,
    [string]$ClangClVersion = '20.1.8',
    [switch]$ResolveRemote
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

$pin = Get-GorkWebKitPin
if ([string]::IsNullOrWhiteSpace($ClangClVersion)) {
    $ClangClVersion = [string]$pin.clang_cl_version
}

if ($ResolveRemote) {
    $ref = Resolve-GorkWebKitRefToSha -RequestedRef $WebKitRef
}
else {
    $ref = Resolve-GorkWebKitRef -RequestedRef $WebKitRef
}

if ([string]::IsNullOrWhiteSpace($MsvcVersion)) {
    $MsvcVersion = Get-GorkMsvcVersion
}

$info = Complete-GorkWebKitSdkKey (Get-GorkWebKitSdkKey -WebKitRef $ref -MsvcVersion $MsvcVersion -ClangClVersion $ClangClVersion)

Write-Host "WEBKIT_REF=$($info.WebKitRef)"
Write-Host "MSVC_VERSION=$($info.MsvcVersion)"
Write-Host "CLANG_CL=$($info.ClangCl)"
Write-Host "MANIFEST_HASH=$($info.ManifestHash)"
Write-Host "SDK_KEY=$($info.Key)"
Write-Host "RELEASE_TAG=$($info.ReleaseTag)"
Write-Host "ASSET_NAME=$($info.AssetName)"

Write-GorkOutput -Name 'webkit_ref' -Value $info.WebKitRef
Write-GorkOutput -Name 'msvc_version' -Value $info.MsvcVersion
Write-GorkOutput -Name 'clang_cl' -Value $info.ClangCl
Write-GorkOutput -Name 'manifest_hash' -Value $info.ManifestHash
Write-GorkOutput -Name 'sdk_key' -Value $info.Key
Write-GorkOutput -Name 'release_tag' -Value $info.ReleaseTag
Write-GorkOutput -Name 'asset_name' -Value $info.AssetName

$info | ConvertTo-Json -Depth 4
exit 0
