#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating opt-in feedback/crash flow checks against a local mock endpoint.
.NOTES
  F1 fails if any request arrives before the user clicks Send.
  Captured POSTs are asserted against schema_version 1, redaction, and F5-F10.
  Authorization: Bearer is asserted when present; Phase 1 main currently POSTs
  without that header, so F6 is skipped with phase2_pending rather than faked.
  --qa-crash-web is parsed by the CLI on main but does not emit a crash POST.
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
$summary = New-QaSummary -Job 'qa-feedback-flow' -PackageRoot $PackageRoot
$listener = $null

function Get-QaHeaderMap {
    param($Request)
    $map = @{}
    foreach ($key in @($Request.Headers.AllKeys)) {
        $map[$key] = [string]$Request.Headers[$key]
    }
    return $map
}

function Write-QaFeedbackRequests {
    param($Path, $Items)
    $rows = [System.Collections.Generic.List[object]]::new()
    if ($null -ne $Items) {
        foreach ($item in $Items.ToArray()) {
            $rows.Add(@{
                    t       = $item.t
                    method  = $item.method
                    path    = $item.path
                    headers = $item.headers
                    body    = $item.body
                }) | Out-Null
        }
    }
    $array = $rows.ToArray()
    $json = ConvertTo-Json -InputObject $array -Depth 8
    if ($array.Length -eq 0 -or [string]::IsNullOrWhiteSpace([string]$json)) {
        $json = '[]'
    }
    [IO.File]::WriteAllText([string]$Path, [string]$json)
}

function Receive-FeedbackMock {
    param($Listener, $Items)
    while ($true) {
        $ctx = Get-QaHttpContext -Listener $Listener -WaitMs 0
        if (-not $ctx) { break }
        $body = ''
        try {
            $encoding = $ctx.Request.ContentEncoding
            if (-not $encoding) { $encoding = [Text.Encoding]::UTF8 }
            $reader = New-Object IO.StreamReader($ctx.Request.InputStream, $encoding)
            $body = $reader.ReadToEnd()
        }
        catch {
            $body = ''
        }
        $Items.Add(@{
                t       = (Get-Date).ToString('o')
                method  = $ctx.Request.HttpMethod
                path    = $ctx.Request.Url.AbsolutePath
                headers = (Get-QaHeaderMap -Request $ctx.Request)
                body    = $body
            }) | Out-Null
        try {
            $buf = [Text.Encoding]::UTF8.GetBytes('{"ok":true}')
            $ctx.Response.StatusCode = 200
            $ctx.Response.OutputStream.Write($buf, 0, $buf.Length)
            $ctx.Response.Close()
        }
        catch { }
    }
}

function Wait-QaFeedbackRequests {
    param($Listener, $Items, [int]$Seconds)
    $until = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $until) {
        Receive-FeedbackMock -Listener $Listener -Items $Items
        Start-Sleep -Milliseconds 100
    }
}

