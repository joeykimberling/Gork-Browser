#Requires -Version 5.1
# Shared QA harness runtime. Dot-source from job scripts.

Set-StrictMode -Version Latest

$script:QaExitPass = 0
$script:QaExitAssert = 1
$script:QaExitInfra = 2
$script:QaExitCrash = 3
$script:QaExitTelemetry = 4
$script:QaExitRam = 5

function Get-QaNow {
    return (Get-Date).ToString('o')
}

function New-QaSummary {
    param(
        [Parameter(Mandatory = $true)][string]$Job,
        [string]$PackageRoot
    )
    $ramStatus = if (Test-GorkRamBaselineReady) { 'pending' } else { 'record_only' }
    return @{
        job            = $Job
        commit         = $env:GITHUB_SHA
        build_version  = $env:GITHUB_RUN_ID
        runner_image   = "$($env:ImageOS) $($env:ImageVersion)"
        shell          = 'rust-win32'
        started_at     = Get-QaNow
        exit_code      = 0
        package_root   = $PackageRoot
        ram            = @{
            cold_idle_60s_shell_pws_mib = $null
            cold_idle_60s_tree_pws_mib  = $null
            single_tab_tree_pws_mib     = $null
            multi_tab_5_tree_pws_mib    = $null
            post_close_tree_pws_mib     = $null
            reclaimed_fraction          = $null
            baseline_id                 = $null
            status                      = $ramStatus
        }
        cases          = @()
    }
}

function Add-QaCase {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Summary,
        [Parameter(Mandatory = $true)][string]$Id,
        [Parameter(Mandatory = $true)][string]$Status,
        [double]$DurationS = 0,
        [string[]]$Evidence = @(),
        [string]$Reason = ''
    )
    $case = @{
        id         = $Id
        status     = $Status
        duration_s = [math]::Round($DurationS, 3)
        evidence   = @($Evidence)
    }
    if (-not [string]::IsNullOrWhiteSpace($Reason)) {
        $case.reason = $Reason
    }
    $Summary.cases += $case
}

function Test-QaSummaryFailed {
    param([Parameter(Mandatory = $true)][hashtable]$Summary)
    foreach ($case in @($Summary.cases)) {
        $status = [string]$case.status
        if ($status -in @('fail', 'inconclusive')) {
            return $true
        }
    }
    return $false
}

function Expand-QaPackage {
    param(
        [string]$ZipPath,
        [string]$Dest
    )
    if (-not (Test-Path $ZipPath)) {
        throw "Package zip missing: $ZipPath"
    }
    if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
    New-Item -ItemType Directory -Force -Path $Dest | Out-Null
    Expand-Archive -Path $ZipPath -DestinationPath $Dest -Force
    return $Dest
}

function Write-QaRamMetrics {
    param(
        [Parameter(Mandatory = $true)][string]$ArtifactRoot,
        [Parameter(Mandatory = $true)][hashtable]$Summary,
        [object[]]$Checkpoints = @()
    )
    $metrics = @{
        schema_version = 1
        commit         = $Summary.commit
        build_version  = $Summary.build_version
        runner_image   = $Summary.runner_image
        shell_exe      = 'gork-browser.exe'
        units          = 'MiB'
        baseline_id    = $null
        checkpoints    = @($Checkpoints)
        reclaim        = @{
            tree_private_working_set_r3_mib = $null
            tree_private_working_set_r4_mib = $null
            reclaimed_fraction              = $null
            status                          = $(if (Test-GorkRamBaselineReady) { 'pending' } else { 'record_only' })
        }
        gates          = @()
    }
    ($metrics | ConvertTo-Json -Depth 8) | Set-Content -Path (Join-Path $ArtifactRoot 'ram-metrics.json') -Encoding utf8
}

function Get-QaProcessSample {
    param([int[]]$Pids)
    $rows = @()
    foreach ($procId in $Pids) {
        $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
        if (-not $p) { continue }
        $ws = [math]::Round(($p.WorkingSet64 / 1MB), 3)
        $priv = [math]::Round(($p.PrivateMemorySize64 / 1MB), 3)
        $peak = [math]::Round(($p.PeakWorkingSet64 / 1MB), 3)
        $role = 'other'
        if ($p.ProcessName -eq 'gork-browser') { $role = 'shell' }
        elseif ($p.ProcessName -like 'WebKit*') { $role = 'webkit_children' }
        $rows += @{
            pid                      = $p.Id
            name                     = "$($p.ProcessName).exe"
            role                     = $role
            private_working_set_mib  = $priv
            working_set_mib          = $ws
            private_bytes_mib        = $priv
            peak_working_set_mib     = $peak
        }
    }
    return @($rows)
}

