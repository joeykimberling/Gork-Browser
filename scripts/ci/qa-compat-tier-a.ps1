#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating Tier A compatibility job against a local fixture server.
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
  const payload = { case: "smoke", status: document.readyState === "complete" || document.readyState === "interactive" ? "PASS" : "FAIL" };
  fetch("/__result", { method: "POST", body: JSON.stringify(payload) }).catch(() => {});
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
    $listener = [System.Net.HttpListener]::new()
    $listener.Prefixes.Add("http://127.0.0.1:$port/")
    $listener.Start()

    function Serve-PendingFixtures {
        param($Listener, $Root, $Log)
        while ($true) {
            $ctx = Get-QaHttpContext -Listener $Listener -WaitMs 0
            if (-not $ctx) { break }
            $req = $ctx.Request
            $path = $req.Url.AbsolutePath
            (@{ t = (Get-Date).ToString('o'); method = $req.HttpMethod; path = $path; ua = $req.UserAgent } | ConvertTo-Json -Compress) | Add-Content $Log
            $res = $ctx.Response
            if ($path -eq '/__result' -or $path -eq '/__console') {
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
    $serveUntil = (Get-Date).AddSeconds(5)
    while ((Get-Date) -lt $serveUntil) {
        Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log
        Start-Sleep -Milliseconds 100
    }
    if (-not $hwnd) {
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $proc.Id
        Add-QaCase -Summary $summary -Id 'A-SMOKE' -Status 'fail'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }
    $shot = Join-Path $ArtifactRoot 'screenshots\tiera_smoke.png'
    [void](Invoke-QaCapture -Hwnd $hwnd -OutPath $shot)
    Add-QaCase -Summary $summary -Id 'A-SMOKE' -Status 'pass' -Evidence @('screenshots/', 'logs/fixture-server-requests.jsonl')

    $cycles = 5
    for ($i = 1; $i -le $cycles; $i++) {
        Stop-QaBrowserTree -RootPid $proc.Id
        $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile -Url $url
        $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
        $serveUntil = (Get-Date).AddSeconds(3)
        while ((Get-Date) -lt $serveUntil) {
            Serve-PendingFixtures -Listener $listener -Root $fixtureRoot -Log $log
            Start-Sleep -Milliseconds 100
        }
        if (-not $hwnd) {
            Stop-QaHttpListener -Listener $listener
            Add-QaCase -Summary $summary -Id "A-CYCLE-$i" -Status 'fail'
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
        }
    }
    Add-QaCase -Summary $summary -Id 'A-CYCLES' -Status 'pass'

    $pids = Get-QaDescendantPids -RootPid $proc.Id
    $sample = @(Get-QaProcessSample -Pids $pids)
    $summary.ram.single_tab_tree_pws_mib = Get-QaMetricSum -Rows $sample -Property private_working_set_mib
    $summary.ram.status = $(if (Test-GorkRamBaselineReady) { 'pending' } else { 'record_only' })
    Write-QaRamMetrics -ArtifactRoot $ArtifactRoot -Summary $summary -Checkpoints @(
        @{ id = 'R2'; name = 'active_single_tab'; sampled_at = Get-QaNow; processes = $sample; status = $summary.ram.status }
    )

    Stop-QaBrowserTree -RootPid $proc.Id
    Stop-QaHttpListener -Listener $listener

    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
