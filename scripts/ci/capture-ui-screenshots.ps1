#Requires -Version 5.1
<#
.SYNOPSIS
  Launch staged Gork Browser on Windows and capture real UI screenshots.

.NOTES
  Shortcuts and command IDs come from shell/src/app.rs:
    Ask Gork     Ctrl+Shift+A          ACCEL_ASK_GORK=2024   button 1032  class GorkAskGorkDropdown
    Settings     SETTINGS_BUTTON=1018  class GorkSettingsWindow (no accelerator)
    Split View   Ctrl+Alt+S            ACCEL_SPLIT=2018
    Passwords    Ctrl+Shift+P          ACCEL_PASSWORDS=2010  class GorkPasswordsDropdown
    New tab      Ctrl+T                ACCEL_NEW_TAB=2002    button 1004
    Dismiss      Esc
  Passwords rows require an HTTPS tab URL plus vault entries for that origin.
#>
[CmdletBinding()]
param(
    [string]$Exe = '',
    [string]$OutDir = '',
    [string]$PackageRoot = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Security

if (-not ('GorkUiShotNative' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class GorkUiShotNative {
    public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    public const uint PW_RENDERFULLCONTENT = 2;
    public const uint WM_CLOSE = 0x0010;
    public const uint WM_COMMAND = 0x0111;
    public const uint WM_KEYDOWN = 0x0100;
    public const uint WM_SETTEXT = 0x000C;
    public const uint WM_GETTEXT = 0x000D;
    public const uint WM_GETTEXTLENGTH = 0x000E;
    public const int SW_RESTORE = 9;
    public const int SW_SHOW = 5;
    public const uint KEYEVENTF_KEYUP = 0x0002;
    public const byte VK_SHIFT = 0x10;
    public const byte VK_CONTROL = 0x11;
    public const byte VK_MENU = 0x12;
    public const byte VK_ESCAPE = 0x1B;
    public const byte VK_RETURN = 0x0D;
    public const byte VK_A = 0x41;
    public const byte VK_P = 0x50;
    public const byte VK_S = 0x53;
    public const byte VK_T = 0x54;
    public const int SM_XVIRTUALSCREEN = 76;
    public const int SM_YVIRTUALSCREEN = 77;
    public const int SM_CXVIRTUALSCREEN = 78;
    public const int SM_CYVIRTUALSCREEN = 79;
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr hWnd, int X, int Y, int nWidth, int nHeight, bool bRepaint);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hDlg, int nIDDlgItem);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, string lParam);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int nIndex);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
}
"@
}

[void][GorkUiShotNative]::SetProcessDPIAware()

$script:HttpRunspace = $null
$script:HttpPowerShell = $null
$script:HttpHandle = $null
$script:BrowserProc = $null
$script:MainHwnd = [int64]0

function Get-RepoRoot {
    if ($env:GITHUB_WORKSPACE -and (Test-Path -LiteralPath $env:GITHUB_WORKSPACE)) {
        return (Resolve-Path -LiteralPath $env:GITHUB_WORKSPACE).Path
    }
    return (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
}

function Get-HwndClass {
    param([IntPtr]$Hwnd)
    $sb = New-Object System.Text.StringBuilder 256
    [void][GorkUiShotNative]::GetClassName($Hwnd, $sb, $sb.Capacity)
    return $sb.ToString()
}

function Get-HwndTitle {
    param([IntPtr]$Hwnd)
    $sb = New-Object System.Text.StringBuilder 512
    [void][GorkUiShotNative]::GetWindowText($Hwnd, $sb, $sb.Capacity)
    return $sb.ToString()
}

function Get-HwndRect {
    param([IntPtr]$Hwnd)
    $rect = New-Object GorkUiShotNative+RECT
    if (-not [GorkUiShotNative]::GetWindowRect($Hwnd, [ref]$rect)) {
        return $null
    }
    return $rect
}

function Find-ProcessMainWindow {
    param([int]$ProcessId, [int]$TimeoutSec = 30)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $script:foundHwnd = [IntPtr]::Zero
        $script:foundArea = 0
        $script:foundClass = ''
        $targetPid = [uint32]$ProcessId
        $callback = [GorkUiShotNative+EnumProc]{
            param([IntPtr]$hWnd, [IntPtr]$lParam)
            $pidOut = [uint32]0
            [void][GorkUiShotNative]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
            if ($pidOut -eq $targetPid -and [GorkUiShotNative]::IsWindowVisible($hWnd)) {
                $cls = New-Object System.Text.StringBuilder 256
                [void][GorkUiShotNative]::GetClassName($hWnd, $cls, $cls.Capacity)
                $rect = New-Object GorkUiShotNative+RECT
                if ([GorkUiShotNative]::GetWindowRect($hWnd, [ref]$rect)) {
                    $area = [Math]::Max(0, $rect.Right - $rect.Left) * [Math]::Max(0, $rect.Bottom - $rect.Top)
                    $isMain = ($cls.ToString() -eq 'GorkBrowserWindow')
                    if ($isMain -or ($script:foundClass -ne 'GorkBrowserWindow' -and $area -gt $script:foundArea)) {
                        $script:foundArea = $area
                        $script:foundHwnd = $hWnd
                        $script:foundClass = $cls.ToString()
                    }
                }
            }
            return $true
        }
        [void][GorkUiShotNative]::EnumWindows($callback, [IntPtr]::Zero)
        if ($script:foundHwnd -ne [IntPtr]::Zero -and $script:foundArea -ge 200) {
            return [int64]$script:foundHwnd
        }
        Start-Sleep -Milliseconds 250
    }
    return [int64]0
}