function Get-QaMetricSum {
    param(
        [object[]]$Rows,
        [Parameter(Mandatory = $true)][string]$Property
    )
    $values = @($Rows | ForEach-Object { $_.$Property } | Where-Object { $null -ne $_ })
    if ($values.Count -eq 0) { return 0 }
    return ($values | Measure-Object -Sum).Sum
}

# HttpListener has no Pending() method. Keep one outstanding GetContextAsync
# so QA loops can poll without blocking the browser under test.
$script:QaHttpTask = $null

function Get-QaHttpContext {
    param(
        [Parameter(Mandatory = $true)]$Listener,
        [int]$WaitMs = 0
    )
    if (-not $Listener.IsListening) { return $null }
    if (-not $script:QaHttpTask) {
        $script:QaHttpTask = $Listener.GetContextAsync()
    }
    if (-not $script:QaHttpTask.Wait([int]$WaitMs)) {
        return $null
    }
    $ctx = $script:QaHttpTask.Result
    $script:QaHttpTask = $null
    return $ctx
}

function Stop-QaHttpListener {
    param($Listener)
    try {
        if ($null -ne $Listener) {
            $Listener.Close()
        }
    }
    catch {
        try { $Listener.Abort() } catch { }
    }
    $script:QaHttpTask = $null
}

function Get-QaDescendantPids {
    param([int]$RootPid)
    $all = Get-CimInstance Win32_Process
    $wanted = New-Object System.Collections.Generic.HashSet[int]
    [void]$wanted.Add($RootPid)
    $changed = $true
    while ($changed) {
        $changed = $false
        foreach ($proc in $all) {
            if ($wanted.Contains([int]$proc.ParentProcessId) -and -not $wanted.Contains([int]$proc.ProcessId)) {
                [void]$wanted.Add([int]$proc.ProcessId)
                $changed = $true
            }
        }
    }
    return @($wanted)
}

function Stop-QaBrowserTree {
    param([int]$RootPid)
    $names = @('gork-browser', 'WebKitWebProcess', 'WebKitNetworkProcess', 'WebKitGPUProcess')
    if ($RootPid) {
        foreach ($procId in (Get-QaDescendantPids -RootPid $RootPid)) {
            Stop-Process -Id $procId -Force -ErrorAction SilentlyContinue
        }
    }
    Get-Process -Name $names -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}

function Find-QaMainWindow {
    param([int]$ProcessId, [int]$TimeoutSec = 30)
    if (-not ('GorkQaWin' -as [type])) {
        Add-Type -TypeDefinition @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class GorkQaWin {
    public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hDlg, int nIDDlgItem);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr hwndParent, IntPtr hwndChildAfter, string lpszClass, string lpszWindow);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SetWindowText(IntPtr hWnd, string lpString);
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, System.Text.StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, System.Text.StringBuilder lpClassName, int nMaxCount);
    public const uint WM_CLOSE = 0x0010;
    public const uint WM_NULL = 0x0000;
    public const uint BM_CLICK = 0x00F5;
    public const int SW_RESTORE = 9;
    public const uint KEYEVENTF_KEYUP = 0x0002;
    public const byte VK_SHIFT = 0x10;
    public const byte VK_CONTROL = 0x11;
    public const byte VK_F = 0x46;
    public static void SendCtrlShiftF() {
        keybd_event(VK_CONTROL, 0, 0, UIntPtr.Zero);
        keybd_event(VK_SHIFT, 0, 0, UIntPtr.Zero);
        keybd_event(VK_F, 0, 0, UIntPtr.Zero);
        keybd_event(VK_F, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
        keybd_event(VK_SHIFT, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
        keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
    }
}
"@
    }
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $script:foundHwnd = [IntPtr]::Zero
        $script:foundArea = 0
        $targetPid = [uint32]$ProcessId
        $callback = [GorkQaWin+EnumProc]{
            param([IntPtr]$hWnd, [IntPtr]$lParam)
            $pidOut = [uint32]0
            [void][GorkQaWin]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
            if ($pidOut -eq $targetPid -and [GorkQaWin]::IsWindowVisible($hWnd)) {
                $rect = New-Object GorkQaWin+RECT
                if ([GorkQaWin]::GetWindowRect($hWnd, [ref]$rect)) {
                    $area = [Math]::Max(0, $rect.Right - $rect.Left) * [Math]::Max(0, $rect.Bottom - $rect.Top)
                    if ($area -gt $script:foundArea) {
                        $script:foundArea = $area
                        $script:foundHwnd = $hWnd
                    }
                }
            }
            return $true
        }
        [void][GorkQaWin]::EnumWindows($callback, [IntPtr]::Zero)
        if ($script:foundHwnd -ne [IntPtr]::Zero -and $script:foundArea -ge 200) {
            return [int64]$script:foundHwnd
        }
        Start-Sleep -Milliseconds 250
    }
    return 0
}

