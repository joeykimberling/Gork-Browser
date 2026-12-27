#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating Tier A compatibility job against a local fixture server.
.NOTES
  A-SMOKE requires a real page load in mode=real. In mode=stub the stub
  engine never fetches the fixture, so page-load cases are skipped with
  reason stub_webkit_mode instead of passing on window existence.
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
$summary = New-QaSummary -Job 'qa-compat-tier-a' -PackageRoot $PackageRoot

$fixtureRoot = Join-Path $PSScriptRoot 'qa-fixtures'
if (-not (Test-Path $fixtureRoot)) {
    New-Item -ItemType Directory -Force -Path $fixtureRoot | Out-Null
}
$smokeHtml = Join-Path $fixtureRoot 'smoke.html'
if (-not (Test-Path $smokeHtml)) {
    @'
<!doctype html>
<html><head><meta charset="utf-8"><title>QA:smoke:PASS</title></head>
<body>
<h1>Gork Tier A smoke fixture</h1>
<script>
  function reportSmoke() {
    const payload = { case: "smoke", status: "PASS" };
    fetch("/__result", { method: "POST", body: JSON.stringify(payload) }).catch(() => {});
  }
  if (document.readyState === "complete") reportSmoke();
  else window.addEventListener("load", reportSmoke);
</script>
</body></html>
'@ | Set-Content -Path $smokeHtml -Encoding utf8
}

