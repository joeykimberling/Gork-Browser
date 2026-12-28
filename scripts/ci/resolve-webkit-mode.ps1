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
    $raw = gh release list --repo $Repo --limit 100 --json tagName,isDraft,publishedAt,createdAt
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

# A new SDK key (for example ENABLE_CONTENT_EXTENSIONS=ON) is unpublished until
# webkit-sdk.yml lands on main. PR CI must stay green: restore the newest
# already-published webkit-sdk-* asset for app/QA jobs. Main keeps fail-fast
# once any SDK release exists, and never overwrites the live tag from a PR.
$isPullRequest = $env:GITHUB_EVENT_NAME -eq 'pull_request'
if (-not $sdkPresent -and $isPullRequest -and $anySdkRelease -and -not $requireSdk) {
    $fallback = $releases |
        Where-Object { $_.tagName -ne $keyInfo.ReleaseTag } |
        Sort-Object {
            if ($_.publishedAt) { [datetime]$_.publishedAt }
            elseif ($_.createdAt) { [datetime]$_.createdAt }
            else { [datetime]'1970-01-01' }
        } -Descending |
        Select-Object -First 1
    if ($fallback) {
        Write-Host "Keyed SDK $($keyInfo.ReleaseTag) is unpublished; restoring previous SDK $($fallback.tagName) for this pull request."
        & $fetch -Destination $probeDest -ReleaseTag $fallback.tagName -AllowMissing
        $sdkPresent = Test-Path (Join-Path $probeDest 'bin\WebKit2.dll')
        if ($sdkPresent) {
            Write-GorkStepSummary @"
## WebKit mode: previous published SDK (PR spike)

The keyed SDK ``$($keyInfo.ReleaseTag)`` is not published yet. This pull request restored ``$($fallback.tagName)`` so ``ci.yml`` stays green without compiling WebKit from source and without modifying the live SDK release.

The PR ``webkit-sdk.yml`` job builds and verifies the new key, and does not publish a GitHub Release.
"@
            Write-GorkOutput -Name 'mode' -Value 'sdk'
            Write-GorkOutput -Name 'use_stub' -Value 'false'
            Write-GorkOutput -Name 'sdk_dir' -Value $probeDest
            Write-GorkOutput -Name 'sdk_release_exists' -Value 'true'
            Write-Host "Previous published WebKit SDK restored for PR CI."
            exit 0
        }
        Write-Warning "Previous SDK restore failed for $($fallback.tagName); falling back to stub WebKit on this pull request."
    }

    Write-GorkStepSummary @'
## WARNING: keyed WebKit SDK is unpublished on this pull request

PR CI is falling back to stub WebKit so required checks stay green while the new SDK key is unpublished. Main continues to fail fast when a keyed asset is missing after SDK releases exist.
'@
    Write-Warning "Keyed WebKit SDK is unpublished on this pull request; using GORK_USE_STUB_WEBKIT=ON."
    Write-GorkOutput -Name 'mode' -Value 'stub'
    Write-GorkOutput -Name 'use_stub' -Value 'true'
    Write-GorkOutput -Name 'sdk_release_exists' -Value 'true'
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
