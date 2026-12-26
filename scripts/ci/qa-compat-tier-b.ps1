#Requires -Version 5.1
<#
.SYNOPSIS
  Nightly / manual Tier B live-web canary. Non-blocking relative to PR gates.
#>
[CmdletBinding()]
param(
    [string]$PackageZip = '',
    [string]$PackageRoot = '',
    [string]$ArtifactRoot = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force
. (Join-Path $PSScriptRoot 'qa-runtime.ps1')

$repo = Get-GorkRepoRoot
if (-not $ArtifactRoot) { $ArtifactRoot = Join-Path $repo 'qa-artifacts' }
$ArtifactRoot = Initialize-GorkQaArtifacts -Root $ArtifactRoot
& (Join-Path $PSScriptRoot 'runner-probe.ps1') -OutFile (Join-Path $ArtifactRoot 'runner-env.txt') | Out-Null

if (-not $PackageZip) { $PackageZip = Join-Path $repo 'gork-browser-win-x64.zip' }
if (-not $PackageRoot) { $PackageRoot = Join-Path $repo 'qa-package' }
$summary = New-QaSummary -Job 'qa-compat-tier-b' -PackageRoot $PackageRoot

$sites = @(
    @{ id = 'kagi-home'; url = 'https://kagi.com/' },
    @{ id = 'kagi-search'; url = 'https://kagi.com/search?q=webkit' },
    @{ id = 'github'; url = 'https://github.com/joeykimberling/Gork-Browser' },
    @{ id = 'wikipedia'; url = 'https://en.wikipedia.org/wiki/WebKit' },
    @{ id = 'youtube'; url = 'https://www.youtube.com/' }
)

try {
    if (Test-Path $PackageZip) { Expand-QaPackage -ZipPath $PackageZip -Dest $PackageRoot | Out-Null }
    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not packaged yet; Tier B canary skipped.'
    }

    $results = @()
    foreach ($site in $sites) {
        $profile = Join-Path $repo ("qa-profile-tierb-" + $site.id)
        $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile -Url $site.url
        $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
        $status = 'fail'
        $shotRel = "tier-b/$($site.id).png"
        if ($hwnd) {
            Start-Sleep -Seconds 8
            $cap = Invoke-QaCapture -Hwnd $hwnd -OutPath (Join-Path $ArtifactRoot $shotRel)
            $status = if ($cap -eq 0) { 'pass' } else { 'fail' }
        }
        else {
            $status = 'fail'
        }
        Add-QaCase -Summary $summary -Id $site.id -Status $status -Evidence @($shotRel)
        $results += @{ id = $site.id; url = $site.url; status = $status }
        Stop-QaBrowserTree -RootPid $proc.Id
    }

    ($results | ConvertTo-Json -Depth 5) | Set-Content (Join-Path $ArtifactRoot 'tier-b\tier-b-results.json') -Encoding utf8
    $failed = @($results | Where-Object { $_.status -ne 'pass' })
    if ($failed.Count -gt 0) {
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