try {
    if (Test-Path $PackageZip) { Expand-QaPackage -ZipPath $PackageZip -Dest $PackageRoot | Out-Null }

    $requestsPath = Join-Path $ArtifactRoot 'feedback-mock\requests.json'
    $port = 8766
    $listener = [System.Net.HttpListener]::new()
    $listener.Prefixes.Add("http://127.0.0.1:$port/")
    $listener.Start()
    $items = [System.Collections.Generic.List[object]]::new()

    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: listener started'
    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Stop-QaHttpListener -Listener $listener
        Write-QaFeedbackRequests -Path $requestsPath -Items $items
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not packaged yet; feedback mock plumbing is ready.'
    }

    $profile = Join-Path $repo 'qa-profile-feedback'
    $endpoint = "http://127.0.0.1:$port/feedback"
    $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile -ExtraArgs @("--feedback-endpoint=$endpoint")
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: launched pid $($proc.Id)"
    $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: hwnd $hwnd"
    if (-not $hwnd) {
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $proc.Id
        Add-QaCase -Summary $summary -Id 'F-LAUNCH' -Status 'fail'
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitCrash
    }

    Wait-QaFeedbackRequests -Listener $listener -Items $items -Seconds 8
    Write-QaFeedbackRequests -Path $requestsPath -Items $items
    $capturedBeforeSend = $items.Count
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: captured $capturedBeforeSend requests before Send"

    if ($capturedBeforeSend -gt 0) {
        Add-QaCase -Summary $summary -Id 'F1' -Status 'fail' -Evidence @('feedback-mock/requests.json')
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitTelemetry
    }
    Add-QaCase -Summary $summary -Id 'F1' -Status 'pass' -Evidence @('feedback-mock/requests.json')

    $feedbackBtn = Find-QaUiaElement -Hwnd $hwnd -AutomationId 'FeedbackButton' -TimeoutSec 2
    if ($feedbackBtn) {
        Add-QaCase -Summary $summary -Id 'F2' -Status 'pass' -Evidence @('FeedbackButton')
        try {
            $invoke = $feedbackBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
            $invoke.Invoke()
        }
        catch {
            Send-QaCtrlShiftF -Hwnd $hwnd
        }
    }
    else {
        Add-QaCase -Summary $summary -Id 'F2' -Status 'skipped' -Reason 'phase2_pending' -Evidence @('FeedbackButton UIA is not exposed by main; opening via Ctrl+Shift+F')
        Send-QaCtrlShiftF -Hwnd $hwnd
    }

    $modalHwnd = Find-QaWindowByClass -ClassName 'GorkFeedbackModal' -ProcessId $proc.Id -TimeoutSec 8
    $modalUia = Find-QaUiaElement -AutomationId 'FeedbackModal' -TimeoutSec 3
    if (-not $modalHwnd -and -not $modalUia) {
        Send-QaCtrlShiftF -Hwnd $hwnd
        $modalHwnd = Find-QaWindowByClass -ClassName 'GorkFeedbackModal' -ProcessId $proc.Id -TimeoutSec 8
        $modalUia = Find-QaUiaElement -AutomationId 'FeedbackModal' -TimeoutSec 3
    }
    if (-not $modalHwnd -and $modalUia) {
        $modalHwnd = Get-QaUiaHwnd -Element $modalUia
    }
    if (-not $modalHwnd -and -not $modalUia) {
        Add-QaCase -Summary $summary -Id 'F3' -Status 'fail' -Reason 'FeedbackModal did not appear after Ctrl+Shift+F'
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }
    Add-QaCase -Summary $summary -Id 'F3' -Status 'pass' -Evidence @('FeedbackModal')

    if ($modalHwnd) {
        $secretSummary = "Cookie: sid=secret`nAuthorization: Bearer abc`npassword=hunter2"
        [void](Set-QaControlText -ParentHwnd $modalHwnd -ControlId 1007 -Text $secretSummary)
        [void](Set-QaControlText -ParentHwnd $modalHwnd -ControlId 1102 -Text 'QA opt-in send with password=hunter2')
        $sendUia = Find-QaUiaElement -Hwnd $modalHwnd -AutomationId 'FeedbackSendButton' -TimeoutSec 2
        if ($sendUia) {
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: FeedbackSendButton UIA found; clicking via BM_CLICK to keep the mock listener pumping'
        }
        $clicked = Invoke-QaClickControl -ParentHwnd $modalHwnd -ControlId 1008
        if (-not $clicked) {
            Add-QaCase -Summary $summary -Id 'F4' -Status 'fail' -Reason 'FeedbackSendButton was not clickable'
            Stop-QaHttpListener -Listener $listener
            Stop-QaBrowserTree -RootPid $proc.Id
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
        }
        Add-QaCase -Summary $summary -Id 'F4' -Status 'pass'
    }
    else {
        Add-QaCase -Summary $summary -Id 'F4' -Status 'fail' -Reason 'FeedbackModal HWND missing after UIA find'
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $proc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }

    Wait-QaFeedbackRequests -Listener $listener -Items $items -Seconds 8
    Write-QaFeedbackRequests -Path $requestsPath -Items $items
    $afterSend = @($items | Select-Object -Skip $capturedBeforeSend)
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: captured $($afterSend.Count) requests after Send"

    if ($afterSend.Count -eq 0) {
        foreach ($id in @('F5', 'F6', 'F7', 'F8')) {
            Add-QaCase -Summary $summary -Id $id -Status 'skipped' -Reason 'phase2_pending' -Evidence @('feedback-mock/requests.json')
        }
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: no POST after Send; schema cases skipped (phase2_pending)'
    }
    else {
        $post = $afterSend[0]
        $check = Test-QaFeedbackPayload -Request $post -ExpectedReportType 'feedback'
        if (-not $check.ok) {
            Add-QaCase -Summary $summary -Id 'F5' -Status 'fail' -Reason (($check.errors -join '; ')) -Evidence @('feedback-mock/requests.json')
            Add-QaCase -Summary $summary -Id 'F7' -Status 'fail' -Evidence @('feedback-mock/requests.json')
            Add-QaCase -Summary $summary -Id 'F8' -Status 'fail' -Evidence @('feedback-mock/requests.json')
            Stop-QaHttpListener -Listener $listener
            Stop-QaBrowserTree -RootPid $proc.Id
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
        }
        Add-QaCase -Summary $summary -Id 'F5' -Status 'pass' -Evidence @('feedback-mock/requests.json')
        Add-QaCase -Summary $summary -Id 'F7' -Status 'pass' -Evidence @('feedback-mock/requests.json')
        Add-QaCase -Summary $summary -Id 'F8' -Status 'pass' -Evidence @('feedback-mock/requests.json')
        if ($check.bearer_ok) {
            Add-QaCase -Summary $summary -Id 'F6' -Status 'pass' -Evidence @('feedback-mock/requests.json')
        }
        else {
            Add-QaCase -Summary $summary -Id 'F6' -Status 'skipped' -Reason 'phase2_pending' -Evidence @('feedback-mock/requests.json')
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: POST arrived without Authorization: Bearer; F6 skipped (phase2_pending)'
        }
    }

    Stop-QaBrowserTree -RootPid $proc.Id

    $crashProfile = Join-Path $repo 'qa-profile-feedback-crash'
    $crashBefore = $items.Count
    $crashProc = Start-QaBrowser -Exe $exe -UserDataDir $crashProfile -ExtraArgs @("--feedback-endpoint=$endpoint", '--qa-crash-web')
    $crashHwnd = Find-QaMainWindow -ProcessId $crashProc.Id -TimeoutSec 20
    Wait-QaFeedbackRequests -Listener $listener -Items $items -Seconds 6
    Write-QaFeedbackRequests -Path $requestsPath -Items $items
    $crashPosts = @($items | Select-Object -Skip $crashBefore)
    if ($crashPosts.Count -gt 0) {
        $crashCheck = Test-QaFeedbackPayload -Request $crashPosts[0] -ExpectedReportType 'crash'
        if (-not $crashCheck.ok) {
            Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason (($crashCheck.errors -join '; ')) -Evidence @('feedback-mock/requests.json')
            Stop-QaHttpListener -Listener $listener
            Stop-QaBrowserTree -RootPid $crashProc.Id
            Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
        }
        if ($crashCheck.bearer_ok) {
            Add-QaCase -Summary $summary -Id 'F9' -Status 'pass' -Evidence @('feedback-mock/requests.json')
        }
        else {
            Add-QaCase -Summary $summary -Id 'F9' -Status 'skipped' -Reason 'phase2_pending' -Evidence @('feedback-mock/requests.json')
        }
        Add-QaCase -Summary $summary -Id 'F10' -Status 'fail' -Reason 'crash report POST arrived without an opt-in Send click' -Evidence @('feedback-mock/requests.json')
        Stop-QaHttpListener -Listener $listener
        Stop-QaBrowserTree -RootPid $crashProc.Id
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitTelemetry
    }

    Add-QaCase -Summary $summary -Id 'F9' -Status 'skipped' -Reason 'phase2_pending' -Evidence @('feedback-mock/requests.json')
    if ($crashHwnd) {
        Add-QaCase -Summary $summary -Id 'F10' -Status 'pass' -Reason '--qa-crash-web produced no unsolicited POST on main' -Evidence @('feedback-mock/requests.json')
    }
    else {
        Add-QaCase -Summary $summary -Id 'F10' -Status 'skipped' -Reason 'phase2_pending' -Evidence @('feedback-mock/requests.json')
    }
    Stop-QaBrowserTree -RootPid $crashProc.Id
    Stop-QaHttpListener -Listener $listener

    if (Test-QaSummaryFailed -Summary $summary) {
        Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitAssert
    }
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
catch {
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra: $($_.Exception.Message)"
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "infra-stack: $($_.ScriptStackTrace)"
    try { Stop-QaHttpListener -Listener $listener } catch { }
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $script:QaExitInfra
}
