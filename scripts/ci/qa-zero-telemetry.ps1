#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating zero-telemetry audit. Exit 4 on a telemetry violation.
.NOTES
  Inspects pktmon ETL/TXT (including UDP/DNS) plus process-owned TCP/UDP
  endpoints. Static telemetry-pattern hits fail the job with exit 4.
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

    $flagHosts = @(
        'orionfeedback.org',
        'orionbrowser.com',
        'browser.kagi.com',
        'help.kagi.com',
        'google-analytics',
        'googletagmanager.com',
        'sentry.io',
        'crashlytics',
        'mixpanel.com',
        'segment.io'
    )
    $flagged = @($clean | Where-Object { $h = $_; $flagHosts | Where-Object { $h -match [regex]::Escape($_) } })
    $static = @{
        scanned_at = Get-QaNow
        url_count  = @($clean | Select-Object -Unique).Count
        flagged    = @($flagged)
        note       = 'Static telemetry-pattern hits fail the job with exit 4.'
    }
    ($static | ConvertTo-Json -Depth 5) | Set-Content (Join-Path $ArtifactRoot 'network-audit\static-scan.json') -Encoding utf8
    if ($flagged.Count -gt 0) {
        Add-QaCase -Summary $summary -Id 'STATIC' -Status 'fail' -Reason (($flagged | Select-Object -First 8) -join '; ') -Evidence @('network-audit/static-scan.json', 'network-audit/binary-strings-urls.txt')
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitTelemetry
    }
    Add-QaCase -Summary $summary -Id 'STATIC' -Status 'pass' -Evidence @('network-audit/static-scan.json', 'network-audit/binary-strings-urls.txt')

    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not packaged yet; static CEF/URL scan completed.'
    }

    $etl = Join-Path $ArtifactRoot 'network-audit\pktmon.etl'
    $pcap = Join-Path $ArtifactRoot 'network-audit\pktmon.pcapng'
    $txt = Join-Path $ArtifactRoot 'network-audit\pktmon.txt'
    $pktmonFindingsPath = Join-Path $ArtifactRoot 'network-audit\pktmon-findings.json'
    $pktmon = Get-Command pktmon.exe -ErrorAction SilentlyContinue
    if (-not $pktmon) {
        Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'fail' -Reason 'pktmon.exe is required for the zero-telemetry capture'
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'pktmon not available'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }

    pktmon stop 2>$null | Out-Null
    pktmon filter remove 2>$null | Out-Null
    $startOut = pktmon start --capture --pkt-size 0 --file-name $etl 2>&1
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message ("pktmon start: " + (($startOut | Out-String).Trim()))
    if (-not (Test-Path -LiteralPath $etl) -and $LASTEXITCODE -ne 0) {
        Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'fail' -Reason 'pktmon start failed'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }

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
    $seenPids = New-Object System.Collections.Generic.HashSet[int]
    while ((Get-Date) -lt $deadline) {
        $pids = @(Get-QaDescendantPids -RootPid $proc.Id)
        foreach ($procId in $pids) { [void]$seenPids.Add([int]$procId) }
        (@{ t = Get-QaNow; pids = $pids } | ConvertTo-Json -Compress) | Add-Content $treeLog
        $snap = @(Get-QaProcessNetworkSnapshot -Pids $pids)
        foreach ($row in $snap) {
            ($row | ConvertTo-Json -Compress) | Add-Content $poll
            if ($row.proto -eq 'tcp') {
                $remoteHost = ([string]$row.remote).Split(':')[0]
                $remotePort = 0
                [void][int]::TryParse((([string]$row.remote).Split(':')[-1]), [ref]$remotePort)
                if ($remoteHost -and -not (Test-QaLoopbackAddress $remoteHost) -and $remotePort -ne 0) {
                    $violation = $true
                }
            }
            elseif ($row.proto -eq 'udp') {
                $localPort = 0
                [void][int]::TryParse((([string]$row.local).Split(':')[-1]), [ref]$localPort)
                if ($localPort -eq 53) {
                    $violation = $true
                }
            }
        }
        Start-Sleep -Milliseconds 250
    }

    pktmon stop | Out-Null
    if (-not (Test-Path -LiteralPath $etl)) {
        Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'fail' -Reason 'pktmon.etl was not written'
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }
    pktmon etl2pcap $etl --out $pcap 2>$null | Out-Null
    pktmon etl2txt $etl --out $txt 2>$null | Out-Null
    if (-not (Test-Path -LiteralPath $txt)) {
        pktmon etl2txt $etl 2>$null | Out-Null
        $fallbackTxt = [IO.Path]::ChangeExtension($etl, '.txt')
        if (Test-Path -LiteralPath $fallbackTxt) {
            Copy-Item -Force $fallbackTxt $txt
        }
    }
    if (-not (Test-Path -LiteralPath $txt)) {
        Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'fail' -Reason 'pktmon.etl could not be converted to text'
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }

    $allPids = @($seenPids)
    $findings = Get-QaPktmonFindings -TextPath $txt -Pids $allPids
    ($findings | ConvertTo-Json -Depth 6) | Set-Content -Path $pktmonFindingsPath -Encoding utf8
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message ("pktmon inspect lines=$($findings.line_count) udp=$($findings.udp_lines) dns=$($findings.dns_lines) pid_mentions=$($findings.pid_mentions)")
    if (-not $findings.parsed -or [int]$findings.line_count -le 0) {
        Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'fail' -Reason 'pktmon.txt was empty after conversion'
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }
    Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'pass' -Evidence @('network-audit/pktmon.txt', 'network-audit/pktmon-findings.json')

    if (@($findings.process_attributed).Count -gt 0) {
        $violation = $true
    }
    $udpOwned = $false
    if (Test-Path -LiteralPath $poll) {
        $udpOwned = @(Get-Content -LiteralPath $poll | Where-Object { $_ -match '"proto":"udp"' }).Count -gt 0
    }
    if ($udpOwned -and [int]$findings.dns_lines -gt 0) {
        $violation = $true
    }

    $txtBlob = Get-Content -Raw -LiteralPath $txt
    foreach ($hostName in $flagHosts) {
        if ($txtBlob -match [regex]::Escape($hostName)) {
            $violation = $true
        }
    }

    Stop-QaBrowserTree -RootPid $proc.Id

    if ($violation) {
        Add-QaCase -Summary $summary -Id 'IDLE60' -Status 'fail' -Evidence @('network-audit/')
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitTelemetry
    }
    Add-QaCase -Summary $summary -Id 'IDLE60' -Status 'pass' -Evidence @('network-audit/', 'network-audit/pktmon.txt', 'network-audit/tcp-udp-poll.jsonl')
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    try { pktmon stop 2>$null | Out-Null } catch { }
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