function Start-QaBrowser {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [string]$UserDataDir,
        [string]$Url,
        [string]$LogPath,
        [string[]]$ExtraArgs = @()
    )
    $args = @()
    if ($UserDataDir) {
        New-Item -ItemType Directory -Force -Path $UserDataDir | Out-Null
        $args += "--user-data-dir=$UserDataDir"
    }
    $args += '--qa-mode'
    foreach ($extra in @($ExtraArgs)) {
        if (-not [string]::IsNullOrWhiteSpace($extra)) { $args += $extra }
    }
    if ($Url) { $args += $Url }

    $start = @{
        FilePath         = $Exe
        WorkingDirectory = (Split-Path -Parent $Exe)
        PassThru         = $true
        WindowStyle      = 'Normal'
    }
    if ($args.Count -gt 0) { $start.ArgumentList = $args }
    if ($LogPath) {
        $start.RedirectStandardError = $true
        $start.RedirectStandardOutput = $true
        $start.NoNewWindow = $false
    }
    return Start-Process @start
}

function Invoke-QaCapture {
    param(
        [long]$Hwnd,
        [string]$OutPath
    )
    $cap = Join-Path $PSScriptRoot 'capture-window.ps1'
    & $cap -Hwnd $Hwnd -OutPath $OutPath
    return $LASTEXITCODE
}

function Get-QaWebKitMode {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [int]$ProcessId = 0
    )
    $dir = Split-Path -Parent $Exe
    $webkitDll = Join-Path $dir 'WebKit2.dll'
    $hasWebKitDll = Test-Path -LiteralPath $webkitDll
    $mappedWebKit = $false
    $mappedEngine = $false
    if ($ProcessId -gt 0) {
        try {
            $mods = @((Get-Process -Id $ProcessId -ErrorAction Stop).Modules | ForEach-Object { $_.ModuleName })
            $mappedWebKit = $mods -contains 'WebKit2.dll'
            $mappedEngine = $mods -contains 'gork_engine_wk.dll'
        }
        catch { }
    }
    $marker = Join-Path $dir 'OPS_BOOTSTRAP.txt'
    $markerWebKit = $false
    if (Test-Path -LiteralPath $marker) {
        $markerText = Get-Content -Raw -LiteralPath $marker
        if ($markerText -match 'webkit_present=True') { $markerWebKit = $true }
    }
    $mode = if ($hasWebKitDll -or $mappedWebKit -or $markerWebKit) { 'real' } else { 'stub' }
    return [pscustomobject]@{
        mode           = $mode
        webkit2_dll    = $hasWebKitDll
        mapped_webkit2 = $mappedWebKit
        mapped_engine  = $mappedEngine
        marker_webkit  = $markerWebKit
        package_dir    = $dir
    }
}

function Get-QaWindowTitle {
    param([long]$Hwnd)
    if (-not ('GorkQaWin' -as [type])) { return '' }
    $sb = New-Object System.Text.StringBuilder 512
    [void][GorkQaWin]::GetWindowText([IntPtr]$Hwnd, $sb, $sb.Capacity)
    return $sb.ToString()
}

