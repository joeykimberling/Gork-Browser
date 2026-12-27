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
            cold_idle_15s_shell_pws_mib = $null
            cold_idle_15s_tree_pws_mib  = $null
            cold_idle_60s_shell_pws_mib = $null
            cold_idle_60s_tree_pws_mib  = $null
            single_tab_tree_pws_mib     = $null
            single_tab_shell_pws_mib    = $null
            single_tab_tree_ws_mib      = $null
            single_tab_tree_private_bytes_mib = $null
            multi_tab_5_tree_pws_mib    = $null
            multi_tab_5_shell_pws_mib   = $null
            multi_tab_5_tree_ws_mib     = $null
            multi_tab_5_tree_private_bytes_mib = $null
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

function Get-QaPrivateWorkingSetBytesByPid {
    # Query Win32_PerfRawData_PerfProc_Process once per sample so every PID in
    # the tree sees the same WorkingSetPrivate snapshot (Task Manager Memory).
    $map = @{}
    try {
        $perfRows = @(Get-CimInstance -ClassName Win32_PerfRawData_PerfProc_Process -ErrorAction Stop)
        foreach ($row in $perfRows) {
            if ($null -eq $row) { continue }
            $procId = 0
            try { $procId = [int]$row.IDProcess } catch { continue }
            if ($procId -le 0) { continue }
            if ($null -eq $row.WorkingSetPrivate) { continue }
            $map[$procId] = [uint64]$row.WorkingSetPrivate
        }
    }
    catch {
        # Leave the map empty so callers fall back to WorkingSet64.
    }
    return ,$map
}