try {
    if (Test-Path $PackageZip) { Expand-QaPackage -ZipPath $PackageZip -Dest $PackageRoot | Out-Null }
    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not packaged yet; Tier A fixtures are staged.'
    }

    $port = 8765
    $log = Join-Path $ArtifactRoot 'logs\fixture-server-requests.jsonl'
    $resultPath = Join-Path $ArtifactRoot 'logs\fixture-result.json'
    if (Test-Path $log) { Remove-Item -Force $log }
    if (Test-Path $resultPath) { Remove-Item -Force $resultPath }
    $listener = [System.Net.HttpListener]::new()
    $listener.Prefixes.Add("http://127.0.0.1:$port/")
    $listener.Start()

    function Serve-PendingFixtures {
        param($Listener, $Root, $Log, $ResultPath)
        while ($true) {
            $ctx = Get-QaHttpContext -Listener $Listener -WaitMs 0
            if (-not $ctx) { break }
            $req = $ctx.Request
            $path = $req.Url.AbsolutePath
            $body = ''
            if ($req.HasEntityBody) {
                $reader = New-Object IO.StreamReader($req.InputStream, $req.ContentEncoding)
                $body = $reader.ReadToEnd()
            }
            (@{ t = (Get-Date).ToString('o'); method = $req.HttpMethod; path = $path; ua = $req.UserAgent; body = $body } | ConvertTo-Json -Compress) | Add-Content $Log
            $res = $ctx.Response
            if ($path -eq '/__result') {
                if ($body) { [IO.File]::WriteAllText($ResultPath, $body) }
                $res.StatusCode = 204
                $res.Close()
                continue
            }
            if ($path -eq '/__console') {
                $res.StatusCode = 204
                $res.Close()
                continue
            }
            $rel = if ($path -eq '/' -or $path -eq '/smoke.html') { 'smoke.html' } else { $path.TrimStart('/') }
            $file = Join-Path $Root $rel
            if (Test-Path $file) {
                $bytes = [IO.File]::ReadAllBytes($file)
                $res.ContentType = 'text/html; charset=utf-8'
                $res.OutputStream.Write($bytes, 0, $bytes.Length)
            }
            else {
                $res.StatusCode = 404
            }
            $res.Close()
        }
    }

    $profile = Join-Path $repo 'qa-profile-tiera'
    $url = "http://127.0.0.1:$port/smoke.html"
    $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile -Url $url
    $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
    $serveUntil = (Get-Date).AddSeconds(8)
    while ((Get-Date) -lt $serveUntil) {
        Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log -ResultPath $resultPath
        Start-Sleep -Milliseconds 100
    }
    if (-not $hwnd) {
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $proc.Id
        Add-QaCase -Summary $summary -Id 'A-SMOKE' -Status 'fail'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }

    $modeInfo = Get-QaWebKitMode -Exe $exe -ProcessId $proc.Id
    $mode = [string]$modeInfo.mode
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "tier-a: webkit mode=$mode webkit2=$($modeInfo.webkit2_dll)"
    Add-QaCase -Summary $summary -Id 'A-MODE' -Status 'pass' -Reason $mode -Evidence @('OPS_BOOTSTRAP.txt')

    $shot = Join-Path $ArtifactRoot 'screenshots\tiera_smoke.png'
    [void](Invoke-QaCapture -Hwnd $hwnd -OutPath $shot)
    $evidence = Get-QaFixtureEvidence -LogPath $log -ResultPath $resultPath

    if ($mode -eq 'real') {
        if (-not $evidence.loaded) {
            Add-QaCase -Summary $summary -Id 'A-SMOKE' -Status 'fail' -Reason 'mode=real requires fixture GET and /__result' -Evidence @('screenshots/', 'logs/fixture-server-requests.jsonl', 'logs/fixture-result.json')
            Stop-QaHttpListener -Listener $listener
            Stop-QaBrowserTree -RootPid $proc.Id
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
        }
        if ($evidence.result -and [string]$evidence.result.status -ne 'PASS') {
            Add-QaCase -Summary $summary -Id 'A-SMOKE' -Status 'fail' -Reason "fixture /__result status=$($evidence.result.status)" -Evidence @('logs/fixture-result.json')
            Stop-QaHttpListener -Listener $listener
            Stop-QaBrowserTree -RootPid $proc.Id
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
        }
        Add-QaCase -Summary $summary -Id 'A-SMOKE' -Status 'pass' -Evidence @('screenshots/', 'logs/fixture-server-requests.jsonl', 'logs/fixture-result.json')
    }
    else {
        Add-QaCase -Summary $summary -Id 'A-SMOKE' -Status 'skipped' -Reason 'stub_webkit_mode' -Evidence @('screenshots/', 'logs/fixture-server-requests.jsonl')
        Add-QaCase -Summary $summary -Id 'A-PAGELOAD' -Status 'skipped' -Reason 'stub_webkit_mode' -Evidence @('logs/fixture-server-requests.jsonl')
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'tier-a: stub engine does not fetch fixtures; A-SMOKE skipped'
    }

    $cycles = 20
    for ($i = 1; $i -le $cycles; $i++) {
        Stop-QaBrowserTree -RootPid $proc.Id
        $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile -Url $url
        $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
        $serveUntil = (Get-Date).AddSeconds(3)
        while ((Get-Date) -lt $serveUntil) {
            Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log -ResultPath $resultPath
            Start-Sleep -Milliseconds 100
        }
        if (-not $hwnd) {
            Stop-QaHttpListener -Listener $listener
            Add-QaCase -Summary $summary -Id "A-CYCLE-$i" -Status 'fail'
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
        }
        if ($mode -eq 'real') {
            $cycleEvidence = Get-QaFixtureEvidence -LogPath $log -ResultPath $resultPath
            if (-not $cycleEvidence.loaded) {
                Stop-QaHttpListener -Listener $listener
                Stop-QaBrowserTree -RootPid $proc.Id
                Add-QaCase -Summary $summary -Id "A-CYCLE-$i" -Status 'fail' -Reason 'mode=real cycle missing fixture page load'
                Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
            }
        }
    }
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "tier-a: cycles=$cycles mode=$mode"
    if ($mode -eq 'stub') {
        Add-QaCase -Summary $summary -Id 'A-CYCLES' -Status 'skipped' -Reason 'stub_webkit_mode: relaunch stability only, no page loads'
    }
    else {
        Add-QaCase -Summary $summary -Id 'A-CYCLES' -Status 'pass' -Reason "cycles=$cycles"
    }

    $ramStatus = $(if (Test-GorkRamBaselineReady) { 'pending' } else { 'record_only' })
    $summary.ram.status = $ramStatus

    $pids = Get-QaDescendantPids -RootPid $proc.Id
    $sample = @(Get-QaProcessSample -Pids $pids)
    $singleTotals = Get-QaRamRoleTotals -Rows $sample
    $summary.ram.single_tab_tree_pws_mib = $singleTotals.tree_total.private_working_set_mib
    $summary.ram.single_tab_shell_pws_mib = $singleTotals.shell.private_working_set_mib
    $summary.ram.single_tab_tree_ws_mib = $singleTotals.tree_total.working_set_mib
    $summary.ram.single_tab_tree_private_bytes_mib = $singleTotals.tree_total.private_bytes_mib
    $singleCkpt = @{
        id         = 'R2'
        name       = 'active_single_tab'
        sampled_at = Get-QaNow
        processes  = $sample
        totals     = $singleTotals
        tab_count  = 1
        mode       = $mode
        status     = $ramStatus
    }

    # Record-only 5-tab RAM checkpoint (R3). Launch a fresh fixture instance so
    # the post-cycle process cannot disappear under the sample. Opening extra
    # tabs or sampling RAM must never fail the job.
    $tabsOpened = 0
    $openNotes = New-Object System.Collections.Generic.List[string]
    $multiSample = @()
    $multiTotals = Get-QaRamRoleTotals -Rows @()
    $r3ExitCode = $null
    Stop-QaBrowserTree -RootPid $proc.Id
    $r3Profile = Join-Path $repo 'qa-profile-tiera-r3'
    $proc = Start-QaBrowser -Exe $exe -UserDataDir $r3Profile -Url $url
    $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
    $serveUntil = (Get-Date).AddSeconds(6)
    while ((Get-Date) -lt $serveUntil) {
        Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log -ResultPath $resultPath
        Start-Sleep -Milliseconds 100
    }
    if (-not (Test-QaBrowserAlive -Process $proc)) {
        $r3ExitCode = Get-QaBrowserExitCode -Process $proc
        $openNotes.Add("R3 launch exited before tab opens; exit_code=$r3ExitCode") | Out-Null
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "WARNING: R3 multi_tab_5 launch exited early; exit_code=$r3ExitCode"
    }
    elseif (-not $hwnd) {
        $openNotes.Add('R3 launch produced no main window') | Out-Null
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'WARNING: R3 multi_tab_5 launch produced no main window'
        $tabsOpened = 1
    }
    else {
        $tabsOpened = 1
        for ($tabIndex = 2; $tabIndex -le 5; $tabIndex++) {
            if (-not (Test-QaBrowserAlive -Process $proc)) {
                $r3ExitCode = Get-QaBrowserExitCode -Process $proc
                $openNotes.Add("process exited before opening tab ${tabIndex}; exit_code=$r3ExitCode tabs_opened=$tabsOpened") | Out-Null
                Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "WARNING: R3 process exited before tab ${tabIndex}; exit_code=$r3ExitCode tabs_opened=$tabsOpened"
                break
            }
            try {
                Send-QaCtrlT -Hwnd $hwnd
            }
            catch {
                $openNotes.Add("tab ${tabIndex}: Ctrl+T failed: $($_.Exception.Message)") | Out-Null
                Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "WARNING: R3 Ctrl+T failed for tab ${tabIndex}: $($_.Exception.Message)"
                break
            }
            $serveUntil = (Get-Date).AddSeconds(1)
            while ((Get-Date) -lt $serveUntil) {
                Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log -ResultPath $resultPath
                Start-Sleep -Milliseconds 100
            }
            if (-not (Test-QaBrowserAlive -Process $proc)) {
                $r3ExitCode = Get-QaBrowserExitCode -Process $proc
                $openNotes.Add("process exited after Ctrl+T for tab ${tabIndex}; exit_code=$r3ExitCode tabs_opened=$tabsOpened") | Out-Null
                Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "WARNING: R3 process exited after Ctrl+T for tab ${tabIndex}; exit_code=$r3ExitCode tabs_opened=$tabsOpened"
                break
            }
            $navigated = $false
            try {
                $navigated = [bool](Navigate-QaActiveTab -Hwnd $hwnd -Url $url)
            }
            catch {
                $openNotes.Add("tab ${tabIndex}: navigate failed: $($_.Exception.Message)") | Out-Null
            }
            if (-not $navigated) {
                $openNotes.Add("tab ${tabIndex}: omnibar navigate to fixture did not confirm") | Out-Null
            }
            $serveUntil = (Get-Date).AddSeconds(2)
            while ((Get-Date) -lt $serveUntil) {
                Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log -ResultPath $resultPath
                Start-Sleep -Milliseconds 100
            }
            if (-not (Test-QaBrowserAlive -Process $proc)) {
                $r3ExitCode = Get-QaBrowserExitCode -Process $proc
                $openNotes.Add("process exited after navigating tab ${tabIndex}; exit_code=$r3ExitCode tabs_opened=$tabsOpened") | Out-Null
                Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "WARNING: R3 process exited after navigating tab ${tabIndex}; exit_code=$r3ExitCode tabs_opened=$tabsOpened"
                break
            }
            $tabsOpened++
        }
    }
    $settleUntil = (Get-Date).AddSeconds(4)
    while ((Get-Date) -lt $settleUntil) {
        Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log -ResultPath $resultPath
        Start-Sleep -Milliseconds 100
    }
    if (Test-QaBrowserAlive -Process $proc) {
        $multiPids = Get-QaDescendantPids -RootPid $proc.Id
        $multiSample = @(Get-QaProcessSample -Pids $multiPids)
        $multiTotals = Get-QaRamRoleTotals -Rows $multiSample
        if ($multiSample.Count -eq 0 -or [double]$multiTotals.tree_total.private_working_set_mib -le 0) {
            $openNotes.Add('live process tree sample was empty or zero PWS') | Out-Null
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'WARNING: R3 multi_tab_5 sampled a live process but PWS was empty or zero'
        }
        if ($tabsOpened -ne 5) {
            $openNotes.Add("tabs_opened=$tabsOpened; expected 5 live tabs") | Out-Null
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "WARNING: R3 multi_tab_5 tabs_opened=$tabsOpened expected=5"
        }
    }
    else {
        $r3ExitCode = Get-QaBrowserExitCode -Process $proc
        $openNotes.Add("process exited before 5-tab sample; exit_code=$r3ExitCode tabs_opened=$tabsOpened") | Out-Null
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "WARNING: R3 process exited before 5-tab sample; exit_code=$r3ExitCode tabs_opened=$tabsOpened"
    }
    $summary.ram.multi_tab_5_tree_pws_mib = $multiTotals.tree_total.private_working_set_mib
    $summary.ram.multi_tab_5_shell_pws_mib = $multiTotals.shell.private_working_set_mib
    $summary.ram.multi_tab_5_tree_ws_mib = $multiTotals.tree_total.working_set_mib
    $summary.ram.multi_tab_5_tree_private_bytes_mib = $multiTotals.tree_total.private_bytes_mib
    $multiCkpt = @{
        id              = 'R3'
        name            = 'multi_tab_5'
        sampled_at      = Get-QaNow
        processes       = $multiSample
        totals          = $multiTotals
        tab_count       = 5
        tabs_opened     = $tabsOpened
        process_alive   = [bool](Test-QaBrowserAlive -Process $proc)
        exit_code       = $r3ExitCode
        mode            = $mode
        status          = 'record_only'
        notes           = @($openNotes.ToArray())
    }
    Write-QaRamMetrics -ArtifactRoot $ArtifactRoot -Summary $summary -Checkpoints @($singleCkpt, $multiCkpt)
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message (
        "tier-a ram record_only: 1-tab pws=$($summary.ram.single_tab_tree_pws_mib) ws=$($summary.ram.single_tab_tree_ws_mib) private=$($summary.ram.single_tab_tree_private_bytes_mib); " +
        "5-tab pws=$($summary.ram.multi_tab_5_tree_pws_mib) shell_pws=$($summary.ram.multi_tab_5_shell_pws_mib) ws=$($summary.ram.multi_tab_5_tree_ws_mib) private=$($summary.ram.multi_tab_5_tree_private_bytes_mib) tabs_opened=$tabsOpened alive=$([bool](Test-QaBrowserAlive -Process $proc)) exit_code=$r3ExitCode mode=$mode"
    )
    Add-QaCase -Summary $summary -Id 'A-RAM' -Status 'record_only' -Reason "1-tab/5-tab RAM recorded; tabs_opened=$tabsOpened mode=$mode" -Evidence @('ram-metrics.json')

    Stop-QaBrowserTree -RootPid $proc.Id
    Stop-QaHttpListener -Listener $listener

    if (Test-QaSummaryFailed -Summary $summary) {
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