function Find-QaWindowByClass {
    param(
        [Parameter(Mandatory = $true)][string]$ClassName,
        [int]$ProcessId = 0,
        [int]$TimeoutSec = 8
    )
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId $ProcessId -TimeoutSec 1)
    }
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        # FindWindow($class, $null) marshals as an empty title in PowerShell, so
        # enumerate top-level windows and match the Win32 class name instead.
        $script:foundClassHwnd = [IntPtr]::Zero
        $targetPid = [uint32]$ProcessId
        $wantedClass = $ClassName
        $callback = [GorkQaWin+EnumProc]{
            param([IntPtr]$hWnd, [IntPtr]$lParam)
            $sb = New-Object System.Text.StringBuilder 256
            [void][GorkQaWin]::GetClassName($hWnd, $sb, $sb.Capacity)
            if ($sb.ToString() -eq $wantedClass) {
                if ($targetPid -le 0) {
                    $script:foundClassHwnd = $hWnd
                    return $false
                }
                $pidOut = [uint32]0
                [void][GorkQaWin]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
                if ($pidOut -eq $targetPid) {
                    $script:foundClassHwnd = $hWnd
                    return $false
                }
            }
            return $true
        }
        [void][GorkQaWin]::EnumWindows($callback, [IntPtr]::Zero)
        if ($script:foundClassHwnd -ne [IntPtr]::Zero) {
            return [int64]$script:foundClassHwnd
        }
        Start-Sleep -Milliseconds 150
    }
    return 0
}

function Get-QaUiaHwnd {
    param($Element)
    if (-not $Element) { return 0 }
    try {
        $handle = [int64]$Element.Current.NativeWindowHandle
        if ($handle -gt 0) { return $handle }
    }
    catch { }
    return 0
}

function Find-QaUiaElement {
    param(
        [long]$Hwnd = 0,
        [Parameter(Mandatory = $true)][string]$AutomationId,
        [int]$TimeoutSec = 5
    )
    try {
        Add-Type -AssemblyName UIAutomationClient -ErrorAction Stop
        Add-Type -AssemblyName UIAutomationTypes -ErrorAction Stop
    }
    catch {
        return $null
    }
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    $condition = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty,
        $AutomationId
    )
    while ((Get-Date) -lt $deadline) {
        $root = [System.Windows.Automation.AutomationElement]::RootElement
        if ($Hwnd -gt 0) {
            try {
                $root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Hwnd)
            }
            catch { }
        }
        if ($root) {
            $found = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
            if (-not $found -and $Hwnd -gt 0) {
                $found = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst(
                    [System.Windows.Automation.TreeScope]::Descendants, $condition)
            }
            if ($found) { return $found }
        }
        Start-Sleep -Milliseconds 150
    }
    return $null
}

function Invoke-QaFocusWindow {
    param([long]$Hwnd)
    if ($Hwnd -le 0) { return }
    [void][GorkQaWin]::ShowWindow([IntPtr]$Hwnd, [GorkQaWin]::SW_RESTORE)
    [void][GorkQaWin]::SetForegroundWindow([IntPtr]$Hwnd)
    Start-Sleep -Milliseconds 150
}

function Send-QaCtrlShiftF {
    param([long]$Hwnd)
    Invoke-QaFocusWindow -Hwnd $Hwnd
    [GorkQaWin]::SendCtrlShiftF()
}

function Set-QaControlText {
    param(
        [long]$ParentHwnd,
        [int]$ControlId,
        [string]$Text
    )
    $child = [GorkQaWin]::GetDlgItem([IntPtr]$ParentHwnd, $ControlId)
    if ($child -eq [IntPtr]::Zero) { return $false }
    return [GorkQaWin]::SetWindowText($child, $Text)
}