function Get-QaProcessSample {
    param([int[]]$Pids)
    $rows = @()
    $pwsByPid = Get-QaPrivateWorkingSetBytesByPid
    foreach ($procId in $Pids) {
        $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
        if (-not $p) { continue }
        $wsBytes = [uint64]$p.WorkingSet64
        $privBytes = [uint64]$p.PrivateMemorySize64
        $ws = [math]::Round(($wsBytes / 1MB), 3)
        $priv = [math]::Round(($privBytes / 1MB), 3)
        $peak = [math]::Round(($p.PeakWorkingSet64 / 1MB), 3)
        $lookupId = [int]$p.Id
        $pwsSource = 'WorkingSet64_fallback'
        $pwsBytes = $wsBytes
        if ($pwsByPid.ContainsKey($lookupId)) {
            $pwsBytes = [uint64]$pwsByPid[$lookupId]
            $pwsSource = 'WorkingSetPrivate'
        }
        $pws = [math]::Round(($pwsBytes / 1MB), 3)
        $role = 'other'
        if ($p.ProcessName -eq 'gork-browser') { $role = 'shell' }
        elseif ($p.ProcessName -like 'WebKit*') { $role = 'webkit_children' }
        $rows += @{
            pid                      = $p.Id
            name                     = "$($p.ProcessName).exe"
            role                     = $role
            private_working_set_mib  = $pws
            working_set_mib          = $ws
            private_bytes_mib        = $priv
            peak_working_set_mib     = $peak
            pws_source               = $pwsSource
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

function Get-QaRamRoleTotals {
    param([object[]]$Rows)
    $sample = @($Rows)
    $shellRows = @($sample | Where-Object { $_.role -eq 'shell' })
    $webkitRows = @($sample | Where-Object { $_.role -eq 'webkit_children' })
    $otherRows = @($sample | Where-Object { $_.role -eq 'other' })
    $roles = @{
        shell           = $shellRows
        webkit_children = $webkitRows
        other           = $otherRows
        tree_total      = $sample
    }
    $totals = @{}
    foreach ($roleName in @('shell', 'webkit_children', 'other', 'tree_total')) {
        $roleRows = @($roles[$roleName])
        $totals[$roleName] = @{
            private_working_set_mib = (Get-QaMetricSum -Rows $roleRows -Property private_working_set_mib)
            working_set_mib         = (Get-QaMetricSum -Rows $roleRows -Property working_set_mib)
            private_bytes_mib       = (Get-QaMetricSum -Rows $roleRows -Property private_bytes_mib)
        }
    }
    return $totals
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
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr hWndParent, EnumProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr hwnd);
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
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, string lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, System.Text.StringBuilder lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SetWindowText(IntPtr hWnd, string lpString);
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, System.Text.StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, System.Text.StringBuilder lpClassName, int nMaxCount);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextLength(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
    public const uint WM_CLOSE = 0x0010;
    public const uint WM_NULL = 0x0000;
    public const uint WM_SETTEXT = 0x000C;
    public const uint WM_GETTEXT = 0x000D;
    public const uint WM_GETTEXTLENGTH = 0x000E;
    public const uint WM_COMMAND = 0x0111;
    public const uint WM_KEYDOWN = 0x0100;
    public const uint BM_CLICK = 0x00F5;
    public const int BN_CLICKED = 0;
    public const int SW_RESTORE = 9;
    public const uint KEYEVENTF_KEYUP = 0x0002;
    public const byte VK_SHIFT = 0x10;
    public const byte VK_CONTROL = 0x11;
    public const byte VK_RETURN = 0x0D;
    public const byte VK_F = 0x46;
    public const byte VK_T = 0x54;
    public static void SendCtrlShiftF() {
        keybd_event(VK_CONTROL, 0, 0, UIntPtr.Zero);
        keybd_event(VK_SHIFT, 0, 0, UIntPtr.Zero);
        keybd_event(VK_F, 0, 0, UIntPtr.Zero);
        keybd_event(VK_F, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
        keybd_event(VK_SHIFT, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
        keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
    }
    public static void SendCtrlT() {
        keybd_event(VK_CONTROL, 0, 0, UIntPtr.Zero);
        keybd_event(VK_T, 0, 0, UIntPtr.Zero);
        keybd_event(VK_T, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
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
        $start.RedirectStandardError = "$LogPath.stderr.txt"
        $start.RedirectStandardOutput = "$LogPath.stdout.txt"
        $start.NoNewWindow = $false
    }
    $started = Start-Process @start
    # Cache the process handle immediately so later HasExited/ExitCode reads stay reliable.
    try { $null = $started.Handle } catch { }
    return $started
}

function Test-QaBrowserAlive {
    param($Process)
    if (-not $Process) { return $false }
    $procId = 0
    try { $procId = [int]$Process.Id } catch { return $false }
    if ($procId -le 0) { return $false }
    $live = Get-Process -Id $procId -ErrorAction SilentlyContinue
    return [bool]$live
}

function Get-QaBrowserExitCode {
    param($Process)
    if (-not $Process) { return $null }
    try {
        $Process.Refresh()
        if ($Process.HasExited) { return [int]$Process.ExitCode }
    }
    catch { }
    if (-not (Test-QaBrowserAlive -Process $Process)) {
        try { return [int]$Process.ExitCode } catch { return $null }
    }
    return $null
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

function Send-QaCtrlT {
    param([long]$Hwnd)
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    Invoke-QaFocusWindow -Hwnd $Hwnd
    [GorkQaWin]::SendCtrlT()
}

function Send-QaEnter {
    param([long]$Hwnd)
    if ($Hwnd -le 0) { return }
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    Invoke-QaFocusWindow -Hwnd $Hwnd
    # The shell navigates from the omnibar on WM_KEYDOWN VK_RETURN.
    [void][GorkQaWin]::PostMessage([IntPtr]$Hwnd, [GorkQaWin]::WM_KEYDOWN, [IntPtr][GorkQaWin]::VK_RETURN, [IntPtr]::Zero)
}

function Navigate-QaActiveTab {
    param(
        [long]$Hwnd,
        [Parameter(Mandatory = $true)][string]$Url
    )
    if ($Hwnd -le 0) { return $false }
    if (-not (Set-QaControlText -ParentHwnd $Hwnd -ControlId 1001 -Text $Url)) {
        return $false
    }
    Send-QaEnter -Hwnd $Hwnd
    Start-Sleep -Milliseconds 250
    return $true
}

function Open-QaNewTab {
    param([long]$Hwnd)
    if ($Hwnd -le 0) { return $false }
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    # NEW_TAB_BUTTON is Win32 control id 1004; WM_COMMAND LOWORD is the id.
    $opened = $false
    try {
        $opened = [bool](Invoke-QaClickControl -ParentHwnd $Hwnd -ControlId 1004)
    }
    catch {
        $opened = $false
    }
    if (-not $opened) {
        try {
            Send-QaCtrlT -Hwnd $Hwnd
            $opened = $true
        }
        catch {
            return $false
        }
    }
    Start-Sleep -Milliseconds 350
    return $opened
}

function Set-QaControlText {
    param(
        [long]$ParentHwnd,
        [int]$ControlId,
        [string]$Text
    )
    $child = [GorkQaWin]::GetDlgItem([IntPtr]$ParentHwnd, $ControlId)
    if ($child -eq [IntPtr]::Zero) { return $false }
    # SetWindowText cannot change an EDIT buffer in another process; WM_SETTEXT can.
    $set = [GorkQaWin]::SendMessage($child, [GorkQaWin]::WM_SETTEXT, [IntPtr]::Zero, $Text)
    if ($set -eq [IntPtr]::Zero) { return $false }
    $actual = Get-QaControlText -ParentHwnd $ParentHwnd -ControlId $ControlId
    if ($null -eq $actual) { return $false }
    $normActual = ([string]$actual) -replace "`r`n", "`n"
    $normExpected = ([string]$Text) -replace "`r`n", "`n"
    return ($normActual -eq $normExpected)
}

function Get-QaControlText {
    param(
        [long]$ParentHwnd,
        [int]$ControlId
    )
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    $child = [GorkQaWin]::GetDlgItem([IntPtr]$ParentHwnd, $ControlId)
    if ($child -eq [IntPtr]::Zero) { return $null }
    return (Get-QaHwndText -Hwnd $child)
}

function Get-QaHwndText {
    param([IntPtr]$Hwnd)
    if ($Hwnd -eq [IntPtr]::Zero) { return $null }
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    # GetWindowText cannot read an EDIT buffer in another process; WM_GETTEXT can.
    $len = [int][GorkQaWin]::SendMessage($Hwnd, [GorkQaWin]::WM_GETTEXTLENGTH, [IntPtr]::Zero, [IntPtr]::Zero)
    $cap = [Math]::Max(1, $len + 1)
    $sb = New-Object System.Text.StringBuilder $cap
    [void][GorkQaWin]::SendMessage($Hwnd, [GorkQaWin]::WM_GETTEXT, [IntPtr]$cap, $sb)
    return $sb.ToString()
}

function Set-QaFeedbackToken {
    param(
        [Parameter(Mandatory = $true)][string]$UserDataDir,
        [Parameter(Mandatory = $true)][string]$Token
    )
    # The shell has no CLI/env flag for the webhook bearer token. It loads
    # Windows Credential Manager target GorkBrowser/feedback_webhook_token
    # first, then falls back to <user-data-dir>/feedback_webhook_token.local.
    # cmdkey /pass stores a UTF-16LE blob; credentials.rs decodes that blob as
    # UTF-8, which embeds NULs and makes WinHttpSendRequest fail. Delete any
    # stale CredMan entry so load_token() reads the UTF-8 file instead.
    New-Item -ItemType Directory -Force -Path $UserDataDir | Out-Null
    $secretPath = Join-Path $UserDataDir 'feedback_webhook_token.local'
    [IO.File]::WriteAllText($secretPath, $Token, [Text.UTF8Encoding]::new($false))
    $cmdkey = Get-Command cmdkey.exe -ErrorAction SilentlyContinue
    if ($cmdkey) {
        & cmdkey.exe /delete:GorkBrowser/feedback_webhook_token 2>$null | Out-Null
    }
}

function Test-QaScreenshot {
    param(
        [Parameter(Mandatory = $true)][string]$Directory,
        [Parameter(Mandatory = $true)][string]$NamePrefix
    )
    $errors = [System.Collections.Generic.List[string]]::new()
    $files = @()
    if (Test-Path -LiteralPath $Directory) {
        $files = @(Get-ChildItem -LiteralPath $Directory -Filter ($NamePrefix + '*.png') -File -ErrorAction SilentlyContinue)
    }
    if ($files.Count -eq 0) {
        $errors.Add("no PNG matching $NamePrefix*.png in $Directory") | Out-Null
        return [pscustomobject]@{ ok = $false; errors = @($errors.ToArray()); path = $null; width = 0; height = 0; uniform = $true }
    }
    $file = $files | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    if ($bytes.Length -lt 24) {
        $errors.Add("PNG too small: $($bytes.Length) bytes") | Out-Null
    }
    $pngMagic = [byte[]](0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A)
    $headerOk = $bytes.Length -ge 8
    if ($headerOk) {
        for ($i = 0; $i -lt 8; $i++) {
            if ($bytes[$i] -ne $pngMagic[$i]) { $headerOk = $false; break }
        }
    }
    if (-not $headerOk) {
        $errors.Add('missing PNG header') | Out-Null
    }
    $width = 0
    $height = 0
    $uniform = $true
    try {
        Add-Type -AssemblyName System.Drawing -ErrorAction Stop
        $bmp = [System.Drawing.Bitmap]::FromFile($file.FullName)
        try {
            $width = $bmp.Width
            $height = $bmp.Height
            if ($width -le 0 -or $height -le 0) {
                $errors.Add("non-positive dimensions ${width}x${height}") | Out-Null
            }
            else {
                $stepX = [Math]::Max(1, [int]($width / 64))
                $stepY = [Math]::Max(1, [int]($height / 64))
                $counts = @{}
                $total = 0
                for ($y = 0; $y -lt $height; $y += $stepY) {
                    for ($x = 0; $x -lt $width; $x += $stepX) {
                        $c = $bmp.GetPixel($x, $y)
                        $key = '{0:X2}{1:X2}{2:X2}' -f $c.R, $c.G, $c.B
                        if ($counts.ContainsKey($key)) { $counts[$key]++ } else { $counts[$key] = 1 }
                        $total++
                    }
                }
                if ($total -gt 0) {
                    $max = ($counts.Values | Measure-Object -Maximum).Maximum
                    $ratio = [double]$max / [double]$total
                    $uniform = ($ratio -ge 0.99)
                }
            }
        }
        finally {
            $bmp.Dispose()
        }
    }
    catch {
        $errors.Add("unable to decode PNG: $($_.Exception.Message)") | Out-Null
    }
    if ($uniform) {
        $errors.Add('uniform=True') | Out-Null
    }
    return [pscustomobject]@{
        ok      = ($errors.Count -eq 0)
        errors  = @($errors.ToArray())
        path    = $file.FullName
        width   = $width
        height  = $height
        uniform = $uniform
        bytes   = $bytes.Length
    }
}

function Test-QaWindowExists {
    param([long]$Hwnd)
    if ($Hwnd -le 0) { return $false }
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    return [GorkQaWin]::IsWindow([IntPtr]$Hwnd)
}

function Invoke-QaClickControl {
    param(
        [long]$ParentHwnd,
        [int]$ControlId
    )
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    $child = [GorkQaWin]::GetDlgItem([IntPtr]$ParentHwnd, $ControlId)
    if ($child -eq [IntPtr]::Zero) { return $false }
    # feedback_ui.rs / crash_ui.rs dispatch WM_COMMAND by LOWORD(wParam) only.
    # PostMessage so send() can WinHttp POST while this harness pumps the mock listener.
    Invoke-QaFocusWindow -Hwnd $ParentHwnd
    $wparam = [IntPtr](($ControlId -band 0xFFFF) -bor (([GorkQaWin]::BN_CLICKED -band 0xFFFF) -shl 16))
    return [GorkQaWin]::PostMessage([IntPtr]$ParentHwnd, [GorkQaWin]::WM_COMMAND, $wparam, $child)
}

function Get-QaChildDump {
    param([long]$ParentHwnd)
    if ($ParentHwnd -le 0) { return @() }
    if (-not ('GorkQaWin' -as [type])) {
        [void](Find-QaMainWindow -ProcessId 0 -TimeoutSec 1)
    }
    $script:qaChildDump = New-Object System.Collections.Generic.List[object]
    $callback = [GorkQaWin+EnumProc]{
        param([IntPtr]$hWnd, [IntPtr]$lParam)
        $id = [GorkQaWin]::GetDlgCtrlID($hWnd)
        $cls = New-Object System.Text.StringBuilder 128
        [void][GorkQaWin]::GetClassName($hWnd, $cls, $cls.Capacity)
        $len = [int][GorkQaWin]::SendMessage($hWnd, [GorkQaWin]::WM_GETTEXTLENGTH, [IntPtr]::Zero, [IntPtr]::Zero)
        $cap = [Math]::Max(1, $len + 1)
        $sb = New-Object System.Text.StringBuilder $cap
        [void][GorkQaWin]::SendMessage($hWnd, [GorkQaWin]::WM_GETTEXT, [IntPtr]$cap, $sb)
        $text = $sb.ToString()
        if ($text.Length -gt 120) { $text = $text.Substring(0, 120) }
        $script:qaChildDump.Add(@{
                id    = $id
                class = $cls.ToString()
                text  = $text
                hwnd  = [int64]$hWnd
            }) | Out-Null
        return $true
    }
    [void][GorkQaWin]::EnumChildWindows([IntPtr]$ParentHwnd, $callback, [IntPtr]::Zero)
    return @($script:qaChildDump.ToArray())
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
        [string]$ExpectedReportType = 'feedback',
        [string]$ExpectedToken = '',
        [string]$ExpectedSummary = '',
        [string]$ExpectedDetails = ''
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
        if ($ExpectedSummary -and [string]$payload.summary -ne $ExpectedSummary) {
            $errors.Add("summary mismatch") | Out-Null
        }
        if ($ExpectedDetails -and [string]$payload.details -ne $ExpectedDetails) {
            $errors.Add("details mismatch") | Out-Null
        }
        if ($ExpectedReportType -eq 'feedback') {
            if ([string]$payload.summary -notmatch '\[redacted\]') {
                $errors.Add('feedback summary missing redaction markers') | Out-Null
            }
            if ([string]$payload.details -notmatch 'password=\[redacted\]') {
                $errors.Add('feedback details missing password redaction') | Out-Null
            }
            if ([string]$payload.details -notmatch 'Authorization: \[redacted\]') {
                $errors.Add('feedback details missing Authorization redaction') | Out-Null
            }
        }
        if ($ExpectedReportType -eq 'crash') {
            if ([string]::IsNullOrWhiteSpace([string]$payload.crash_timestamp)) {
                $errors.Add('crash_timestamp missing') | Out-Null
            }
            if ([string]::IsNullOrWhiteSpace([string]$payload.faulting_module)) {
                $errors.Add('faulting_module missing') | Out-Null
            }
            if ($null -eq $payload.stack_summary) {
                $errors.Add('stack_summary missing') | Out-Null
            }
            if ([string]$payload.summary -ne 'Gork Browser closed unexpectedly.') {
                $errors.Add("crash summary=$($payload.summary)") | Out-Null
            }
        }
    }
    $bearerOk = $auth -match '^Bearer\s+\S+'
    if ($ExpectedToken) {
        $expectedAuth = "Bearer $ExpectedToken"
        if ($auth -ne $expectedAuth) {
            $errors.Add('Authorization Bearer token mismatch') | Out-Null
            $bearerOk = $false
        }
    }
    elseif (-not $bearerOk) {
        $errors.Add('Authorization Bearer header missing') | Out-Null
    }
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
                proto          = 'tcp'
                pid            = $c.OwningProcess
                local          = "$($c.LocalAddress):$($c.LocalPort)"
                remote         = "$($c.RemoteAddress):$($c.RemotePort)"
                local_address  = [string]$c.LocalAddress
                local_port     = [int]$c.LocalPort
                remote_address = [string]$c.RemoteAddress
                remote_port    = [int]$c.RemotePort
                state          = "$($c.State)"
            }
        }
    }
    catch { }
    try {
        $udp = @(Get-NetUDPEndpoint -ErrorAction SilentlyContinue | Where-Object { $Pids -contains $_.OwningProcess })
        foreach ($u in $udp) {
            $rows += @{
                proto          = 'udp'
                pid            = $u.OwningProcess
                local          = "$($u.LocalAddress):$($u.LocalPort)"
                remote         = ''
                local_address  = [string]$u.LocalAddress
                local_port     = [int]$u.LocalPort
                remote_address = ''
                remote_port    = 0
                state          = 'Bound'
            }
        }
    }
    catch { }
    return @($rows)
}

function Get-QaRowValue {
    param($Row, [string]$Name)
    if ($null -eq $Row -or [string]::IsNullOrWhiteSpace($Name)) { return $null }
    if ($Row -is [System.Collections.IDictionary]) {
        if ($Row.Contains($Name)) { return $Row[$Name] }
        return $null
    }
    $prop = $Row.PSObject.Properties[$Name]
    if ($prop) { return $prop.Value }
    return $null
}

function Test-QaLocalEndpointMatch {
    param(
        [string]$Address,
        [int]$Port,
        [object[]]$Endpoints
    )
    foreach ($ep in @($Endpoints)) {
        $localPort = 0
        $localPortValue = Get-QaRowValue -Row $ep -Name 'local_port'
        $localValue = Get-QaRowValue -Row $ep -Name 'local'
        if ($null -ne $localPortValue -and "$localPortValue" -ne '') { $localPort = [int]$localPortValue }
        elseif ($localValue) { [void][int]::TryParse((([string]$localValue).Split(':')[-1]), [ref]$localPort) }
        if ($localPort -ne $Port) { continue }
        $localAddr = [string](Get-QaRowValue -Row $ep -Name 'local_address')
        if (-not $localAddr -and $localValue) {
            $localAddr = ([string]$localValue) -replace ':\d+$', ''
        }
        if ([string]::IsNullOrWhiteSpace($localAddr) -or $localAddr -in @('0.0.0.0', '::', '*') -or $localAddr -eq $Address) {
            return $true
        }
    }
    return $false
}

function Get-QaPktmonFindings {
    param(
        [Parameter(Mandatory = $true)][string]$TextPath,
        [int[]]$Pids = @(),
        [object[]]$Endpoints = @()
    )
    $findings = @{
        parsed                 = $false
        line_count             = 0
        udp_lines              = 0
        dns_lines              = 0
        pid_mentions           = 0
        outbound_samples       = @()
        dns_samples            = @()
        process_attributed     = @()
        attributed_dns         = @()
        attributed_nonloopback = @()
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
        $isTcp = $line -match '\bTCP\b'
        $isDnsHint = ($line -match '[\.\:]53\b' -or $line -match '\bDNS\b')
        if ($isUdp) { $findings.udp_lines++ }
        $mentionsPid = $false
        foreach ($needle in $pidNeedles) {
            if ($needle -and $line -match ("\b" + [regex]::Escape($needle) + "\b")) {
                $mentionsPid = $true
                break
            }
        }
        if ($mentionsPid) { $findings.pid_mentions++ }

        $src = $null
        $sport = 0
        $dst = $null
        $dport = 0
        if ($line -match '(?<src>\d{1,3}(?:\.\d{1,3}){3})\.(?<sport>\d+)\s*>\s*(?<dst>\d{1,3}(?:\.\d{1,3}){3})\.(?<dport>\d+)') {
            $src = $Matches['src']
            $sport = [int]$Matches['sport']
            $dst = $Matches['dst']
            $dport = [int]$Matches['dport']
        }
        $isDns = ($dport -eq 53 -or $sport -eq 53 -or (($isUdp -or $isTcp) -and $isDnsHint))
        if ($isDns) {
            $findings.dns_lines++
            if ($findings.dns_samples.Count -lt 20) { $findings.dns_samples += $line.Trim() }
        }
        if (-not $src) { continue }

        $srcOwned = Test-QaLocalEndpointMatch -Address $src -Port $sport -Endpoints $Endpoints
        $dstOwned = Test-QaLocalEndpointMatch -Address $dst -Port $dport -Endpoints $Endpoints
        $attributed = $srcOwned -or $dstOwned -or $mentionsPid
        $outboundNonLoopback = $srcOwned -and -not (Test-QaLoopbackAddress $dst)
        $dnsFromBrowser = $srcOwned -and ($dport -eq 53 -or $sport -eq 53 -or $isDns)

        if ($outboundNonLoopback -or $dnsFromBrowser) {
            if ($findings.outbound_samples.Count -lt 40) { $findings.outbound_samples += $line.Trim() }
        }
        if ($attributed -and ($outboundNonLoopback -or $dnsFromBrowser -or ($srcOwned -and $dport -eq 443 -and -not (Test-QaLoopbackAddress $dst)))) {
            if ($findings.process_attributed.Count -lt 40) { $findings.process_attributed += $line.Trim() }
        }
        if ($dnsFromBrowser -and $findings.attributed_dns.Count -lt 40) {
            $findings.attributed_dns += $line.Trim()
        }
        if ($outboundNonLoopback -and $findings.attributed_nonloopback.Count -lt 40) {
            $findings.attributed_nonloopback += $line.Trim()
        }
    }
    return [pscustomobject]$findings
}

function Test-QaNetworkRowViolation {
    param($Row)
    if (-not $Row) { return $false }
    $proto = [string](Get-QaRowValue -Row $Row -Name 'proto')
    $remoteHost = [string](Get-QaRowValue -Row $Row -Name 'remote_address')
    $remotePort = 0
    $remotePortValue = Get-QaRowValue -Row $Row -Name 'remote_port'
    $remoteValue = Get-QaRowValue -Row $Row -Name 'remote'
    if ($null -ne $remotePortValue -and "$remotePortValue" -ne '') { $remotePort = [int]$remotePortValue }
    if (-not $remoteHost -and $remoteValue) {
        $remoteHost = ([string]$remoteValue).Split(':')[0]
        [void][int]::TryParse((([string]$remoteValue).Split(':')[-1]), [ref]$remotePort)
    }
    if ($proto -eq 'tcp') {
        if ($remotePort -eq 53) { return $true }
        if ($remoteHost -and -not (Test-QaLoopbackAddress $remoteHost) -and $remotePort -ne 0) { return $true }
    }
    elseif ($proto -eq 'udp') {
        $localPort = 0
        $localPortValue = Get-QaRowValue -Row $Row -Name 'local_port'
        $localValue = Get-QaRowValue -Row $Row -Name 'local'
        if ($null -ne $localPortValue -and "$localPortValue" -ne '') { $localPort = [int]$localPortValue }
        elseif ($localValue) { [void][int]::TryParse((([string]$localValue).Split(':')[-1]), [ref]$localPort) }
        if ($localPort -eq 53) { return $true }
    }
    return $false
}

function Protect-QaAuthorizationText {
    param([AllowNull()][string]$Text)
    if ([string]::IsNullOrEmpty($Text)) { return $Text }
    $redacted = [regex]::Replace($Text, '(?i)(Bearer\s+)[^\s"\\]+', '${1}[REDACTED]')
    $redacted = [regex]::Replace($redacted, '(?i)("Authorization"\s*:\s*")[^"]+(")', '${1}Bearer [REDACTED]${2}')
    return $redacted
}

function Read-QaJsonFile {
    param([string]$Path)
    if (-not $Path -or -not (Test-Path -LiteralPath $Path)) { return $null }
    try {
        return (Get-Content -Raw -LiteralPath $Path)
    }
    catch {
        return $null
    }
}

function Write-QaAuditSummaries {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Summary,
        [Parameter(Mandatory = $true)][string]$ArtifactRoot
    )
    $files = @(
        @{ name = 'summary.json'; path = (Join-Path $ArtifactRoot 'summary.json'); redact = $false },
        @{ name = 'ram-metrics.json'; path = (Join-Path $ArtifactRoot 'ram-metrics.json'); redact = $false },
        @{ name = 'static-scan.json'; path = (Join-Path $ArtifactRoot 'network-audit\static-scan.json'); redact = $false },
        @{ name = 'requests.json'; path = (Join-Path $ArtifactRoot 'feedback-mock\requests.json'); redact = $true }
    )
    $md = New-Object System.Text.StringBuilder
    [void]$md.AppendLine("## $($Summary.job) QA summary")
    [void]$md.AppendLine("")
    [void]$md.AppendLine(('exit_code={0}' -f $Summary.exit_code))
    [void]$md.AppendLine("")
    foreach ($file in $files) {
        $raw = Read-QaJsonFile -Path $file.path
        if ($null -eq $raw) { continue }
        $text = $raw.Trim()
        if ([string]::IsNullOrWhiteSpace($text)) { $text = '[]' }
        if ($file.redact) { $text = Protect-QaAuthorizationText -Text $text }
        $compact = $text
        try {
            $parsed = $text | ConvertFrom-Json
            if ($null -eq $parsed) {
                $compact = '[]'
            }
            else {
                $compact = ($parsed | ConvertTo-Json -Compress -Depth 8)
                if ([string]::IsNullOrWhiteSpace([string]$compact)) { $compact = $text }
            }
            if ($file.redact) { $compact = Protect-QaAuthorizationText -Text $compact }
        }
        catch { }
        if ([string]::IsNullOrWhiteSpace([string]$compact)) { $compact = '[]' }
        Write-Host ("QA_JSON {0} {1}" -f $file.name, $compact)
        [void]$md.AppendLine(('### {0}' -f $file.name))
        [void]$md.AppendLine("")
        [void]$md.AppendLine('```json')
        [void]$md.AppendLine($compact)
        [void]$md.AppendLine('```')
        [void]$md.AppendLine("")
    }
    $markdown = $md.ToString()
    if ($env:GITHUB_STEP_SUMMARY) {
        Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value $markdown -Encoding utf8
    }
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
    Write-QaAuditSummaries -Summary $Summary -ArtifactRoot $ArtifactRoot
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
