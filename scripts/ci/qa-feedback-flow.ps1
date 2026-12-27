#Requires -Version 5.1
<#
.SYNOPSIS
  PR-gating opt-in feedback/crash flow checks against a local mock endpoint.
.NOTES
  F1 fails if any request arrives before the user clicks Send.
  Captured POSTs are asserted against schema_version 1, redaction, Bearer auth,
  and F5-F10. Zero POSTs after Send is a hard failure.
  Crash reports are opt-in: --qa-crash-web must not POST; relaunching the same
  profile shows the recovery dialog, and Send is required before a crash POST.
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

function Write-QaFeedbackDiagnostics {
    param(
        [long]$ModalHwnd = 0,
        [string]$LogPrefix = '',
        [string]$Reason = ''
    )
    $summaryText = ''
    $detailsText = ''
    $previewText = ''
    $statusText = ''
    $modalAlive = $false
    $responding = $false
    if ($ModalHwnd -gt 0 -and (Test-QaWindowExists -Hwnd $ModalHwnd)) {
        $modalAlive = $true
        $responding = Test-QaWindowResponding -Hwnd $ModalHwnd
        $summaryText = [string](Get-QaControlText -ParentHwnd $ModalHwnd -ControlId 1021)
        $detailsText = [string](Get-QaControlText -ParentHwnd $ModalHwnd -ControlId 1022)
        $previewText = [string](Get-QaControlText -ParentHwnd $ModalHwnd -ControlId 1109)
        $statusText = Get-QaWindowTitle -Hwnd $ModalHwnd
        $children = @(Get-QaChildDump -ParentHwnd $ModalHwnd)
        foreach ($child in $children) {
            $childText = ([string]$child.text) -replace '\s+', ' '
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message ("feedback-diag: child id=$($child.id) class=$($child.class) text='$childText'")
        }
    }
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message ("feedback-diag: reason=$Reason modal_alive=$modalAlive responding=$responding title='$statusText' summary='$summaryText' details='$detailsText' preview_len=$($previewText.Length)")
    if ($previewText) {
        $previewOneLine = ($previewText -replace '\s+', ' ').Trim()
        if ($previewOneLine.Length -gt 400) { $previewOneLine = $previewOneLine.Substring(0, 400) }
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback-diag: preview=$previewOneLine"
    }
    foreach ($suffix in @('.stdout.txt', '.stderr.txt')) {
        $path = "$LogPrefix$suffix"
        if ($LogPrefix -and (Test-Path -LiteralPath $path)) {
            $tail = @(Get-Content -LiteralPath $path -Tail 40 -ErrorAction SilentlyContinue)
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message ("feedback-diag: $path tail=" + (($tail -join ' | ')))
        }
    }
}

function Stop-QaFeedbackJob {
    param(
        [int]$ProcessId = 0,
        [int]$ExitCode,
        [long]$ModalHwnd = 0,
        [string]$LogPrefix = '',
        [string]$Reason = ''
    )
    if ($Reason -or $ModalHwnd -gt 0 -or $LogPrefix) {
        Write-QaFeedbackDiagnostics -ModalHwnd $ModalHwnd -LogPrefix $LogPrefix -Reason $Reason
    }
    Stop-QaHttpListener -Listener $listener
    if ($ProcessId) { Stop-QaBrowserTree -RootPid $ProcessId }
    Complete-QaJob -Summary $summary -ArtifactRoot $ArtifactRoot -ExitCode $ExitCode
}

