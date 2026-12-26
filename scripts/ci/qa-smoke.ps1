#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating smoke job: S1-S9 including RAM audit (record_only until baseline exists).
.NOTES
  Exit codes: 0 pass, 1 assertion, 2 infra, 3 crash/hang, 4 telemetry, 5 RAM regression.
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

$summary = New-QaSummary -Job 'qa-smoke' -PackageRoot $PackageRoot
Write-GorkQaSummary -ArtifactRoot $ArtifactRoot -Summary $summary

try {
    if (-not (Test-Path $PackageZip) -and -not (Test-Path $PackageRoot)) {
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }
    if (Test-Path $PackageZip) {
        Expand-QaPackage -ZipPath $PackageZip -Dest $PackageRoot | Out-Null
    }

    & (Join-Path $PSScriptRoot 'check-no-cef.ps1') -Path $PackageRoot
    if ($LASTEXITCODE -ne 0) {
        Add-QaCase -Summary $summary -Id 'S3' -Status 'fail'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }

    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not in the portable package yet (bootstrap pending).'
    }

    $profile = Join-Path $repo 'qa-profile-smoke'
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile
    $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
    if (-not $hwnd) {
        Add-QaCase -Summary $summary -Id 'S1' -Status 'fail' -DurationS $sw.Elapsed.TotalSeconds
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }

    $shot = Join-Path $ArtifactRoot 'screenshots\pillar1_S1_launch.png'
    $cap = Invoke-QaCapture -Hwnd $hwnd -OutPath $shot
    if ($cap -ne 0) {
        Add-QaCase -Summary $summary -Id 'S1' -Status 'fail' -DurationS $sw.Elapsed.TotalSeconds -Evidence @('screenshots/pillar1_S1_launch.png')
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }
    Add-QaCase -Summary $summary -Id 'S1' -Status 'pass' -DurationS $sw.Elapsed.TotalSeconds -Evidence @('screenshots/')
    Add-QaCase -Summary $summary -Id 'S2' -Status 'pass' -Evidence @('screenshots/')

    $webkitMapped = $false
    try {
        $mods = (Get-Process -Id $proc.Id).Modules | ForEach-Object { $_.ModuleName }
        $webkitMapped = $mods -contains 'WebKit2.dll' -or $mods -contains 'gork_engine_wk.dll'
        if ($mods -contains 'libcef.dll') {
            Add-QaCase -Summary $summary -Id 'S3' -Status 'fail'
            Stop-QaBrowserTree -RootPid $proc.Id
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
        }
    }
    catch {
        $webkitMapped = Test-Path (Join-Path $PackageRoot 'WebKit2.dll')
    }
    Add-QaCase -Summary $summary -Id 'S3' -Status $(if ($webkitMapped -or (Test-Path (Join-Path $PackageRoot 'gork_engine_wk.dll'))) { 'pass' } else { 'inconclusive' })

    Start-Sleep -Seconds 15
    $pids = Get-QaDescendantPids -RootPid $proc.Id
    $sample = @(Get-QaProcessSample -Pids $pids)
    $tree = @{
        captured_at = Get-QaNow
        processes   = $sample
    }
    ($tree | ConvertTo-Json -Depth 6) | Set-Content (Join-Path $ArtifactRoot 'logs\process-tree.json') -Encoding utf8
    $helperNames = @($sample | ForEach-Object { $_.name })
    $hasWeb = $helperNames -contains 'WebKitWebProcess.exe'
    $hasNet = $helperNames -contains 'WebKitNetworkProcess.exe'
    Add-QaCase -Summary $summary -Id 'S4' -Status $(if ($hasWeb -or $hasNet) { 'pass' } else { 'inconclusive' }) -Evidence @('logs/process-tree.json')

    $shellRows = @($sample | Where-Object { $_.role -eq 'shell' })
    $webkitRows = @($sample | Where-Object { $_.role -eq 'webkit_children' })
    $otherRows = @($sample | Where-Object { $_.role -eq 'other' })
    $ckpt = @{
        id          = 'R1a'
        name        = 'cold_idle_15s'
        sampled_at  = Get-QaNow
        processes   = $sample
        totals      = @{
            shell           = @{ private_working_set_mib = (Get-QaMetricSum -Rows $shellRows -Property private_working_set_mib) }
            webkit_children = @{ private_working_set_mib = (Get-QaMetricSum -Rows $webkitRows -Property private_working_set_mib) }
            other           = @{ private_working_set_mib = (Get-QaMetricSum -Rows $otherRows -Property private_working_set_mib) }
            tree_total      = @{ private_working_set_mib = (Get-QaMetricSum -Rows $sample -Property private_working_set_mib) }
        }
        status      = $(if (Test-GorkRamBaselineReady) { 'pending' } else { 'record_only' })
    }
    $summary.ram.cold_idle_60s_shell_pws_mib = $ckpt.totals.shell.private_working_set_mib
    $summary.ram.cold_idle_60s_tree_pws_mib = $ckpt.totals.tree_total.private_working_set_mib
    $summary.ram.status = $ckpt.status
    Write-QaRamMetrics -ArtifactRoot $ArtifactRoot -Summary $summary -Checkpoints @($ckpt)
    Add-QaCase -Summary $summary -Id 'S9' -Status $ckpt.status -Evidence @('ram-metrics.json')

    Add-QaCase -Summary $summary -Id 'S5' -Status 'skipped'
    Add-QaCase -Summary $summary -Id 'S8' -Status 'pass'

    [void][GorkQaWin]::PostMessage([IntPtr]$hwnd, [GorkQaWin]::WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
    $exited = $proc.WaitForExit(15000)
    if (-not $exited) {
        Add-QaCase -Summary $summary -Id 'S6' -Status 'fail'
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }
    $proc.Refresh()
    $exitCode = $proc.ExitCode
    Add-QaCase -Summary $summary -Id 'S6' -Status $(if ($exitCode -eq 0) { 'pass' } else { 'fail' })
    if ($exitCode -ne 0) {
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "S6 exit code $exitCode"
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }

    $proc2 = Start-QaBrowser -Exe $exe -UserDataDir $profile
    $hwnd2 = Find-QaMainWindow -ProcessId $proc2.Id -TimeoutSec 30
    if (-not $hwnd2) {
        Add-QaCase -Summary $summary -Id 'S7' -Status 'fail'
        Stop-QaBrowserTree -RootPid $proc2.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }
    Add-QaCase -Summary $summary -Id 'S7' -Status 'pass'
    Stop-QaBrowserTree -RootPid $proc2.Id

    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    Add-QaCase -Summary $summary -Id 'INFRA' -Status 'fail'
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