function Find-ProcessWindowByClass {
    param(
        [Parameter(Mandatory = $true)][string]$ClassName,
        [int]$ProcessId = 0,
        [int]$TimeoutSec = 8
    )
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $script:foundClassHwnd = [IntPtr]::Zero
        $targetPid = [uint32]$ProcessId
        $wantedClass = $ClassName
        $callback = [GorkUiShotNative+EnumProc]{
            param([IntPtr]$hWnd, [IntPtr]$lParam)
            if (-not [GorkUiShotNative]::IsWindowVisible($hWnd)) { return $true }
            $cls = New-Object System.Text.StringBuilder 256
            [void][GorkUiShotNative]::GetClassName($hWnd, $cls, $cls.Capacity)
            if ($cls.ToString() -eq $wantedClass) {
                if ($targetPid -le 0) {
                    $script:foundClassHwnd = $hWnd
                    return $false
                }
                $pidOut = [uint32]0
                [void][GorkUiShotNative]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
                if ($pidOut -eq $targetPid) {
                    $script:foundClassHwnd = $hWnd
                    return $false
                }
            }
            return $true
        }
        [void][GorkUiShotNative]::EnumWindows($callback, [IntPtr]::Zero)
        if ($script:foundClassHwnd -ne [IntPtr]::Zero) {
            return [int64]$script:foundClassHwnd
        }
        Start-Sleep -Milliseconds 150
    }
    return [int64]0
}

function Get-VisibleProcessWindows {
    param([int]$ProcessId)
    $script:procWindows = New-Object System.Collections.Generic.List[object]
    $targetPid = [uint32]$ProcessId
    $callback = [GorkUiShotNative+EnumProc]{
        param([IntPtr]$hWnd, [IntPtr]$lParam)
        $pidOut = [uint32]0
        [void][GorkUiShotNative]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
        if ($pidOut -eq $targetPid -and [GorkUiShotNative]::IsWindowVisible($hWnd)) {
            $rect = New-Object GorkUiShotNative+RECT
            if ([GorkUiShotNative]::GetWindowRect($hWnd, [ref]$rect)) {
                $w = $rect.Right - $rect.Left
                $h = $rect.Bottom - $rect.Top
                if ($w -gt 8 -and $h -gt 8) {
                    $cls = New-Object System.Text.StringBuilder 256
                    [void][GorkUiShotNative]::GetClassName($hWnd, $cls, $cls.Capacity)
                    $title = New-Object System.Text.StringBuilder 512
                    [void][GorkUiShotNative]::GetWindowText($hWnd, $title, $title.Capacity)
                    $script:procWindows.Add([pscustomobject]@{
                            Hwnd  = $hWnd
                            Class = $cls.ToString()
                            Title = $title.ToString()
                            Rect  = $rect
                        }) | Out-Null
                }
            }
        }
        return $true
    }
    [void][GorkUiShotNative]::EnumWindows($callback, [IntPtr]::Zero)
    return @($script:procWindows.ToArray())
}

function Invoke-FocusWindow {
    param([long]$Hwnd)
    if ($Hwnd -le 0) { return }
    $ptr = [IntPtr]$Hwnd
    [void][GorkUiShotNative]::ShowWindow($ptr, [GorkUiShotNative]::SW_RESTORE)
    [void][GorkUiShotNative]::ShowWindow($ptr, [GorkUiShotNative]::SW_SHOW)
    $fg = [GorkUiShotNative]::GetForegroundWindow()
    $thisThread = [GorkUiShotNative]::GetCurrentThreadId()
    $fgPid = [uint32]0
    $fgThread = [GorkUiShotNative]::GetWindowThreadProcessId($fg, [ref]$fgPid)
    $targetPid = [uint32]0
    $targetThread = [GorkUiShotNative]::GetWindowThreadProcessId($ptr, [ref]$targetPid)
    if ($fgThread -ne 0 -and $fgThread -ne $thisThread) {
        [void][GorkUiShotNative]::AttachThreadInput($thisThread, $fgThread, $true)
    }
    if ($targetThread -ne 0 -and $targetThread -ne $thisThread) {
        [void][GorkUiShotNative]::AttachThreadInput($thisThread, $targetThread, $true)
    }
    [void][GorkUiShotNative]::BringWindowToTop($ptr)
    [void][GorkUiShotNative]::SetForegroundWindow($ptr)
    if ($targetThread -ne 0 -and $targetThread -ne $thisThread) {
        [void][GorkUiShotNative]::AttachThreadInput($thisThread, $targetThread, $false)
    }
    if ($fgThread -ne 0 -and $fgThread -ne $thisThread) {
        [void][GorkUiShotNative]::AttachThreadInput($thisThread, $fgThread, $false)
    }
    Start-Sleep -Milliseconds 180
}

function Send-KeyChord {
    param(
        [byte[]]$Modifiers = @(),
        [Parameter(Mandatory = $true)][byte]$Vk
    )
    foreach ($mod in $Modifiers) {
        [GorkUiShotNative]::keybd_event($mod, 0, 0, [UIntPtr]::Zero)
    }
    [GorkUiShotNative]::keybd_event($Vk, 0, 0, [UIntPtr]::Zero)
    [GorkUiShotNative]::keybd_event($Vk, 0, [GorkUiShotNative]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)
    for ($i = $Modifiers.Length - 1; $i -ge 0; $i--) {
        [GorkUiShotNative]::keybd_event($Modifiers[$i], 0, [GorkUiShotNative]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)
    }
}

function Send-AccelCommand {
    param([long]$Hwnd, [int]$AccelId)
    if ($Hwnd -le 0) { return }
    [void][GorkUiShotNative]::PostMessage([IntPtr]$Hwnd, [GorkUiShotNative]::WM_COMMAND, [IntPtr]$AccelId, [IntPtr]::Zero)
}

