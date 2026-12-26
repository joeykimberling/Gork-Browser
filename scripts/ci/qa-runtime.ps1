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
        [string[]]$Evidence = @()
    )
    $Summary.cases += @{
        id         = $Id
        status     = $Status
        duration_s = [math]::Round($DurationS, 3)
        evidence   = @($Evidence)
    }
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

# HttpListener has no Pending() method. Keep one outstanding BeginGetContext
# so QA loops can poll without blocking the browser under test.
$script:QaHttpAccept = $null

function Get-QaHttpContext {
    param(
        [Parameter(Mandatory = $true)]$Listener,
        [int]$WaitMs = 0
    )
    if (-not $Listener.IsListening) { return $null }
    if (-not $script:QaHttpAccept) {
        $callback = [System.AsyncCallback]$null
        $script:QaHttpAccept = $Listener.BeginGetContext($callback, $null)
    }
    if (-not $script:QaHttpAccept.AsyncWaitHandle.WaitOne($WaitMs)) {
        return $null
    }
    $ctx = $Listener.EndGetContext($script:QaHttpAccept)
    $script:QaHttpAccept = $null
    return $ctx
}

function Stop-QaHttpListener {
    param($Listener)
    if ($script:QaHttpAccept) {
        try { $Listener.Abort() } catch { }
        $script:QaHttpAccept = $null
    }
    elseif ($Listener -and $Listener.IsListening) {
        $Listener.Stop()
    }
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
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);
    public const uint WM_CLOSE = 0x0010;
    public const uint WM_NULL = 0x0000;
}
"@
    }
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $script:foundHwnd = [IntPtr]::Zero
        $targetPid = [uint32]$ProcessId
        $callback = [GorkQaWin+EnumProc]{
            param([IntPtr]$hWnd, [IntPtr]$lParam)
            $pidOut = [uint32]0
            [void][GorkQaWin]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
            if ($pidOut -eq $targetPid -and [GorkQaWin]::IsWindowVisible($hWnd)) {
                $script:foundHwnd = $hWnd
                return $false
            }
            return $true
        }
        [void][GorkQaWin]::EnumWindows($callback, [IntPtr]::Zero)
        if ($script:foundHwnd -ne [IntPtr]::Zero) {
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
        [string]$LogPath
    )
    $args = @()
    if ($UserDataDir) {
        New-Item -ItemType Directory -Force -Path $UserDataDir | Out-Null
        $args += "--user-data-dir=$UserDataDir"
    }
    $args += '--qa-mode'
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