try {
    if (Test-Path $PackageZip) { Expand-QaPackage -ZipPath $PackageZip -Dest $PackageRoot | Out-Null }

    $requestsPath = Join-Path $ArtifactRoot 'feedback-mock\requests.json'
    $port = 8766
    $listener = [System.Net.HttpListener]::new()
    $listener.Prefixes.Add("http://127.0.0.1:$port/")
    $listener.Start()
    $items = [System.Collections.Generic.List[object]]::new()
    $feedbackToken = 'gork-qa-feedback-token'

    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: listener started'
    $endpointProbe = "http://127.0.0.1:$port/feedback"
    $http = [System.Net.Http.HttpClient]::new()
    try {
        $probeBody = [System.Net.Http.StringContent]::new('{"probe":true}', [Text.Encoding]::UTF8, 'application/json')
        $probeTask = $http.PostAsync($endpointProbe, $probeBody)
        $probeDeadline = (Get-Date).AddSeconds(5)
        while (-not $probeTask.IsCompleted -and (Get-Date) -lt $probeDeadline) {
            Receive-FeedbackMock -Listener $listener -Items $items
            Start-Sleep -Milliseconds 50
        }
        if (-not $probeTask.IsCompleted -or -not $probeTask.Result.IsSuccessStatusCode) {
            throw "feedback mock listener self-test failed listening=$($listener.IsListening) completed=$($probeTask.IsCompleted)"
        }
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: listener self-test captured $($items.Count) request(s)"
    }
    finally {
        $http.Dispose()
        $items.Clear()
        Write-QaFeedbackRequests -Path $requestsPath -Items $items
    }
    $exe = Find-GorkBrowserExe -PackageRoot $PackageRoot
    if (-not $exe) {
        Stop-QaHttpListener -Listener $listener
        Write-QaFeedbackRequests -Path $requestsPath -Items $items
        Invoke-QaBootstrapSkip -Summary $summary -ArtifactRoot $ArtifactRoot -Reason 'gork-browser.exe is not packaged yet; feedback mock plumbing is ready.'
    }

    $profile = Join-Path $repo 'qa-profile-feedback'
    if (Test-Path $profile) { Remove-Item -Recurse -Force $profile }
    Set-QaFeedbackToken -UserDataDir $profile -Token $feedbackToken
    $endpoint = "http://127.0.0.1:$port/feedback"
    $browserLog = Join-Path $ArtifactRoot 'logs\feedback-browser'
    $tokenFile = Join-Path $profile 'feedback_webhook_token.local'
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: endpoint=$endpoint token_file=$tokenFile token_file_present=$(Test-Path -LiteralPath $tokenFile)"
    $proc = Start-QaBrowser -Exe $exe -UserDataDir $profile -ExtraArgs @("--feedback-endpoint=$endpoint") -LogPath $browserLog
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: launched pid $($proc.Id)"
    try {
        $cmd = (Get-CimInstance Win32_Process -Filter "ProcessId=$($proc.Id)").CommandLine
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: cmdline=$cmd"
    }
    catch {
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: cmdline unavailable: $($_.Exception.Message)"
    }
    $hwnd = Find-QaMainWindow -ProcessId $proc.Id -TimeoutSec 30
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: hwnd $hwnd"
    if (-not $hwnd) {
        Add-QaCase -Summary $summary -Id 'F-LAUNCH' -Status 'fail'
        Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitCrash
    }

    Wait-QaFeedbackRequests -Listener $listener -Items $items -Seconds 8
    Write-QaFeedbackRequests -Path $requestsPath -Items $items
    $capturedBeforeSend = $items.Count
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: captured $capturedBeforeSend requests before Send"

    if ($capturedBeforeSend -gt 0) {
        Add-QaCase -Summary $summary -Id 'F1' -Status 'fail' -Evidence @('feedback-mock/requests.json')
        Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitTelemetry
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
        Add-QaCase -Summary $summary -Id 'F2' -Status 'skipped' -Reason 'FeedbackButton UIA missing; opening via Ctrl+Shift+F' -Evidence @('FeedbackButton')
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
        Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitAssert
    }
    Add-QaCase -Summary $summary -Id 'F3' -Status 'pass' -Evidence @('FeedbackModal')

    if ($modalHwnd) {
        # FEEDBACK_SUMMARY (1021) is a single-line EDIT; FEEDBACK_DETAILS (1022) is multiline.
        $secretSummary = 'Cookie: sid=secret'
        $secretDetails = "Authorization: Bearer abc`npassword=hunter2`nQA opt-in send"
        $summarySet = Set-QaControlText -ParentHwnd $modalHwnd -ControlId 1021 -Text $secretSummary
        $detailsSet = Set-QaControlText -ParentHwnd $modalHwnd -ControlId 1022 -Text $secretDetails
        $summaryRead = [string](Get-QaControlText -ParentHwnd $modalHwnd -ControlId 1021)
        $detailsRead = [string](Get-QaControlText -ParentHwnd $modalHwnd -ControlId 1022)
        $previewRead = [string](Get-QaControlText -ParentHwnd $modalHwnd -ControlId 1109)
        $previewHwnd = [GorkQaWin]::GetDlgItem([IntPtr]$modalHwnd, 1109)
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: readback summary='$summaryRead' details='$detailsRead' preview_hwnd=$previewHwnd preview_len=$($previewRead.Length)"
        foreach ($child in @(Get-QaChildDump -ParentHwnd $modalHwnd)) {
            $childText = ([string]$child.text) -replace '\s+', ' '
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message ("feedback: child id=$($child.id) class=$($child.class) text='$childText'")
        }
        if (-not $summarySet -or -not $detailsSet) {
            Add-QaCase -Summary $summary -Id 'F4' -Status 'fail' -Reason "Set-QaControlText failed summary=$summarySet details=$detailsSet (expected FEEDBACK_SUMMARY=1021 FEEDBACK_DETAILS=1022)"
            Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitAssert -ModalHwnd $modalHwnd -LogPrefix $browserLog -Reason 'set-text-failed'
        }
        $sendUia = Find-QaUiaElement -Hwnd $modalHwnd -AutomationId 'FeedbackSendButton' -TimeoutSec 2
        if ($sendUia) {
            Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: FeedbackSendButton UIA found; posting WM_COMMAND BN_CLICKED to the modal'
        }
        $clicked = Invoke-QaClickControl -ParentHwnd $modalHwnd -ControlId 1008
        if (-not $clicked) {
            Add-QaCase -Summary $summary -Id 'F4' -Status 'fail' -Reason 'FeedbackSendButton was not clickable'
            Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitAssert -ModalHwnd $modalHwnd -LogPrefix $browserLog -Reason 'send-not-clickable'
        }
        $pumpUntil = (Get-Date).AddSeconds(2)
        while ((Get-Date) -lt $pumpUntil) {
            Receive-FeedbackMock -Listener $listener -Items $items
            Start-Sleep -Milliseconds 50
        }
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: modal_alive_after_send=$(Test-QaWindowExists -Hwnd $modalHwnd) responding=$(if (Test-QaWindowExists -Hwnd $modalHwnd) { Test-QaWindowResponding -Hwnd $modalHwnd } else { $false }) captured=$($items.Count)"
        Add-QaCase -Summary $summary -Id 'F4' -Status 'pass'
    }
    else {
        Add-QaCase -Summary $summary -Id 'F4' -Status 'fail' -Reason 'FeedbackModal HWND missing after UIA find'
        Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitAssert
    }

    Wait-QaFeedbackRequests -Listener $listener -Items $items -Seconds 8
    Write-QaFeedbackRequests -Path $requestsPath -Items $items
    $afterSend = @($items | Select-Object -Skip $capturedBeforeSend)
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "feedback: captured $($afterSend.Count) requests after Send"

    if ($afterSend.Count -eq 0) {
        foreach ($id in @('F5', 'F6', 'F7', 'F8')) {
            Add-QaCase -Summary $summary -Id $id -Status 'fail' -Reason '0 POSTs after Send' -Evidence @('feedback-mock/requests.json')
        }
        Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message 'feedback: no POST after Send; failing F5-F8'
        Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitAssert -ModalHwnd $modalHwnd -LogPrefix $browserLog -Reason 'zero-posts-after-send'
    }

    $post = $afterSend[0]
    $expectedSummary = 'Cookie: [redacted]'
    $expectedDetails = "Authorization: [redacted]`npassword=[redacted]`nQA opt-in send"
    $check = Test-QaFeedbackPayload -Request $post -ExpectedReportType 'feedback' -ExpectedToken $feedbackToken -ExpectedSummary $expectedSummary -ExpectedDetails $expectedDetails
    if (-not $check.ok) {
        Add-QaCase -Summary $summary -Id 'F5' -Status 'fail' -Reason (($check.errors -join '; ')) -Evidence @('feedback-mock/requests.json')
        Add-QaCase -Summary $summary -Id 'F7' -Status 'fail' -Evidence @('feedback-mock/requests.json')
        Add-QaCase -Summary $summary -Id 'F8' -Status 'fail' -Evidence @('feedback-mock/requests.json')
        if ($check.bearer_ok) {
            Add-QaCase -Summary $summary -Id 'F6' -Status 'pass' -Evidence @('feedback-mock/requests.json')
        }
        else {
            Add-QaCase -Summary $summary -Id 'F6' -Status 'fail' -Reason 'Authorization: Bearer header missing or mismatched' -Evidence @('feedback-mock/requests.json')
        }
        Stop-QaFeedbackJob -ProcessId $proc.Id -ExitCode $script:QaExitAssert -ModalHwnd $modalHwnd -LogPrefix $browserLog -Reason 'payload-assert-failed'
    }
    Add-QaCase -Summary $summary -Id 'F5' -Status 'pass' -Evidence @('feedback-mock/requests.json')
    Add-QaCase -Summary $summary -Id 'F7' -Status 'pass' -Evidence @('feedback-mock/requests.json')
    Add-QaCase -Summary $summary -Id 'F8' -Status 'pass' -Evidence @('feedback-mock/requests.json')
    Add-QaCase -Summary $summary -Id 'F6' -Status 'pass' -Evidence @('feedback-mock/requests.json')

    Stop-QaBrowserTree -RootPid $proc.Id

    $crashProfile = Join-Path $repo 'qa-profile-feedback-crash'
    if (Test-Path $crashProfile) { Remove-Item -Recurse -Force $crashProfile }
    Set-QaFeedbackToken -UserDataDir $crashProfile -Token $feedbackToken
    $crashDumpDir = Join-Path $crashProfile 'crashes'
    New-Item -ItemType Directory -Force -Path $crashDumpDir | Out-Null
    $crashBefore = $items.Count
    $crashProc = Start-QaBrowser -Exe $exe -UserDataDir $crashProfile -ExtraArgs @(
        "--feedback-endpoint=$endpoint",
        "--crash-dump-dir=$crashDumpDir",
        '--qa-crash-web'
    )
    $crashExited = $crashProc.WaitForExit(20000)
    $crashDeadline = (Get-Date).AddSeconds(6)
    while ((Get-Date) -lt $crashDeadline) {
        Receive-FeedbackMock -Listener $listener -Items $items
        Start-Sleep -Milliseconds 100
    }
    Write-QaFeedbackRequests -Path $requestsPath -Items $items
    $crashProc.Refresh()
    $crashExitCode = $null
    if ($crashProc.HasExited) { $crashExitCode = $crashProc.ExitCode }
    $markerPath = Join-Path $crashProfile 'session.crash'
    $metaPath = Join-Path $crashProfile 'session.crash.json'
    $dumpPath = Join-Path $crashDumpDir 'gork-crash.dmp'
    $markerOk = Test-Path -LiteralPath $markerPath
    $dumpOk = (Test-Path -LiteralPath $metaPath) -or (Test-Path -LiteralPath $dumpPath)
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "crash: exited=$crashExited exit=$crashExitCode marker=$markerOk dump=$dumpOk"

    if (-not $crashExited -or -not $crashProc.HasExited -or $crashExitCode -eq 0 -or -not $markerOk -or -not $dumpOk) {
        Add-QaCase -Summary $summary -Id 'F10' -Status 'fail' -Reason "qa-crash-web did not abort with marker/dump (exited=$crashExited exit=$crashExitCode marker=$markerOk dump=$dumpOk)" -Evidence @('feedback-mock/requests.json')
        Stop-QaFeedbackJob -ProcessId $crashProc.Id -ExitCode $script:QaExitCrash
    }

    $crashPosts = @($items | Select-Object -Skip $crashBefore)
    if ($crashPosts.Count -gt 0) {
        Add-QaCase -Summary $summary -Id 'F10' -Status 'fail' -Reason 'crash report POST arrived without an opt-in Send click' -Evidence @('feedback-mock/requests.json')
        Stop-QaFeedbackJob -ProcessId $crashProc.Id -ExitCode $script:QaExitTelemetry
    }
    Add-QaCase -Summary $summary -Id 'F10' -Status 'pass' -Reason '--qa-crash-web aborted with marker/dump and produced no unsolicited POST' -Evidence @('feedback-mock/requests.json')
    Stop-QaBrowserTree -RootPid $crashProc.Id

    $relaunchBefore = $items.Count
    $relaunch = Start-QaBrowser -Exe $exe -UserDataDir $crashProfile -ExtraArgs @(
        "--feedback-endpoint=$endpoint",
        "--crash-dump-dir=$crashDumpDir"
    )
    $relaunchHwnd = Find-QaMainWindow -ProcessId $relaunch.Id -TimeoutSec 30
    if (-not $relaunchHwnd) {
        Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason 'relaunch after crash did not create a main window'
        Stop-QaFeedbackJob -ProcessId $relaunch.Id -ExitCode $script:QaExitCrash
    }

    $crashDlg = Find-QaWindowByClass -ClassName 'GorkCrashRecoveryBanner' -ProcessId $relaunch.Id -TimeoutSec 10
    $crashBannerUia = Find-QaUiaElement -AutomationId 'CrashRecoveryBanner' -TimeoutSec 3
    if (-not $crashDlg -and $crashBannerUia) {
        $crashDlg = Get-QaUiaHwnd -Element $crashBannerUia
    }
    if (-not $crashDlg) {
        Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason 'CrashRecoveryBanner did not appear after relaunch with the crashed profile'
        Stop-QaFeedbackJob -ProcessId $relaunch.Id -ExitCode $script:QaExitAssert
    }

    $reviewClicked = Invoke-QaClickControl -ParentHwnd $crashDlg -ControlId 1010
    if (-not $reviewClicked) {
        $reviewUia = Find-QaUiaElement -Hwnd $crashDlg -AutomationId 'CrashReportReviewButton' -TimeoutSec 2
        if ($reviewUia) {
            try {
                $invoke = $reviewUia.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
                $invoke.Invoke()
                $reviewClicked = $true
            }
            catch { }
        }
    }
    if (-not $reviewClicked) {
        Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason 'Review & Send Crash Report control 1010 was not clickable'
        Stop-QaFeedbackJob -ProcessId $relaunch.Id -ExitCode $script:QaExitAssert
    }
    Start-Sleep -Milliseconds 400
    Wait-QaFeedbackRequests -Listener $listener -Items $items -Seconds 1
    $afterReview = @($items | Select-Object -Skip $relaunchBefore)
    if ($afterReview.Count -gt 0) {
        Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason 'crash POST arrived after Review but before Send' -Evidence @('feedback-mock/requests.json')
        Stop-QaFeedbackJob -ProcessId $relaunch.Id -ExitCode $script:QaExitTelemetry
    }

    $sendClicked = Invoke-QaClickControl -ParentHwnd $crashDlg -ControlId 1023
    if (-not $sendClicked) {
        Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason 'crash modal Send control 1023 was not clickable'
        Stop-QaFeedbackJob -ProcessId $relaunch.Id -ExitCode $script:QaExitAssert
    }

    Wait-QaFeedbackRequests -Listener $listener -Items $items -Seconds 8
    Write-QaFeedbackRequests -Path $requestsPath -Items $items
    $optInCrashPosts = @($items | Select-Object -Skip $relaunchBefore)
    if ($optInCrashPosts.Count -eq 0) {
        Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason 'no crash POST arrived after opt-in Send' -Evidence @('feedback-mock/requests.json')
        Stop-QaFeedbackJob -ProcessId $relaunch.Id -ExitCode $script:QaExitAssert
    }
    $crashCheck = Test-QaFeedbackPayload -Request $optInCrashPosts[0] -ExpectedReportType 'crash' -ExpectedToken $feedbackToken
    if (-not $crashCheck.ok) {
        Add-QaCase -Summary $summary -Id 'F9' -Status 'fail' -Reason (($crashCheck.errors -join '; ')) -Evidence @('feedback-mock/requests.json')
        Stop-QaFeedbackJob -ProcessId $relaunch.Id -ExitCode $script:QaExitAssert
    }
    Add-QaCase -Summary $summary -Id 'F9' -Status 'pass' -Evidence @('feedback-mock/requests.json')

    Stop-QaBrowserTree -RootPid $relaunch.Id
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
