#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating zero-telemetry audit. Exit 4 on a telemetry violation.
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
$summary = New-QaSummary -Job 'qa-zero-telemetry' -PackageRoot $PackageRoot

try {
    if (Test-Path $PackageZip) { Expand-QaPackage -ZipPath $PackageZip -Dest $PackageRoot | Out-Null }
    if (-not (Test-Path $PackageRoot)) {
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }

    & (Join-Path $PSScriptRoot 'check-no-cef.ps1') -Path $PackageRoot
    if ($LASTEXITCODE -ne 0) {
        Add-QaCase -Summary $summary -Id 'CEF' -Status 'fail'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }
    Add-QaCase -Summary $summary -Id 'CEF' -Status 'pass'

    $stringsOut = Join-Path $ArtifactRoot 'network-audit\binary-strings-urls.txt'
    $clean = New-Object System.Collections.Generic.List[string]
    Get-ChildItem -Path $PackageRoot -Recurse -Include *.exe, *.dll -File -ErrorAction SilentlyContinue | ForEach-Object {
        $file = $_
        $bytes = [System.IO.File]::ReadAllBytes($file.FullName)
        $text = [System.Text.Encoding]::ASCII.GetString($bytes) + "`n" + [System.Text.Encoding]::Unicode.GetString($bytes)
        [regex]::Matches($text, 'https?://[A-Za-z0-9\.\-]+[^\s''"<>]*') | ForEach-Object {
            $clean.Add(("{0}`t{1}" -f $file.Name, $_.Value)) | Out-Null
        }
    }
    ($clean | Select-Object -Unique) | Set-Content -Path $stringsOut -Encoding utf8

    $flagHosts = @('orionfeedback.org', 'orionbrowser.com', 'browser.kagi.com', 'help.kagi.com', 'google-analytics', 'sentry.io', 'crashlytics')
    $flagged = @($clean | Where-Object { $h = $_; $flagHosts | Where-Object { $h -match [regex]::Escape($_) } })
    $static = @{
        scanned_at = Get-QaNow
        url_count  = @($clean | Select-Object -Unique).Count
        flagged    = @($flagged)
        note       = 'Flag is not fail; runtime capture decides telemetry violations.'
    }
    ($static | ConvertTo-Json -Depth 5) | Set-Content (Join-Path $ArtifactRoot 'network-audit\static-scan.json') -Encoding utf8
    Add-QaCase -Summary $summary -Id 'STATIC' -Status 'pass' -Evidence @('network-audit/static-scan.json', 'network-audit/binary-strings-urls.txt')

    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not packaged yet; static CEF/URL scan completed.'
    }

    $etl = Join-Path $ArtifactRoot 'network-audit\pktmon.etl'
    $pcap = Join-Path $ArtifactRoot 'network-audit\pktmon.pcapng'
    $txt = Join-Path $ArtifactRoot 'network-audit\pktmon.txt'
    $pktmon = Get-Command pktmon.exe -ErrorAction SilentlyContinue
    if (-not $pktmon) {
        Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'inconclusive'
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'pktmon not available'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }

    pktmon stop 2>$null | Out-Null
    pktmon filter remove 2>$null | Out-Null
    pktmon start --capture --pkt-size 0 --file-name $etl | Out-Null

    $profile = Join-Path $repo 'qa-profile-telemetry'
    $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile
    $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
    if (-not $hwnd) {
        pktmon stop | Out-Null
        Stop-QaBrowserTree -RootPid $proc.Id
        Add-QaCase -Summary $summary -Id 'LAUNCH' -Status 'fail'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }

    $poll = Join-Path $ArtifactRoot 'network-audit\tcp-udp-poll.jsonl'
    $treeLog = Join-Path $ArtifactRoot 'network-audit\process-tree.jsonl'
    $deadline = (Get-Date).AddSeconds(60)
    $violation = $false
    while ((Get-Date) -lt $deadline) {
        $pids = Get-QaDescendantPids -RootPid $proc.Id
        (@{ t = Get-QaNow; pids = $pids } | ConvertTo-Json -Compress) | Add-Content $treeLog
        $conns = @()
        try {
            $conns = @(Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $pids -contains $_.OwningProcess })
        }
        catch { }
        foreach ($c in $conns) {
            (@{ t = Get-QaNow; pid = $c.OwningProcess; remote = "$($c.RemoteAddress):$($c.RemotePort)"; state = "$($c.State)" } | ConvertTo-Json -Compress) | Add-Content $poll
            $remote = [string]$c.RemoteAddress
            if ($remote -and $remote -notin @('0.0.0.0', '127.0.0.1', '::', '::1') -and $c.RemotePort -ne 0) {
                $violation = $true
            }
        }
        Start-Sleep -Milliseconds 250
    }

    pktmon stop | Out-Null
    if (Test-Path $etl) {
        pktmon etl2pcap $etl --out $pcap 2>$null | Out-Null
        pktmon etl2txt $etl --out $txt 2>$null | Out-Null
    }

    Stop-QaBrowserTree -RootPid $proc.Id

    if ($violation) {
        Add-QaCase -Summary $summary -Id 'IDLE60' -Status 'fail' -Evidence @('network-audit/')
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitTelemetry
    }
    Add-QaCase -Summary $summary -Id 'IDLE60' -Status 'pass' -Evidence @('network-audit/')
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    try { pktmon stop 2>$null | Out-Null } catch { }
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
