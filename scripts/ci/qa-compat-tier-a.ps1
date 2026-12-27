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

    $pids = Get-QaDescendantPids -RootPid $proc.Id
    $sample = @(Get-QaProcessSample -Pids $pids)
    $summary.ram.single_tab_tree_pws_mib = Get-QaMetricSum -Rows $sample -Property private_working_set_mib
    $summary.ram.status = $(if (Test-GorkRamBaselineReady) { 'pending' } else { 'record_only' })
    Write-QaRamMetrics -ArtifactRoot $ArtifactRoot -Summary $summary -Checkpoints @(
        @{ id = 'R2'; name = 'active_single_tab'; sampled_at = Get-QaNow; processes = $sample; status = $summary.ram.status }
    )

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
