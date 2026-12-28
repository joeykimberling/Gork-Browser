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
    $clean = [System.Collections.Generic.List[string]]::new()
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
    # Tight static allowlist: BOTH the binary filename (OrdinalIgnoreCase) AND the
    # URL (ordinal exact equality) must match. Not a substring or domain wildcard.
    # Does not apply to gork-browser.exe, OrionEngineWK.dll, or any other binary,
    # and does not weaken PKTMON / IDLE60 attributed=0 runtime network checks.
    #
    # Pinned WebKit 52009c01cc59 Source/WebCore/contentextensions/ContentExtensionsBackend.cpp:395
    # (inside processContentRuleListsForLoad, guarded by #if ENABLE(CONTENT_EXTENSIONS)
    # at lines 29-515) embeds this URL only as a Google anti-flicker quirk console-log
    # string. When a content blocker blocks analytics.js, WebKit evaluates
    # window.dataLayer.hide.end() in the page; it does not fetch Google Analytics.
    $staticAllowBinary = 'WebKit2.dll'
    $staticAllowUrl = 'https://www.google-analytics.com/analytics.js'
    $staticAllowReason = 'Pinned WebKit 52009c01cc59 Source/WebCore/contentextensions/ContentExtensionsBackend.cpp:395 ENABLE(CONTENT_EXTENSIONS) Google anti-flicker quirk console-log string; not outbound telemetry.'

    $uniqueHits = @($clean | Select-Object -Unique)
    $allowlisted = [System.Collections.Generic.List[string]]::new()
    $flaggedHits = [System.Collections.Generic.List[string]]::new()
    foreach ($entry in $uniqueHits) {
        $isFlagHost = $false
        foreach ($flagHost in $flagHosts) {
            if ($entry -match [regex]::Escape($flagHost)) { $isFlagHost = $true; break }
        }
        if (-not $isFlagHost) { continue }

        $tab = $entry.IndexOf("`t")
        $binary = $entry
        $url = ''
        if ($tab -ge 0) {
            $binary = $entry.Substring(0, $tab)
            $url = $entry.Substring($tab + 1)
        }
        $isAllowlisted = $binary.Equals($staticAllowBinary, [System.StringComparison]::OrdinalIgnoreCase) -and ($url -ceq $staticAllowUrl)
        if ($isAllowlisted) {
            $allowlisted.Add($entry) | Out-Null
        }
        else {
            $flaggedHits.Add($entry) | Out-Null
        }
    }
    $flagged = @($flaggedHits)
    $allowlistedArr = @($allowlisted)
    $static = @{
        scanned_at        = Get-QaNow
        url_count         = $uniqueHits.Count
        flagged           = @($flagged)
        allowlisted       = @($allowlistedArr)
        allowlist_reason  = $staticAllowReason
        note              = 'Static telemetry-pattern hits fail the job with exit 4. Allowlisted hits are recorded and do not fail STATIC.'
    }
    ($static | ConvertTo-Json -Depth 5) | Set-Content (Join-Path $ArtifactRoot 'network-audit\static-scan.json') -Encoding utf8
    if ($allowlistedArr.Count -gt 0) {
        $allowMsg = ("STATIC allowlisted: " + ($allowlistedArr -join '; ') + " | " + $staticAllowReason)
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message $allowMsg
    }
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
            if (Test-QaNetworkRowViolation -Row $row) {
                $violation = $true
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
    $pollRows = @()
    if (Test-Path -LiteralPath $poll) {
        $pollRows = @(Get-Content -LiteralPath $poll | Where-Object { $_ } | ForEach-Object {
                try { $_ | ConvertFrom-Json } catch { $null }
            } | Where-Object { $_ })
    }
    $findings = Get-QaPktmonFindings -TextPath $txt -Pids $allPids -Endpoints $pollRows
    ($findings | ConvertTo-Json -Depth 6) | Set-Content -Path $pktmonFindingsPath -Encoding utf8
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message ("pktmon inspect lines=$($findings.line_count) udp=$($findings.udp_lines) dns=$($findings.dns_lines) pid_mentions=$($findings.pid_mentions) attributed=$(@($findings.process_attributed).Count) attributed_dns=$(@($findings.attributed_dns).Count)")
    if (-not $findings.parsed -or [int]$findings.line_count -le 0) {
        Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'fail' -Reason 'pktmon.txt was empty after conversion'
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
    }
    Add-QaCase -Summary $summary -Id 'PKTMON' -Status 'pass' -Evidence @('network-audit/pktmon.txt', 'network-audit/pktmon-findings.json')

    if (@($findings.process_attributed).Count -gt 0) {
        $violation = $true
    }
    if (@($findings.attributed_dns).Count -gt 0) {
        $violation = $true
    }
    if (@($findings.attributed_nonloopback).Count -gt 0) {
        $violation = $true
    }
    foreach ($row in $pollRows) {
        if (Test-QaNetworkRowViolation -Row $row) {
            $violation = $true
            break
        }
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
