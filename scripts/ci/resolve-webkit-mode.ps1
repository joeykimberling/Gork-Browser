#Requires -Version 5.1
<#
.SYNOPSIS
  Decide whether PR CI restores the keyed WebKit SDK or builds with the stub.
  Fail-fast once any webkit-sdk-* release exists, or when require_webkit_sdk=true.
#>
[CmdletBinding()]
param(
    [string]$UseStubWebKit = 'false',
    [string]$RequireWebKitSdk = 'false',
    [string]$Repo = $env:GITHUB_REPOSITORY
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

if ([string]::IsNullOrWhiteSpace($Repo)) {
    $Repo = 'joeykimberling/Gork-Browser'
}

$wantStub = Test-GorkTruthy $UseStubWebKit
$requireSdk = Test-GorkTruthy $RequireWebKitSdk

$keyInfo = Complete-GorkWebKitSdkKey (Get-GorkWebKitSdkKey -WebKitRef (Resolve-GorkWebKitRefToSha) -ClangClVersion '20.1.8')
Write-GorkOutput -Name 'sdk_key' -Value $keyInfo.Key
Write-GorkOutput -Name 'release_tag' -Value $keyInfo.ReleaseTag

$releases = @()
try {
    $raw = gh release list --repo $Repo --limit 100 --json tagName,isDraft
    if ($raw) {
        $releases = @($raw | ConvertFrom-Json | Where-Object { -not $_.isDraft -and $_.tagName -like 'webkit-sdk-*' })
    }
}
catch {
    Write-Host "gh release list failed: $($_.Exception.Message)"
}

$anySdkRelease = $releases.Count -gt 0
Write-Host "Existing webkit-sdk-* releases: $($releases.Count)"

if ($wantStub -and $requireSdk) {
    Write-Error "use_stub_webkit=true conflicts with require_webkit_sdk=true."
    exit 2
}

if ($wantStub) {
    Write-GorkStepSummary @'
## WebKit mode: stub (explicit)

use_stub_webkit=true was set. Backend CMake will receive -DGORK_USE_STUB_WEBKIT=ON.
This path exists so the Rust Win32 shell + C ABI can compile and test while the one-time webkit-sdk.yml build is still running.
'@
    Write-GorkOutput -Name 'mode' -Value 'stub'
    Write-GorkOutput -Name 'use_stub' -Value 'true'
    Write-GorkOutput -Name 'sdk_release_exists' -Value ($(if ($anySdkRelease) { 'true' } else { 'false' }))
    exit 0
}

# Probe whether the keyed asset exists without failing the step yet.
$fetch = Join-Path $PSScriptRoot 'fetch-webkit-sdk.ps1'
$probeDest = Join-Path (Get-GorkRepoRoot) 'webkit-sdk'
& $fetch -Destination $probeDest -AllowMissing
$sdkPresent = Test-Path (Join-Path $probeDest 'bin\WebKit2.dll')

if ($sdkPresent) {
    Write-GorkOutput -Name 'mode' -Value 'sdk'
    Write-GorkOutput -Name 'use_stub' -Value 'false'
    Write-GorkOutput -Name 'sdk_dir' -Value $probeDest
    Write-GorkOutput -Name 'sdk_release_exists' -Value 'true'
    Write-Host "Keyed WebKit SDK restored."
    exit 0
}

if ($requireSdk -or $anySdkRelease) {
    $why = if ($requireSdk) { 'require_webkit_sdk=true' } else { 'a webkit-sdk-* GitHub Release already exists' }
    Write-Error @"
Keyed WebKit SDK is required ($why) but the matching Release asset is missing.
PR CI never compiles WebKit from source.
Run .github/workflows/webkit-sdk.yml (workflow_dispatch) and wait for tag webkit-sdk-<key>.
"@
    exit 2
}

Write-GorkStepSummary @'
## WARNING: WebKit SDK release is not published yet

No webkit-sdk-* GitHub Release asset exists. PR CI is falling back to stub WebKit so the Rust Win32 shell and C ABI can compile and test immediately.

- Backend CMake: -DGORK_USE_STUB_WEBKIT=ON
- This fallback is temporary. After the first webkit-sdk.yml publish, missing keyed assets fail fast.
- Trigger the SDK build: Actions -> webkit-sdk -> Run workflow.
'@
Write-Warning "No webkit-sdk-* release exists yet; using GORK_USE_STUB_WEBKIT=ON for this run."
Write-GorkOutput -Name 'mode' -Value 'stub'
Write-GorkOutput -Name 'use_stub' -Value 'true'
Write-GorkOutput -Name 'sdk_release_exists' -Value 'false'
exit 0