function Send-Escape {
    param([long]$Hwnd)
    Invoke-FocusWindow -Hwnd $Hwnd
    Send-KeyChord -Vk ([GorkUiShotNative]::VK_ESCAPE)
    Start-Sleep -Milliseconds 250
}

function Set-OmnibarUrl {
    param([long]$Hwnd, [string]$Url)
    $edit = [GorkUiShotNative]::GetDlgItem([IntPtr]$Hwnd, 1001)
    if ($edit -eq [IntPtr]::Zero) { return $false }
    $set = [GorkUiShotNative]::SendMessage($edit, [GorkUiShotNative]::WM_SETTEXT, [IntPtr]::Zero, $Url)
    if ($set -eq [IntPtr]::Zero) { return $false }
    Invoke-FocusWindow -Hwnd $Hwnd
    [void][GorkUiShotNative]::PostMessage([IntPtr]$Hwnd, [GorkUiShotNative]::WM_KEYDOWN, [IntPtr][GorkUiShotNative]::VK_RETURN, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 400
    return $true
}

function Get-FreeLoopbackPort {
    $listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
    $listener.Start()
    $port = ([System.Net.IPEndPoint]$listener.LocalEndpoint).Port
    $listener.Stop()
    return $port
}

function Get-ShowcaseHtml {
    param([string]$Kind)
    if ($Kind -eq 'split') {
        return @'
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Gork Split Pane</title>
  <style>
    :root { color-scheme: light; }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      min-height: 100vh;
      font-family: "Segoe UI", "Iowan Old Style", Georgia, serif;
      color: #10221c;
      background:
        radial-gradient(1200px 600px at 10% -10%, #9be7c4 0%, transparent 55%),
        radial-gradient(900px 500px at 110% 10%, #7ec8ff 0%, transparent 50%),
        linear-gradient(160deg, #f4fff8 0%, #e7f3ff 100%);
    }
    main { padding: 48px 40px; }
    .kicker { letter-spacing: .18em; text-transform: uppercase; font: 600 12px/1 "Segoe UI", sans-serif; color: #0b6b4f; }
    h1 { font-size: 48px; line-height: 1.05; margin: 12px 0 16px; }
    p { font-size: 20px; max-width: 36rem; }
    .card {
      margin-top: 28px;
      padding: 22px 24px;
      border-radius: 20px;
      background: rgba(255,255,255,.72);
      box-shadow: 0 18px 50px rgba(16, 34, 28, .12);
      backdrop-filter: blur(10px);
    }
  </style>
</head>
<body>
  <main>
    <div class="kicker">Split View · Right pane</div>
    <h1>A second local page, rendered by WebKit2.</h1>
    <p>This pane is served from 127.0.0.1 so both halves of Split View stay crisp without the public network.</p>
    <div class="card">Emerald and sky gradients make the divider obvious in screenshots.</div>
  </main>
</body>
</html>
'@
    }
    return @'
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Gork Browser Showcase</title>
  <style>
    :root { color-scheme: light; }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      min-height: 100vh;
      font-family: "Segoe UI", system-ui, sans-serif;
      color: #1b1530;
      background:
        radial-gradient(900px 480px at 0% 0%, #ffd6a5 0%, transparent 55%),
        radial-gradient(800px 520px at 100% 0%, #c9b6ff 0%, transparent 50%),
        linear-gradient(180deg, #fff7ef 0%, #f4f0ff 48%, #eef7ff 100%);
    }
    header {
      padding: 36px 40px 12px;
    }
    .brand {
      display: inline-flex;
      align-items: center;
      gap: 10px;
      font-weight: 700;
      letter-spacing: .04em;
    }
    .mark {
      width: 28px; height: 28px; border-radius: 9px;
      background: linear-gradient(135deg, #12b886, #4c6ef5);
      box-shadow: 0 8px 18px rgba(76, 110, 245, .28);
    }
    h1 {
      font-family: "Iowan Old Style", "Palatino Linotype", Georgia, serif;
      font-size: 52px;
      line-height: 1.02;
      margin: 18px 0 10px;
    }
    .lede { font-size: 20px; max-width: 42rem; color: #3b3358; }
    .grid {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 18px;
      padding: 24px 40px 40px;
    }
    .card {
      padding: 20px 20px 22px;
      border-radius: 22px;
      background: rgba(255,255,255,.78);
      box-shadow: 0 16px 40px rgba(40, 28, 80, .10);
    }
    .card h2 { margin: 0 0 8px; font-size: 18px; }
    .card p { margin: 0; color: #4a4463; line-height: 1.45; }
    .pill {
      display: inline-block;
      margin-bottom: 10px;
      padding: 4px 10px;
      border-radius: 999px;
      font-size: 12px;
      font-weight: 700;
      background: #efe9ff;
      color: #5f3dc4;
    }
  </style>
</head>
<body>
  <header>
    <div class="brand"><span class="mark"></span> Gork Browser</div>
    <h1>Zen-slim chrome.<br>Real WebKit2 type.</h1>
    <p class="lede">This local showcase page uses system fonts, cards, and layered gradients so Windows screenshots show the actual renderer instead of a blank stub.</p>
  </header>
  <section class="grid">
    <article class="card"><span class="pill">Sidebar</span><h2>Vertical tabs</h2><p>The default layout keeps a Zen-slim rail with essentials, Ask Gork, and Settings.</p></article>
    <article class="card"><span class="pill">Engine</span><h2>WebKit2</h2><p>PORT=Win WebKit paints this page in-process helpers, including WebKitWebProcess.</p></article>
    <article class="card"><span class="pill">Privacy</span><h2>Zero telemetry</h2><p>The page is served from loopback. No third-party fonts or CDNs are required.</p></article>
  </section>
</body>
</html>
'@
}

function Start-ShowcaseServer {
    param([int]$Port)
    $mainHtml = Get-ShowcaseHtml -Kind 'main'
    $splitHtml = Get-ShowcaseHtml -Kind 'split'
    $runspace = [runspacefactory]::CreateRunspace()
    $runspace.Open()
    $ps = [powershell]::Create()
    $ps.Runspace = $runspace
    [void]$ps.AddScript({
            param($Port, $MainHtml, $SplitHtml)
            $listener = [System.Net.HttpListener]::new()
            $listener.Prefixes.Add("http://127.0.0.1:$Port/")
            $listener.Start()
            try {
                while ($listener.IsListening) {
                    $ctx = $listener.GetContext()
                    $path = $ctx.Request.Url.AbsolutePath
                    $html = $MainHtml
                    if ($path -eq '/split' -or $path -eq '/split.html') { $html = $SplitHtml }
                    $bytes = [System.Text.Encoding]::UTF8.GetBytes($html)
                    $ctx.Response.StatusCode = 200
                    $ctx.Response.ContentType = 'text/html; charset=utf-8'
                    $ctx.Response.ContentLength64 = $bytes.Length
                    $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
                    $ctx.Response.OutputStream.Close()
                }
            }
            catch {
                # Listener closed from the parent script.
            }
            finally {
                try { $listener.Close() } catch { }
            }
        }).AddArgument($Port).AddArgument($mainHtml).AddArgument($splitHtml)
    $handle = $ps.BeginInvoke()
    $script:HttpRunspace = $runspace
    $script:HttpPowerShell = $ps
    $script:HttpHandle = $handle
    $deadline = (Get-Date).AddSeconds(8)
    while ((Get-Date) -lt $deadline) {
        try {
            $probe = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/" -UseBasicParsing -TimeoutSec 2
            if ($probe.StatusCode -eq 200) { return }
        }
        catch {
            Start-Sleep -Milliseconds 150
        }
    }
    throw "Local showcase server on 127.0.0.1:$Port did not become ready"
}

function Stop-ShowcaseServer {
    if ($script:HttpPowerShell) {
        try { $script:HttpPowerShell.Stop() } catch { }
        try { $script:HttpPowerShell.Dispose() } catch { }
        $script:HttpPowerShell = $null
    }
    if ($script:HttpRunspace) {
        try { $script:HttpRunspace.Close() } catch { }
        try { $script:HttpRunspace.Dispose() } catch { }
        $script:HttpRunspace = $null
    }
    $script:HttpHandle = $null
}

function Get-DescendantPids {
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

function Stop-BrowserTree {
    param([int]$RootPid)
    $names = @('gork-browser', 'WebKitWebProcess', 'WebKitNetworkProcess', 'WebKitGPUProcess')
    if ($RootPid) {
        foreach ($procId in (Get-DescendantPids -RootPid $RootPid)) {
            Stop-Process -Id $procId -Force -ErrorAction SilentlyContinue
        }
    }
    Get-Process -Name $names -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}

function Wait-WebKitRender {
    param([int]$ProcessId, [int]$TimeoutSec = 20)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    $seen = $false
    while ((Get-Date) -lt $deadline) {
        $helpers = @(Get-Process -Name 'WebKitWebProcess' -ErrorAction SilentlyContinue)
        if ($helpers.Count -gt 0) {
            $seen = $true
            break
        }
        Start-Sleep -Milliseconds 250
    }
    Start-Sleep -Seconds 5
    return $seen
}

function Get-BitmapStats {
    param([System.Drawing.Bitmap]$Bitmap)
    $w = $Bitmap.Width
    $h = $Bitmap.Height
    $stepX = [Math]::Max(1, [int]($w / 64))
    $stepY = [Math]::Max(1, [int]($h / 64))
    $counts = @{}
    $total = 0
    $sum = 0.0
    $sumSq = 0.0
    $blackish = 0
    for ($y = 0; $y -lt $h; $y += $stepY) {
        for ($x = 0; $x -lt $w; $x += $stepX) {
            $c = $Bitmap.GetPixel($x, $y)
            $key = '{0:X2}{1:X2}{2:X2}' -f $c.R, $c.G, $c.B
            if ($counts.ContainsKey($key)) { $counts[$key]++ } else { $counts[$key] = 1 }
            $lum = (0.2126 * $c.R) + (0.7152 * $c.G) + (0.0722 * $c.B)
            $sum += $lum
            $sumSq += ($lum * $lum)
            if ($c.R -lt 8 -and $c.G -lt 8 -and $c.B -lt 8) { $blackish++ }
            $total++
        }
    }
    $unique = $counts.Count
    $dominant = 1.0
    if ($total -gt 0) {
        $max = ($counts.Values | Measure-Object -Maximum).Maximum
        $dominant = [double]$max / [double]$total
    }
    $mean = 0.0
    $variance = 0.0
    if ($total -gt 0) {
        $mean = $sum / $total
        $variance = [Math]::Max(0.0, ($sumSq / $total) - ($mean * $mean))
    }
    $uniform = ($dominant -ge 0.99) -or ($unique -le 2) -or ($blackish -ge [int]($total * 0.98))
    return [pscustomobject]@{
        width          = $w
        height         = $h
        samples        = $total
        unique_colors  = $unique
        dominant_ratio = [math]::Round($dominant, 4)
        luminance_mean = [math]::Round($mean, 3)
        variance       = [math]::Round($variance, 3)
        uniform        = [bool]$uniform
        blank          = [bool]$uniform
    }
}

function New-PrintWindowBitmap {
    param([IntPtr]$Hwnd)
    $rect = Get-HwndRect -Hwnd $Hwnd
    if (-not $rect) { throw "GetWindowRect failed for PrintWindow" }
    $width = [Math]::Max(1, $rect.Right - $rect.Left)
    $height = [Math]::Max(1, $rect.Bottom - $rect.Top)
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $gfx.GetHdc()
    try {
        [void][GorkUiShotNative]::PrintWindow($Hwnd, $hdc, [GorkUiShotNative]::PW_RENDERFULLCONTENT)
    }
    finally {
        $gfx.ReleaseHdc($hdc)
        $gfx.Dispose()
    }
    return $bmp
}

function Get-CaptureUnionRect {
    param(
        [long]$MainHwnd,
        [int]$ProcessId
    )
    $mainRect = Get-HwndRect -Hwnd ([IntPtr]$MainHwnd)
    if (-not $mainRect) { throw "GetWindowRect failed for main window" }
    $left = $mainRect.Left
    $top = $mainRect.Top
    $right = $mainRect.Right
    $bottom = $mainRect.Bottom
    foreach ($win in (Get-VisibleProcessWindows -ProcessId $ProcessId)) {
        if ($win.Class -eq 'GorkBrowserWindow') { continue }
        $left = [Math]::Min($left, $win.Rect.Left)
        $top = [Math]::Min($top, $win.Rect.Top)
        $right = [Math]::Max($right, $win.Rect.Right)
        $bottom = [Math]::Max($bottom, $win.Rect.Bottom)
    }
    $screenLeft = [GorkUiShotNative]::GetSystemMetrics([GorkUiShotNative]::SM_XVIRTUALSCREEN)
    $screenTop = [GorkUiShotNative]::GetSystemMetrics([GorkUiShotNative]::SM_YVIRTUALSCREEN)
    $screenRight = $screenLeft + [GorkUiShotNative]::GetSystemMetrics([GorkUiShotNative]::SM_CXVIRTUALSCREEN)
    $screenBottom = $screenTop + [GorkUiShotNative]::GetSystemMetrics([GorkUiShotNative]::SM_CYVIRTUALSCREEN)
    $left = [Math]::Max($left, $screenLeft)
    $top = [Math]::Max($top, $screenTop)
    $right = [Math]::Min($right, $screenRight)
    $bottom = [Math]::Min($bottom, $screenBottom)
    return [pscustomobject]@{
        Left   = $left
        Top    = $top
        Right  = $right
        Bottom = $bottom
        Width  = [Math]::Max(1, $right - $left)
        Height = [Math]::Max(1, $bottom - $top)
    }
}

function New-CopyFromScreenBitmap {
    param($Union)
    $bmp = New-Object System.Drawing.Bitmap $Union.Width, $Union.Height
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        $gfx.CopyFromScreen($Union.Left, $Union.Top, 0, 0, (New-Object System.Drawing.Size $Union.Width, $Union.Height))
    }
    finally {
        $gfx.Dispose()
    }
    return $bmp
}

function Save-UiScreenshot {
    param(
        [long]$MainHwnd,
        [int]$ProcessId,
        [string]$OutPath,
        [string]$View
    )
    Invoke-FocusWindow -Hwnd $MainHwnd
    Start-Sleep -Milliseconds 250
    $printBmp = New-PrintWindowBitmap -Hwnd ([IntPtr]$MainHwnd)
    $printStats = Get-BitmapStats -Bitmap $printBmp
    $union = Get-CaptureUnionRect -MainHwnd $MainHwnd -ProcessId $ProcessId
    $copyBmp = New-CopyFromScreenBitmap -Union $union
    $copyStats = Get-BitmapStats -Bitmap $copyBmp
    $fg = [GorkUiShotNative]::GetForegroundWindow()
    $fgPid = [uint32]0
    [void][GorkUiShotNative]::GetWindowThreadProcessId($fg, [ref]$fgPid)
    $isForeground = ([int]$fgPid -eq $ProcessId)

    $preferCopy = $false
    if (-not $copyStats.blank) {
        if ($printStats.blank) {
            $preferCopy = $true
        }
        elseif ($isForeground -and ($copyStats.unique_colors -ge $printStats.unique_colors -or $copyStats.variance -ge $printStats.variance)) {
            $preferCopy = $true
        }
        elseif ($copyStats.unique_colors -gt $printStats.unique_colors) {
            $preferCopy = $true
        }
    }

    $method = 'printwindow'
    $chosen = $printBmp
    $stats = $printStats
    $discard = $copyBmp
    if ($preferCopy) {
        $method = 'copyfromscreen'
        $chosen = $copyBmp
        $stats = $copyStats
        $discard = $printBmp
    }
    elseif ($printStats.blank -and -not $copyStats.blank) {
        $method = 'copyfromscreen'
        $chosen = $copyBmp
        $stats = $copyStats
        $discard = $printBmp
    }

    $dir = Split-Path -Parent $OutPath
    if ($dir -and -not (Test-Path $dir)) {
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
    }
    try {
        $chosen.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)
    }
    finally {
        $printBmp.Dispose()
        $copyBmp.Dispose()
    }
    $bytes = (Get-Item -LiteralPath $OutPath).Length

    $record = [ordered]@{
        view                 = $View
        file                 = [IO.Path]::GetFileName($OutPath)
        method               = $method
        foreground           = [bool]$isForeground
        width                = $stats.width
        height               = $stats.height
        bytes                = [int]$bytes
        unique_colors        = $stats.unique_colors
        variance             = $stats.variance
        dominant_ratio       = $stats.dominant_ratio
        uniform              = $stats.uniform
        printwindow          = $printStats
        copyfromscreen       = $copyStats
        capture_rect         = @{
            left   = $union.Left
            top    = $union.Top
            width  = $union.Width
            height = $union.Height
        }
    }
    Write-Host ("saved {0} method={1} {2}x{3} bytes={4} unique={5} variance={6} uniform={7}" -f $record.file, $method, $stats.width, $stats.height, $bytes, $stats.unique_colors, $stats.variance, $stats.uniform)
    if ($stats.blank -or $bytes -lt 1024 -or $stats.width -lt 200 -or $stats.height -lt 200) {
        throw "Screenshot $OutPath is blank or too small (method=$method unique=$($stats.unique_colors) variance=$($stats.variance) bytes=$bytes)"
    }
    return $record
}

function Wait-WindowClass {
    param([string]$ClassName, [int]$ProcessId, [int]$TimeoutSec = 6)
    return (Find-ProcessWindowByClass -ClassName $ClassName -ProcessId $ProcessId -TimeoutSec $TimeoutSec)
}

function Open-AskGork {
    param([long]$Hwnd, [int]$ProcessId)
    Invoke-FocusWindow -Hwnd $Hwnd
    # Prefer WM_COMMAND so CI does not depend on TranslateAccelerator focus.
    # Ctrl+Shift+A remains the documented user shortcut and is tried if needed.
    Send-AccelCommand -Hwnd $Hwnd -AccelId 2024
    $found = Wait-WindowClass -ClassName 'GorkAskGorkDropdown' -ProcessId $ProcessId -TimeoutSec 3
    if (-not $found) {
        Send-KeyChord -Modifiers @([GorkUiShotNative]::VK_CONTROL, [GorkUiShotNative]::VK_SHIFT) -Vk ([GorkUiShotNative]::VK_A)
        $found = Wait-WindowClass -ClassName 'GorkAskGorkDropdown' -ProcessId $ProcessId -TimeoutSec 3
    }
    if (-not $found) {
        $btn = [GorkUiShotNative]::GetDlgItem([IntPtr]$Hwnd, 1032)
        if ($btn -ne [IntPtr]::Zero) {
            [void][GorkUiShotNative]::PostMessage([IntPtr]$Hwnd, [GorkUiShotNative]::WM_COMMAND, [IntPtr]1032, $btn)
            $found = Wait-WindowClass -ClassName 'GorkAskGorkDropdown' -ProcessId $ProcessId -TimeoutSec 4
        }
    }
    return $found
}

function Open-Settings {
    param([long]$Hwnd, [int]$ProcessId)
    Invoke-FocusWindow -Hwnd $Hwnd
    $btn = [GorkUiShotNative]::GetDlgItem([IntPtr]$Hwnd, 1018)
    $wparam = [IntPtr]1018
    [void][GorkUiShotNative]::PostMessage([IntPtr]$Hwnd, [GorkUiShotNative]::WM_COMMAND, $wparam, $btn)
    $found = Wait-WindowClass -ClassName 'GorkSettingsWindow' -ProcessId $ProcessId -TimeoutSec 5
    return $found
}

function Close-SettingsWindow {
    param([int]$ProcessId, [long]$MainHwnd)
    $settings = Find-ProcessWindowByClass -ClassName 'GorkSettingsWindow' -ProcessId $ProcessId -TimeoutSec 1
    if ($settings) {
        [void][GorkUiShotNative]::PostMessage([IntPtr]$settings, [GorkUiShotNative]::WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 300
    }
    Invoke-FocusWindow -Hwnd $MainHwnd
}

function Open-SplitView {
    param([long]$Hwnd)
    Invoke-FocusWindow -Hwnd $Hwnd
    # ACCEL_SPLIT=2018 is the same command Ctrl+Alt+S raises through TranslateAccelerator.
    Send-AccelCommand -Hwnd $Hwnd -AccelId 2018
    Start-Sleep -Milliseconds 800
}

function Open-Passwords {
    param([long]$Hwnd, [int]$ProcessId)
    Invoke-FocusWindow -Hwnd $Hwnd
    Send-AccelCommand -Hwnd $Hwnd -AccelId 2010
    $found = Wait-WindowClass -ClassName 'GorkPasswordsDropdown' -ProcessId $ProcessId -TimeoutSec 3
    if (-not $found) {
        Send-KeyChord -Modifiers @([GorkUiShotNative]::VK_CONTROL, [GorkUiShotNative]::VK_SHIFT) -Vk ([GorkUiShotNative]::VK_P)
        $found = Wait-WindowClass -ClassName 'GorkPasswordsDropdown' -ProcessId $ProcessId -TimeoutSec 4
    }
    return $found
}

function Open-NewTab {
    param([long]$Hwnd)
    Invoke-FocusWindow -Hwnd $Hwnd
    Send-AccelCommand -Hwnd $Hwnd -AccelId 2002
    Start-Sleep -Milliseconds 350
}

function Protect-DpapiBytes {
    param([byte[]]$Plain)
    return [System.Security.Cryptography.ProtectedData]::Protect(
        $Plain,
        $null,
        [System.Security.Cryptography.DataProtectionScope]::CurrentUser
    )
}

function Write-DemoPasswordVault {
    param(
        [Parameter(Mandatory = $true)][string]$UserDataDir,
        [Parameter(Mandatory = $true)][string]$HttpsUrl
    )
    # Passwords dropdown rows appear only for HTTPS origins with matching vault entries.
    # Production vault format: ASCII "GORKPW" + version 1 + DPAPI(CurrentUser) JSON array.
    $entries = @(
        @{
            title    = 'Example'
            url      = $HttpsUrl
            username = 'ada.lovelace'
            password = 'demo-screenshot-only'
            notes    = ''
            otp_auth = ''
        },
        @{
            title    = 'Example'
            url      = $HttpsUrl
            username = 'alan.turing'
            password = 'demo-screenshot-only'
            notes    = ''
            otp_auth = ''
        }
    )
    $json = ($entries | ConvertTo-Json -Compress -Depth 4)
    if ($json -notmatch '^\[') { $json = "[$json]" }
    $plain = [System.Text.Encoding]::UTF8.GetBytes($json)
    $protected = Protect-DpapiBytes -Plain $plain
    $magic = [System.Text.Encoding]::ASCII.GetBytes('GORKPW')
    $blob = New-Object byte[] ($magic.Length + 1 + $protected.Length)
    [Array]::Copy($magic, 0, $blob, 0, $magic.Length)
    $blob[$magic.Length] = 1
    [Array]::Copy($protected, 0, $blob, $magic.Length + 1, $protected.Length)
    $path = Join-Path $UserDataDir 'passwords.vault.bin'
    [IO.File]::WriteAllBytes($path, $blob)
    return $path
}

function Test-HttpsReachable {
    param([string]$Url)
    try {
        $req = [System.Net.HttpWebRequest]::Create($Url)
        $req.Method = 'GET'
        $req.Timeout = 8000
        $req.AllowAutoRedirect = $true
        $resp = $req.GetResponse()
        $resp.Close()
        return $true
    }
    catch {
        return $false
    }
}

$repo = Get-RepoRoot
if (-not $OutDir) { $OutDir = Join-Path $repo 'ui-screenshots' }
if (-not $PackageRoot) { $PackageRoot = Join-Path $repo 'dist\gork-browser-win-x64' }
if (-not $Exe) {
    $candidate = Join-Path $PackageRoot 'gork-browser.exe'
    if (Test-Path -LiteralPath $candidate) { $Exe = $candidate }
}
if (-not $Exe -or -not (Test-Path -LiteralPath $Exe)) {
    throw "gork-browser.exe not found. Pass -Exe or stage dist\gork-browser-win-x64 first."
}
$Exe = (Resolve-Path -LiteralPath $Exe).Path

if (Test-Path -LiteralPath $OutDir) {
    Get-ChildItem -LiteralPath $OutDir -Force | Remove-Item -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$work = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$winW = [Math]::Min([Math]::Max($work.Width, 800), 1280)
$winH = [Math]::Min([Math]::Max($work.Height, 600), 800)
if ($work.Width -le 1024) { $winW = [Math]::Min($work.Width, 1024) }
if ($work.Height -le 768) { $winH = [Math]::Min($work.Height, 740) }
$winW = [Math]::Min($winW, $work.Width)
$winH = [Math]::Min($winH, $work.Height)

$profile = Join-Path $env:TEMP ("gork-ui-shot-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $profile | Out-Null

$httpsUrl = 'https://example.com/'
$httpsReachable = Test-HttpsReachable -Url $httpsUrl
$vaultPath = $null
$vaultSeeded = $false
try {
    $vaultPath = Write-DemoPasswordVault -UserDataDir $profile -HttpsUrl $httpsUrl
    $vaultSeeded = Test-Path -LiteralPath $vaultPath
}
catch {
    Write-Warning "Could not seed demo password vault: $($_.Exception.Message)"
}

$manifest = [ordered]@{
    schema_version = 1
    captured_at    = (Get-Date).ToString('o')
    commit         = $env:GITHUB_SHA
    runner         = "$($env:ImageOS) $($env:ImageVersion)"
    exe            = $Exe
    window         = @{ x = 0; y = 0; width = $winW; height = $winH; work_area = "$($work.Width)x$($work.Height)" }
    triggers       = @{
        ask_gork  = 'Ctrl+Shift+A / WM_COMMAND ACCEL_ASK_GORK=2024, fallback ASK_GORK_BUTTON=1032; class GorkAskGorkDropdown'
        settings  = 'WM_COMMAND SETTINGS_BUTTON=1018; class GorkSettingsWindow (no accelerator in shell/src/app.rs)'
        split     = 'Ctrl+Alt+S / WM_COMMAND ACCEL_SPLIT=2018; toggle_split_view creates a partner tab if needed'
        passwords = 'Ctrl+Shift+P / WM_COMMAND ACCEL_PASSWORDS=2010; class GorkPasswordsDropdown; rows require HTTPS + vault match'
        dismiss   = 'Esc for Ask Gork / Passwords; WM_CLOSE for Settings'
        navigate  = 'omnibar control 1001 WM_SETTEXT + VK_RETURN'
        new_tab   = 'Ctrl+T / NEW_TAB_BUTTON=1004'
    }
    passwords      = @{
        https_required     = $true
        https_url          = $httpsUrl
        https_reachable    = $httpsReachable
        vault_seeded       = $vaultSeeded
        vault_file         = 'passwords.vault.bin'
        note               = 'HTTP pages show "Autofill requires HTTPS" and hide rows. Demo vault entries are DPAPI-protected for the runner user and match https://example.com/.'
    }
    split_view     = @{
        triggerable = $true
        shortcut    = 'Ctrl+Alt+S'
        pages       = @()
    }
    webkit_webprocess = $false
    shots          = New-Object System.Collections.Generic.List[object]
}

$port = Get-FreeLoopbackPort
$mainUrl = "http://127.0.0.1:$port/"
$splitUrl = "http://127.0.0.1:$port/split.html"
$manifest.split_view.pages = @($mainUrl, $splitUrl)

try {
    Start-ShowcaseServer -Port $port

    $start = @{
        FilePath         = $Exe
        WorkingDirectory = (Split-Path -Parent $Exe)
        ArgumentList     = @('--qa-mode', "--user-data-dir=$profile", $mainUrl)
        PassThru         = $true
        WindowStyle      = 'Normal'
    }
    $script:BrowserProc = Start-Process @start
    try { $null = $script:BrowserProc.Handle } catch { }

    $hwnd = Find-ProcessMainWindow -ProcessId $script:BrowserProc.Id -TimeoutSec 30
    if (-not $hwnd) { throw "Gork Browser main window did not appear" }
    $script:MainHwnd = $hwnd

    [void][GorkUiShotNative]::MoveWindow([IntPtr]$hwnd, 0, 0, $winW, $winH, $true)
    Invoke-FocusWindow -Hwnd $hwnd
    $webkitReady = Wait-WebKitRender -ProcessId $script:BrowserProc.Id -TimeoutSec 20
    $manifest.webkit_webprocess = [bool]$webkitReady
    if (-not $webkitReady) {
        Write-Warning "WebKitWebProcess.exe was not observed; capturing anyway after the render wait."
    }
    Start-Sleep -Seconds 1

    $shot1 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '01-main-page.png') -View 'main-page'
    [void]$manifest.shots.Add($shot1)

    $ask = Open-AskGork -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    if (-not $ask) { throw "Ask Gork dropdown (GorkAskGorkDropdown) did not open via Ctrl+Shift+A / WM_COMMAND 2024" }
    Start-Sleep -Milliseconds 500
    $shot2 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '02-ask-gork.png') -View 'ask-gork'
    [void]$manifest.shots.Add($shot2)
    Send-Escape -Hwnd $hwnd
    Start-Sleep -Milliseconds 300
    if (Find-ProcessWindowByClass -ClassName 'GorkAskGorkDropdown' -ProcessId $script:BrowserProc.Id -TimeoutSec 1) {
        Send-Escape -Hwnd $ask
    }

    $settings = Open-Settings -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    if (-not $settings) { throw "Settings window (GorkSettingsWindow) did not open via SETTINGS_BUTTON=1018" }
    $settingsH = [Math]::Min(740, [Math]::Max(480, $work.Height - 16))
    $settingsW = [Math]::Min(480, [Math]::Max(360, $work.Width - 24))
    $settingsX = [Math]::Max(0, $work.Width - $settingsW - 12)
    [void][GorkUiShotNative]::MoveWindow([IntPtr]$settings, $settingsX, 8, $settingsW, $settingsH, $true)
    Start-Sleep -Milliseconds 400
    $shot3 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '03-settings.png') -View 'settings'
    [void]$manifest.shots.Add($shot3)
    Close-SettingsWindow -ProcessId $script:BrowserProc.Id -MainHwnd $hwnd

    Open-NewTab -Hwnd $hwnd
    Start-Sleep -Milliseconds 400
    if (-not (Set-OmnibarUrl -Hwnd $hwnd -Url $splitUrl)) {
        throw "Could not navigate the second tab to $splitUrl"
    }
    Start-Sleep -Seconds 3
    Open-SplitView -Hwnd $hwnd
    Start-Sleep -Seconds 3
    $shot4 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '04-split-view.png') -View 'split-view'
    [void]$manifest.shots.Add($shot4)
    Open-SplitView -Hwnd $hwnd
    Start-Sleep -Milliseconds 400

    $passwordNote = $manifest.passwords.note
    if ($httpsReachable) {
        if (-not (Set-OmnibarUrl -Hwnd $hwnd -Url $httpsUrl)) {
            Write-Warning "Could not navigate to $httpsUrl for the Passwords screenshot"
        }
        else {
            Start-Sleep -Seconds 4
        }
    }
    else {
        $passwordNote = "https://example.com/ was unreachable from this runner. Dropdown still opens with Ctrl+Shift+P; rows stay empty unless the active tab URL is HTTPS."
        $manifest.passwords.note = $passwordNote
    }
    $pw = Open-Passwords -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    if (-not $pw) { throw "Passwords dropdown (GorkPasswordsDropdown) did not open via Ctrl+Shift+P / WM_COMMAND 2010" }
    Start-Sleep -Milliseconds 500
    $shot5 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '05-passwords.png') -View 'passwords'
    $shot5.https_reachable = $httpsReachable
    $shot5.vault_seeded = $vaultSeeded
    [void]$manifest.shots.Add($shot5)
    Send-Escape -Hwnd $hwnd

    $manifest.ok = $true
    $manifest.shots = @($manifest.shots)
    ($manifest | ConvertTo-Json -Depth 8) | Set-Content -Path (Join-Path $OutDir 'manifest.json') -Encoding utf8
    Write-Host "Wrote $(Join-Path $OutDir 'manifest.json')"
    Get-ChildItem -LiteralPath $OutDir | ForEach-Object { Write-Host $_.FullName }
}
catch {
    $manifest.ok = $false
    $manifest.error = $_.Exception.Message
    $manifest.shots = @($manifest.shots)
    try {
        ($manifest | ConvertTo-Json -Depth 8) | Set-Content -Path (Join-Path $OutDir 'manifest.json') -Encoding utf8
    }
    catch { }
    throw
}
finally {
    try {
        if ($script:MainHwnd -gt 0 -and [GorkUiShotNative]::IsWindow([IntPtr]$script:MainHwnd)) {
            [void][GorkUiShotNative]::PostMessage([IntPtr]$script:MainHwnd, [GorkUiShotNative]::WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
            Start-Sleep -Seconds 2
        }
    }
    catch { }
    $rootPid = 0
    if ($script:BrowserProc) {
        try { $rootPid = [int]$script:BrowserProc.Id } catch { }
    }
    Stop-BrowserTree -RootPid $rootPid
    Stop-ShowcaseServer
    if (Test-Path -LiteralPath $profile) {
        Remove-Item -Recurse -Force -LiteralPath $profile -ErrorAction SilentlyContinue
    }
}