function Invoke-QaClickControl {
    param(
        [long]$ParentHwnd,
        [int]$ControlId
    )
    $child = [GorkQaWin]::GetDlgItem([IntPtr]$ParentHwnd, $ControlId)
    if ($child -eq [IntPtr]::Zero) { return $false }
    # PostMessage so the click handler can POST without deadlocking the harness
    # HttpListener, which is pumped on this same thread.
    [void][GorkQaWin]::PostMessage($child, [GorkQaWin]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    return $true
}

function Test-QaWindowResponding {
    param([long]$Hwnd, [int]$TimeoutMs = 3000)
    if ($Hwnd -le 0) { return $false }
    $result = [IntPtr]::Zero
    $ok = [GorkQaWin]::SendMessageTimeout(
        [IntPtr]$Hwnd,
        [GorkQaWin]::WM_NULL,
        [IntPtr]::Zero,
        [IntPtr]::Zero,
        0x0002,
        [uint32]$TimeoutMs,
        [ref]$result
    )
    return ($ok -ne [IntPtr]::Zero)
}

function Test-QaFeedbackPayload {
    param(
        [Parameter(Mandatory = $true)]$Request,
        [string]$ExpectedReportType = 'feedback'
    )
    $errors = [System.Collections.Generic.List[string]]::new()
    $headers = $Request.headers
    $auth = ''
    if ($headers) {
        foreach ($key in @($headers.Keys)) {
            if ([string]$key -match '^(Authorization)$') { $auth = [string]$headers[$key] }
        }
        if (-not $auth -and $headers['Authorization']) { $auth = [string]$headers['Authorization'] }
    }
    $payload = $null
    try {
        $payload = $Request.body | ConvertFrom-Json
    }
    catch {
        $errors.Add('body is not JSON') | Out-Null
    }
    if ($payload) {
        if ([int]$payload.schema_version -ne 1) {
            $errors.Add("schema_version=$($payload.schema_version)") | Out-Null
        }
        if ($ExpectedReportType -and [string]$payload.report_type -ne $ExpectedReportType) {
            $errors.Add("report_type=$($payload.report_type)") | Out-Null
        }
        $blob = [string]$Request.body
        foreach ($secret in @('hunter2', 'sid=secret', 'Bearer abc', 'password=hunter2')) {
            if ($blob -like "*$secret*") {
                $errors.Add("unredacted secret '$secret'") | Out-Null
            }
        }
        if ($payload.active_url) {
            $errors.Add('active_url present without opt-in') | Out-Null
        }
    }
    $bearerOk = $auth -match '^Bearer\s+\S+'
    return [pscustomobject]@{
        ok            = ($errors.Count -eq 0)
        errors        = @($errors.ToArray())
        authorization = $auth
        bearer_ok     = [bool]$bearerOk
        payload       = $payload
    }
}

function Get-QaFixtureEvidence {
    param(
        [Parameter(Mandatory = $true)][string]$LogPath,
        [string]$ResultPath = ''
    )
    $requests = @()
    if (Test-Path -LiteralPath $LogPath) {
        $requests = @(Get-Content -LiteralPath $LogPath | Where-Object { $_ } | ForEach-Object {
                try { $_ | ConvertFrom-Json } catch { $null }
            } | Where-Object { $_ })
    }
    $pageHits = @($requests | Where-Object { $_.path -in @('/', '/smoke.html') -and $_.method -eq 'GET' })
    $resultHits = @($requests | Where-Object { $_.path -eq '/__result' })
    $resultPayload = $null
    if ($ResultPath -and (Test-Path -LiteralPath $ResultPath)) {
        try { $resultPayload = Get-Content -Raw -LiteralPath $ResultPath | ConvertFrom-Json } catch { }
    }
    return [pscustomobject]@{
        request_count = $requests.Count
        page_gets     = $pageHits.Count
        result_posts  = $resultHits.Count
        result        = $resultPayload
        loaded        = ($pageHits.Count -gt 0 -and $resultHits.Count -gt 0)
    }
}

function Test-QaLoopbackAddress {
    param([string]$Address)
    if ([string]::IsNullOrWhiteSpace($Address)) { return $true }
    return $Address -in @('0.0.0.0', '127.0.0.1', '::', '::1', '*')
}

function Get-QaProcessNetworkSnapshot {
    param([int[]]$Pids)
    $rows = @()
    try {
        $tcp = @(Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $Pids -contains $_.OwningProcess })
        foreach ($c in $tcp) {
            $rows += @{
                proto  = 'tcp'
                pid    = $c.OwningProcess
                local  = "$($c.LocalAddress):$($c.LocalPort)"
                remote = "$($c.RemoteAddress):$($c.RemotePort)"
                state  = "$($c.State)"
            }
        }
    }
    catch { }
    try {
        $udp = @(Get-NetUDPEndpoint -ErrorAction SilentlyContinue | Where-Object { $Pids -contains $_.OwningProcess })
        foreach ($u in $udp) {
            $rows += @{
                proto  = 'udp'
                pid    = $u.OwningProcess
                local  = "$($u.LocalAddress):$($u.LocalPort)"
                remote = ''
                state  = 'Bound'
            }
        }
    }
    catch { }
    return @($rows)
}

function Get-QaPktmonFindings {
    param(
        [Parameter(Mandatory = $true)][string]$TextPath,
        [int[]]$Pids = @()
    )
    $findings = @{
        parsed            = $false
        line_count        = 0
        udp_lines         = 0
        dns_lines         = 0
        pid_mentions      = 0
        outbound_samples  = @()
        dns_samples       = @()
        process_attributed = @()
    }
    if (-not (Test-Path -LiteralPath $TextPath)) {
        return [pscustomobject]$findings
    }
    $lines = @(Get-Content -LiteralPath $TextPath -ErrorAction SilentlyContinue)
    $findings.line_count = $lines.Count
    $findings.parsed = $true
    $pidNeedles = @($Pids | ForEach-Object { "$_" })
    foreach ($line in $lines) {
        $isUdp = $line -match '\bUDP\b'
        $isDns = $isUdp -and ($line -match '[\.\:]53\b' -or $line -match '\bDNS\b')
        if ($isUdp) { $findings.udp_lines++ }
        if ($isDns) {
            $findings.dns_lines++
            if ($findings.dns_samples.Count -lt 20) { $findings.dns_samples += $line.Trim() }
        }
        $mentionsPid = $false
        foreach ($needle in $pidNeedles) {
            if ($needle -and $line -match ("\b" + [regex]::Escape($needle) + "\b")) {
                $mentionsPid = $true
                break
            }
        }
        if ($mentionsPid) { $findings.pid_mentions++ }
        $remote = $null
        if ($line -match '(?<src>\d{1,3}(?:\.\d{1,3}){3})\.(?<sport>\d+)\s*>\s*(?<dst>\d{1,3}(?:\.\d{1,3}){3})\.(?<dport>\d+)') {
            $dst = $Matches['dst']
            if (-not (Test-QaLoopbackAddress $dst) -and $dst -notmatch '^(10\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[0-1])\.|169\.254\.)') {
                $remote = "$dst`:$($Matches['dport'])"
            }
            elseif (-not (Test-QaLoopbackAddress $dst) -and ($Matches['dport'] -eq '53' -or $isDns)) {
                $remote = "$dst`:$($Matches['dport'])"
            }
        }
        if ($remote) {
            if ($findings.outbound_samples.Count -lt 40) { $findings.outbound_samples += $line.Trim() }
            if ($mentionsPid -and $findings.process_attributed.Count -lt 40) {
                $findings.process_attributed += $line.Trim()
            }
        }
    }
    return [pscustomobject]$findings
}

function Complete-QaJob {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Summary,
        [Parameter(Mandatory = $true)][string]$ArtifactRoot,
        [Parameter(Mandatory = $true)][int]$ExitCode
    )
    $Summary.exit_code = $ExitCode
    $Summary.finished_at = Get-QaNow
    Write-GorkQaSummary -ArtifactRoot $ArtifactRoot -Summary $Summary
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message "job $($Summary.job) exit $ExitCode"
    exit $ExitCode
}

function Invoke-QaBootstrapSkip {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Summary,
        [Parameter(Mandatory = $true)][string]$ArtifactRoot,
        [Parameter(Mandatory = $true)][string]$Reason
    )
    Write-GorkHarnessLog -ArtifactRoot $ArtifactRoot -Message $Reason
    Add-QaCase -Summary $Summary -Id 'BOOTSTRAP' -Status 'skipped' -Evidence @('OPS_BOOTSTRAP.txt')
    Write-QaRamMetrics -ArtifactRoot $ArtifactRoot -Summary $Summary
    Write-GorkStepSummary @"
## $($Summary.job): skipped

$Reason

QA harness plumbing is in place. Cases will run once ``gork-browser.exe`` is present in ``gork-browser-win-x64``.
"@
    Complete-QaJob -Summary $Summary -ArtifactRoot $ArtifactRoot -ExitCode 0
}
