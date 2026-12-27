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
    Compact Mode Ctrl+Alt+C            ACCEL_COMPACT=2013    menu 5107
    New tab      Ctrl+T                ACCEL_NEW_TAB=2002    button 1004
    Dismiss      Esc
  Compact Mode hover reveal samples GetCursorPos on a 40ms COMPACT_TIMER.
  The 4 DIP left-edge sensor is class GorkCompactEdgeSensor; the floating
  Liquid Glass sidebar is class GorkCompactSidebar. Toggle-on suppresses the
  first edge hover until the cursor leaves that zone, so capture parks the
  pointer in the window center before 06-compact-mode.png.
  --qa-mode writes Split View HWND diagnostics to stderr as qa-split lines.
  Passwords rows require an HTTPS tab URL plus vault entries for that origin.
  Screenshots sit on a locally generated vibrant wallpaper plus a fullscreen
  WinForms backdrop so DWM Acrylic / Liquid Glass translucency is visible.
  Runner console windows are minimized and the backdrop is stacked immediately
  behind gork-browser.exe so Acrylic blurs the wallpaper, not a black console.
  Before launch, HKCU Personalize EnableTransparency / SystemUsesLightTheme /
  AppsUseLightTheme are saved, set to 1, and WM_SETTINGCHANGE is broadcast so
  DWM keeps DWMSBT_TRANSIENTWINDOW Acrylic instead of the flat #C5C5C6 fallback.
  Those three values are restored in finally.
  Split View pane crops use SIDEBAR_EXPANDED_DIP=236 (fallback 260px) because
  the Liquid Glass sidebar is painted in Direct2D; the QA tab-strip HWND 1002
  stays hidden.
#>
[CmdletBinding()]
param(
    [string]$Exe = '',
    [string]$OutDir = '',
    [string]$PackageRoot = '',
    [switch]$FailOnBlankSplitPane
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Security

if (-not ('GorkUiShotNative' -as [type])) {
    # Force-load forwarded WinRT/desktop assemblies before Add-Type on pwsh.
    [void][System.Drawing.Bitmap]
    [void][System.Drawing.Graphics]
    [void][System.Drawing.Rectangle]
    [void][System.Drawing.Imaging.BitmapData]
    $refAsms = @(
        [AppDomain]::CurrentDomain.GetAssemblies() |
            ForEach-Object {
                try { $_.Location } catch { $null }
            } |
            Where-Object { $_ }
    ) | Select-Object -Unique
    Add-Type -ReferencedAssemblies $refAsms -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;

public static class GorkUiShotNative {
    public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    public const uint PW_RENDERFULLCONTENT = 2;
    public const uint WM_CLOSE = 0x0010;
    public const uint WM_COMMAND = 0x0111;
    public const uint WM_KEYDOWN = 0x0100;
    public const uint WM_MOUSEMOVE = 0x0200;
    public const uint WM_SETTEXT = 0x000C;
    public const uint WM_GETTEXT = 0x000D;
    public const uint WM_GETTEXTLENGTH = 0x000E;
    public const uint WM_SETTINGCHANGE = 0x001A;
    public const uint SMTO_ABORTIFHUNG = 0x0002;
    public const int SW_RESTORE = 9;
    public const int SW_SHOW = 5;
    public const int SW_MINIMIZE = 6;
    public const int SW_SHOWNOACTIVATE = 4;
    public const uint KEYEVENTF_KEYUP = 0x0002;
    public const byte VK_SHIFT = 0x10;
    public const byte VK_CONTROL = 0x11;
    public const byte VK_MENU = 0x12;
    public const byte VK_ESCAPE = 0x1B;
    public const byte VK_RETURN = 0x0D;
    public const byte VK_A = 0x41;
    public const byte VK_C = 0x43;
    public const byte VK_P = 0x50;
    public const byte VK_S = 0x53;
    public const byte VK_T = 0x54;
    public const uint MOUSEEVENTF_MOVE = 0x0001;
    public const int SM_XVIRTUALSCREEN = 76;
    public const int SM_YVIRTUALSCREEN = 77;
    public const int SM_CXVIRTUALSCREEN = 78;
    public const int SM_CYVIRTUALSCREEN = 79;
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT lpPoint);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr hWnd, ref POINT lpPoint);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT lpPoint);
    [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hWnd, uint uCmd);
    [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr hWnd, int nIndex);
    [DllImport("kernel32.dll")] public static extern IntPtr GetConsoleWindow();
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr hWnd, int X, int Y, int nWidth, int nHeight, bool bRepaint);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hDlg, int nIDDlgItem);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, IntPtr wParam, string lParam, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeoutW(IntPtr hWnd, uint Msg, IntPtr wParam, string lParam, uint flags, uint timeout, out IntPtr result);
    [DllImport("dwmapi.dll")] public static extern int DwmIsCompositionEnabled(out int pfEnabled);
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int nIndex);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool SystemParametersInfo(uint uiAction, uint uiParam, string pvParam, uint fWinIni);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);
    public const uint SPI_SETDESKWALLPAPER = 0x0014;
    public const uint SPIF_UPDATEINIFILE = 0x01;
    public const uint SPIF_SENDCHANGE = 0x02;
    public static readonly IntPtr HWND_BOTTOM = new IntPtr(1);
    public static readonly IntPtr HWND_TOPMOST = new IntPtr(-1);
    public static readonly IntPtr HWND_TOP = IntPtr.Zero;
    public static readonly IntPtr HWND_BROADCAST = new IntPtr(0xFFFF);
    public const uint SWP_NOSIZE = 0x0001;
    public const uint SWP_NOMOVE = 0x0002;
    public const uint SWP_NOACTIVATE = 0x0010;
    public const uint SWP_SHOWWINDOW = 0x0040;
    public const uint GW_HWNDNEXT = 2;
    public const uint GW_OWNER = 4;
    public const int GWL_EXSTYLE = -20;
    public const int WS_EX_TOOLWINDOW = 0x00000080;
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X; public int Y; }

    public static Bitmap CapturePrintWindow(IntPtr hwnd) {
        RECT rect;
        if (!GetWindowRect(hwnd, out rect)) throw new InvalidOperationException("GetWindowRect failed");
        int width = Math.Max(1, rect.Right - rect.Left);
        int height = Math.Max(1, rect.Bottom - rect.Top);
        Bitmap bmp = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        using (Graphics gfx = Graphics.FromImage(bmp)) {
            IntPtr hdc = gfx.GetHdc();
            try { PrintWindow(hwnd, hdc, PW_RENDERFULLCONTENT); }
            finally { gfx.ReleaseHdc(hdc); }
        }
        return bmp;
    }

    public static bool TrySetDesktopWallpaper(string path) {
        if (string.IsNullOrEmpty(path)) return false;
        return SystemParametersInfo(SPI_SETDESKWALLPAPER, 0, path, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }

    public static bool SendWindowToBottom(IntPtr hwnd) {
        if (hwnd == IntPtr.Zero) return false;
        return SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

public sealed class GorkUiShotStats {
    public int Width;
    public int Height;
    public int Samples;
    public int UniqueColors;
    public double DominantRatio;
    public double LuminanceMean;
    public double Variance;
    public bool Uniform;
    public bool Blank;
}

public static class GorkUiShotPixels {
    public static GorkUiShotStats Analyze(Bitmap bitmap) {
        if (bitmap == null) throw new ArgumentNullException("bitmap");
        int width = bitmap.Width;
        int height = bitmap.Height;
        GorkUiShotStats stats = new GorkUiShotStats();
        stats.Width = width;
        stats.Height = height;
        if (width <= 0 || height <= 0) {
            stats.Uniform = true;
            stats.Blank = true;
            return stats;
        }

        Rectangle rect = new Rectangle(0, 0, width, height);
        Bitmap work = bitmap;
        bool cloned = false;
        if (bitmap.PixelFormat != PixelFormat.Format32bppArgb) {
            work = bitmap.Clone(rect, PixelFormat.Format32bppArgb);
            cloned = true;
        }
        BitmapData data = work.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try {
            int stride = data.Stride;
            int bytes = Math.Abs(stride) * height;
            byte[] buffer = new byte[bytes];
            Marshal.Copy(data.Scan0, buffer, 0, bytes);

            int[] keys = new int[64 * 64];
            int samples = 0;
            double sum = 0;
            double sumSq = 0;
            int blackish = 0;
            int grid = 64;
            for (int gy = 0; gy < grid; gy++) {
                int y = (int)((gy + 0.5) * height / grid);
                if (y >= height) y = height - 1;
                for (int gx = 0; gx < grid; gx++) {
                    int x = (int)((gx + 0.5) * width / grid);
                    if (x >= width) x = width - 1;
                    int offset = (y * stride) + (x * 4);
                    byte b = buffer[offset];
                    byte g = buffer[offset + 1];
                    byte r = buffer[offset + 2];
                    keys[samples] = (r << 16) | (g << 8) | b;
                    double lum = (0.2126 * r) + (0.7152 * g) + (0.0722 * b);
                    sum += lum;
                    sumSq += lum * lum;
                    if (r < 8 && g < 8 && b < 8) blackish++;
                    samples++;
                }
            }

            int unique = 0;
            int max = 0;
            for (int i = 0; i < samples; i++) {
                int count = 0;
                bool seen = false;
                for (int j = 0; j < i; j++) {
                    if (keys[j] == keys[i]) { seen = true; break; }
                }
                if (seen) continue;
                unique++;
                for (int j = 0; j < samples; j++) if (keys[j] == keys[i]) count++;
                if (count > max) max = count;
            }
            double dominant = samples > 0 ? (double)max / samples : 1.0;
            double mean = samples > 0 ? sum / samples : 0.0;
            double variance = samples > 0 ? Math.Max(0.0, (sumSq / samples) - (mean * mean)) : 0.0;
            bool uniform = dominant >= 0.99 || unique <= 2 || blackish >= (int)(samples * 0.98);
            stats.Samples = samples;
            stats.UniqueColors = unique;
            stats.DominantRatio = Math.Round(dominant, 4);
            stats.LuminanceMean = Math.Round(mean, 3);
            stats.Variance = Math.Round(variance, 3);
            stats.Uniform = uniform;
            stats.Blank = uniform;
            return stats;
        }
        finally {
            work.UnlockBits(data);
            if (cloned) work.Dispose();
        }
    }
}
"@
}

[void][GorkUiShotNative]::SetProcessDPIAware()

function Write-CaptureLog {
    param([Parameter(Mandatory = $true)][string]$Message)
    Write-Host ("[{0}] [capture] {1}" -f (Get-Date).ToString('o'), $Message)
}

$script:HttpRunspace = $null
$script:HttpPowerShell = $null
$script:HttpHandle = $null
$script:HttpStopFlag = $null
$script:BrowserProc = $null
$script:BrowserStdoutLog = $null
$script:BrowserStderrLog = $null
$script:MainHwnd = [int64]0
$script:BackdropForm = $null
$script:BackdropHwnd = [IntPtr]::Zero
$script:BackdropThread = $null
$script:BackdropRunspace = $null
$script:BackdropPowerShell = $null
$script:BackdropHandle = $null
$script:BackdropSync = $null
$script:WallpaperBitmap = $null
$script:WallpaperPath = $null
$script:WallpaperSpiOk = $false
$script:PersonalizeKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$script:PersonalizeValueNames = @('EnableTransparency', 'SystemUsesLightTheme', 'AppsUseLightTheme')
$script:PersonalizeOriginal = $null
$script:PersonalizeMutated = $false
$script:DwmCaptureState = $null

function Get-DwmCompositionState {
    $enabled = 0
    $hr = -1
    try {
        $hr = [GorkUiShotNative]::DwmIsCompositionEnabled([ref]$enabled)
    }
    catch {
        return [ordered]@{
            hresult = $null
            enabled = $null
            raw     = $null
            error   = $_.Exception.Message
        }
    }
    return [ordered]@{
        hresult = [int]$hr
        enabled = [bool](($hr -eq 0) -and ($enabled -ne 0))
        raw     = [int]$enabled
    }
}

function Get-PersonalizeValueState {
    param([Parameter(Mandatory = $true)][string]$Name)
    $existed = $false
    $value = $null
    if (Test-Path -LiteralPath $script:PersonalizeKey) {
        $props = Get-ItemProperty -LiteralPath $script:PersonalizeKey
        $prop = $props.PSObject.Properties[$Name]
        if ($null -ne $prop) {
            $existed = $true
            $value = [int]$prop.Value
        }
    }
    return [ordered]@{
        name    = $Name
        existed = [bool]$existed
        value   = $value
    }
}

function Get-PersonalizeSnapshot {
    $values = [ordered]@{}
    foreach ($name in $script:PersonalizeValueNames) {
        $values[$name] = Get-PersonalizeValueState -Name $name
    }
    return [ordered]@{
        key_exists = [bool](Test-Path -LiteralPath $script:PersonalizeKey)
        values     = $values
        dwm        = Get-DwmCompositionState
    }
}

function Format-PersonalizeValue {
    param($State)
    if (-not $State.existed) { return 'missing' }
    return [string]$State.value
}

function Write-PersonalizeSnapshot {
    param(
        [Parameter(Mandatory = $true)][string]$Label,
        [Parameter(Mandatory = $true)]$Snapshot
    )
    foreach ($name in $script:PersonalizeValueNames) {
        $state = $Snapshot['values'][$name]
        Write-CaptureLog ("{0} {1} existed={2} value={3}" -f $Label, $name, $state.existed, (Format-PersonalizeValue -State $state))
    }
    $dwm = $Snapshot['dwm']
    Write-CaptureLog ("{0} DwmIsCompositionEnabled hresult={1} enabled={2} raw={3}" -f $Label, $dwm.hresult, $dwm.enabled, $dwm.raw)
}

function Send-ImmersiveSettingChange {
    param([Parameter(Mandatory = $true)][string]$Reason)
    $broadcasts = New-Object System.Collections.Generic.List[object]
    foreach ($setting in @('ImmersiveColorSet', 'UserPreferencesMask')) {
        $result = [IntPtr]::Zero
        $ret = [GorkUiShotNative]::SendMessageTimeoutW(
            [GorkUiShotNative]::HWND_BROADCAST,
            [GorkUiShotNative]::WM_SETTINGCHANGE,
            [IntPtr]::Zero,
            $setting,
            [GorkUiShotNative]::SMTO_ABORTIFHUNG,
            2000,
            [ref]$result
        )
        $record = [ordered]@{
            reason   = $Reason
            setting  = $setting
            hwnd     = '0xFFFF'
            msg      = '0x001A'
            flags    = '0x0002'
            timeout  = 2000
            returned = [int64]$ret
            result   = [int64]$result
        }
        [void]$broadcasts.Add($record)
        Write-CaptureLog ("SendMessageTimeoutW {0} lParam={1} returned={2} result={3}" -f $Reason, $setting, [int64]$ret, [int64]$result)
    }
    return @($broadcasts.ToArray())
}

function Enable-CiDwmAcrylic {
    Write-CaptureLog "enabling DWM Acrylic via HKCU Personalize before launching gork-browser.exe"
    $before = Get-PersonalizeSnapshot
    Write-PersonalizeSnapshot -Label 'before' -Snapshot $before
    $script:PersonalizeOriginal = $before
    $script:PersonalizeMutated = $true

    if (-not (Test-Path -LiteralPath $script:PersonalizeKey)) {
        New-Item -Path $script:PersonalizeKey -Force | Out-Null
        Write-CaptureLog "created $($script:PersonalizeKey)"
    }
    foreach ($name in $script:PersonalizeValueNames) {
        New-ItemProperty -LiteralPath $script:PersonalizeKey -Name $name -PropertyType DWord -Value 1 -Force | Out-Null
    }

    $broadcasts = Send-ImmersiveSettingChange -Reason 'enable'
    Start-Sleep -Milliseconds 300

    $after = Get-PersonalizeSnapshot
    Write-PersonalizeSnapshot -Label 'after' -Snapshot $after
    $script:DwmCaptureState = [ordered]@{
        personalize_key = $script:PersonalizeKey
        before          = $before
        after           = $after
        broadcasts      = $broadcasts
        sleep_ms        = 300
    }
    foreach ($name in $script:PersonalizeValueNames) {
        if (-not $after['values'][$name].existed -or [int]$after['values'][$name].value -ne 1) {
            throw "Failed to set $name=1 under $($script:PersonalizeKey)"
        }
    }
    return $script:DwmCaptureState
}

function Restore-CiDwmAcrylic {
    if (-not $script:PersonalizeMutated -or -not $script:PersonalizeOriginal) {
        Write-CaptureLog "Personalize restore skipped; capture policy was not applied"
        return
    }
    Write-CaptureLog "restoring HKCU Personalize values"
    try {
        if (-not (Test-Path -LiteralPath $script:PersonalizeKey)) {
            New-Item -Path $script:PersonalizeKey -Force | Out-Null
        }
        foreach ($name in $script:PersonalizeValueNames) {
            $original = $script:PersonalizeOriginal['values'][$name]
            if ($original.existed) {
                New-ItemProperty -LiteralPath $script:PersonalizeKey -Name $name -PropertyType DWord -Value ([int]$original.value) -Force | Out-Null
                Write-CaptureLog ("restored {0}={1}" -f $name, $original.value)
            }
            else {
                if (Test-Path -LiteralPath $script:PersonalizeKey) {
                    Remove-ItemProperty -LiteralPath $script:PersonalizeKey -Name $name -ErrorAction SilentlyContinue
                }
                Write-CaptureLog ("deleted {0} because it was missing originally" -f $name)
            }
        }
        $broadcasts = Send-ImmersiveSettingChange -Reason 'restore'
        Start-Sleep -Milliseconds 300
        $restored = Get-PersonalizeSnapshot
        Write-PersonalizeSnapshot -Label 'restored' -Snapshot $restored
        if ($script:DwmCaptureState) {
            $script:DwmCaptureState.restore_broadcasts = $broadcasts
            $script:DwmCaptureState.restored = $restored
        }
    }
    catch {
        Write-CaptureLog "Personalize restore failed: $($_.Exception.Message)"
    }
    finally {
        $script:PersonalizeMutated = $false
    }
}

function Add-LuminousOrb {
    param(
        [Parameter(Mandatory = $true)][System.Drawing.Graphics]$Graphics,
        [int]$Cx,
        [int]$Cy,
        [int]$Rx,
        [int]$Ry,
        [Parameter(Mandatory = $true)][System.Drawing.Color]$Color
    )
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    try {
        $path.AddEllipse(($Cx - $Rx), ($Cy - $Ry), [Math]::Max(2, $Rx * 2), [Math]::Max(2, $Ry * 2))
        $brush = New-Object System.Drawing.Drawing2D.PathGradientBrush $path
        try {
            $brush.CenterColor = $Color
            $brush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, $Color.R, $Color.G, $Color.B))
            $Graphics.FillPath($brush, $path)
        }
        finally {
            $brush.Dispose()
        }
    }
    finally {
        $path.Dispose()
    }
}

function New-CiWallpaperBitmap {
    $width = 1920
    $height = 1080
    $bmp = New-Object System.Drawing.Bitmap $width, $height, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        $gfx.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $gfx.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $gfx.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $gfx.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality

        $full = New-Object System.Drawing.Rectangle 0, 0, $width, $height
        $grad = New-Object System.Drawing.Drawing2D.LinearGradientBrush @(
            $full,
            [System.Drawing.Color]::FromArgb(255, 64, 156, 255),
            [System.Drawing.Color]::FromArgb(255, 255, 154, 104),
            [single]90.0
        )
        try {
            $blend = New-Object System.Drawing.Drawing2D.ColorBlend 5
            $blend.Colors = [System.Drawing.Color[]]@(
                [System.Drawing.Color]::FromArgb(255, 58, 150, 255),
                [System.Drawing.Color]::FromArgb(255, 112, 196, 255),
                [System.Drawing.Color]::FromArgb(255, 176, 214, 255),
                [System.Drawing.Color]::FromArgb(255, 255, 196, 146),
                [System.Drawing.Color]::FromArgb(255, 255, 148, 98)
            )
            $blend.Positions = [single[]]@(0.0, 0.26, 0.50, 0.74, 1.0)
            $grad.InterpolationColors = $blend
            $gfx.FillRectangle($grad, $full)
        }
        finally {
            $grad.Dispose()
        }

        Add-LuminousOrb -Graphics $gfx -Cx 280 -Cy 180 -Rx 420 -Ry 260 -Color ([System.Drawing.Color]::FromArgb(170, 186, 156, 255))
        Add-LuminousOrb -Graphics $gfx -Cx 1580 -Cy 160 -Rx 380 -Ry 240 -Color ([System.Drawing.Color]::FromArgb(160, 92, 214, 196))
        Add-LuminousOrb -Graphics $gfx -Cx 980 -Cy 420 -Rx 520 -Ry 220 -Color ([System.Drawing.Color]::FromArgb(120, 255, 236, 196))
        Add-LuminousOrb -Graphics $gfx -Cx 420 -Cy 860 -Rx 460 -Ry 240 -Color ([System.Drawing.Color]::FromArgb(150, 255, 176, 128))
        Add-LuminousOrb -Graphics $gfx -Cx 1500 -Cy 900 -Rx 440 -Ry 230 -Color ([System.Drawing.Color]::FromArgb(145, 255, 168, 196))
        Add-LuminousOrb -Graphics $gfx -Cx 1180 -Cy 640 -Rx 300 -Ry 160 -Color ([System.Drawing.Color]::FromArgb(130, 120, 232, 210))

        $bandBrush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(70, 255, 248, 230))
        try {
            $gfx.FillRectangle($bandBrush, 0, 548, $width, 10)
            $gfx.FillRectangle($bandBrush, 0, 572, $width, 4)
        }
        finally {
            $bandBrush.Dispose()
        }
        $horizonPen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(150, 255, 214, 168), 3)
        try {
            $gfx.DrawLine($horizonPen, 0, 560, $width, 560)
        }
        finally {
            $horizonPen.Dispose()
        }

        $ribbon = New-Object System.Drawing.Drawing2D.GraphicsPath
        try {
            $ribbon.AddBezier(0, 250, 420, 140, 860, 330, 1280, 210)
            $ribbon.AddBezier(1280, 210, 1540, 130, 1760, 280, 1920, 190)
            $ribbonPen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(110, 255, 255, 255), 28)
            try {
                $ribbonPen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
                $ribbonPen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
                $gfx.DrawPath($ribbonPen, $ribbon)
            }
            finally {
                $ribbonPen.Dispose()
            }
        }
        finally {
            $ribbon.Dispose()
        }

        $ribbon2 = New-Object System.Drawing.Drawing2D.GraphicsPath
        try {
            $ribbon2.AddBezier(0, 780, 360, 700, 820, 860, 1240, 740)
            $ribbon2.AddBezier(1240, 740, 1500, 660, 1720, 820, 1920, 760)
            $ribbonPen2 = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(90, 255, 232, 196), 22)
            try {
                $ribbonPen2.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
                $ribbonPen2.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
                $gfx.DrawPath($ribbonPen2, $ribbon2)
            }
            finally {
                $ribbonPen2.Dispose()
            }
        }
        finally {
            $ribbon2.Dispose()
        }
    }
    finally {
        $gfx.Dispose()
    }
    return $bmp
}

function Get-BrowserFrame {
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen
    $bounds = $screen.Bounds
    $work = $screen.WorkingArea
    if ($bounds.Width -ge 1440 -and $bounds.Height -ge 900) {
        $winW = [Math]::Min(1280, $work.Width)
        $winH = [Math]::Min(800, $work.Height)
    }
    else {
        $marginX = 32
        $marginY = 30
        $winW = [Math]::Max(640, $work.Width - (2 * $marginX))
        $winH = [Math]::Max(480, $work.Height - (2 * $marginY))
        $winW = [Math]::Min($winW, $work.Width)
        $winH = [Math]::Min($winH, $work.Height)
    }
    $winX = $work.X + [int][Math]::Floor(($work.Width - $winW) / 2.0)
    $winY = $work.Y + [int][Math]::Floor(($work.Height - $winH) / 2.0)
    return [pscustomobject]@{
        Screen = $bounds
        Work   = $work
        X      = $winX
        Y      = $winY
        Width  = $winW
        Height = $winH
    }
}

function Start-CiBackdrop {
    $script:WallpaperPath = Join-Path $env:TEMP 'gork-ci-wallpaper.bmp'
    Write-CaptureLog "generating deterministic 1920x1080 vibrant wallpaper at $($script:WallpaperPath)"
    $script:WallpaperBitmap = New-CiWallpaperBitmap
    $script:WallpaperBitmap.Save($script:WallpaperPath, [System.Drawing.Imaging.ImageFormat]::Bmp)

    try {
        # SPI_SETDESKWALLPAPER = 0x0014; SPIF_UPDATEINIFILE | SPIF_SENDCHANGE = 0x03.
        $script:WallpaperSpiOk = [GorkUiShotNative]::SystemParametersInfo(0x0014, 0, $script:WallpaperPath, (0x01 -bor 0x02))
        Write-CaptureLog "SystemParametersInfo(SPI_SETDESKWALLPAPER) ok=$($script:WallpaperSpiOk)"
    }
    catch {
        $script:WallpaperSpiOk = $false
        Write-CaptureLog "SystemParametersInfo wallpaper skipped: $($_.Exception.Message)"
    }

    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    Write-CaptureLog ("starting fullscreen wallpaper backdrop {0}x{1} at {2},{3} on STA thread" -f $bounds.Width, $bounds.Height, $bounds.X, $bounds.Y)

    $sync = [hashtable]::Synchronized(@{
            Path   = [string]$script:WallpaperPath
            X      = [int]$bounds.X
            Y      = [int]$bounds.Y
            Width  = [int]$bounds.Width
            Height = [int]$bounds.Height
            Form   = $null
            Image  = $null
            Handle = [int64]0
            Ready  = $false
            Error  = $null
        })
    $script:BackdropSync = $sync

    $runspace = [runspacefactory]::CreateRunspace()
    $runspace.ApartmentState = [System.Threading.ApartmentState]::STA
    $runspace.ThreadOptions = [System.Management.Automation.Runspaces.PSThreadOptions]::ReuseThread
    $runspace.Open()
    $ps = [powershell]::Create()
    $ps.Runspace = $runspace
    [void]$ps.AddScript({
            param($Sync)
            try {
                Add-Type -AssemblyName System.Windows.Forms
                Add-Type -AssemblyName System.Drawing
                $loaded = [System.Drawing.Image]::FromFile($Sync.Path)
                try {
                    $Sync.Image = New-Object System.Drawing.Bitmap $loaded
                }
                finally {
                    $loaded.Dispose()
                }
                $form = New-Object System.Windows.Forms.Form
                $form.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
                $form.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
                $form.TopMost = $false
                $form.ShowInTaskbar = $false
                $form.ControlBox = $false
                $form.MaximizeBox = $false
                $form.MinimizeBox = $false
                $form.ShowIcon = $false
                $form.Text = 'Gork CI Wallpaper Backdrop'
                $form.BackgroundImage = $Sync.Image
                $form.BackgroundImageLayout = [System.Windows.Forms.ImageLayout]::Stretch
                $form.Bounds = New-Object System.Drawing.Rectangle $Sync.X, $Sync.Y, ([Math]::Max(1, $Sync.Width)), ([Math]::Max(1, $Sync.Height))
                $form.Add_Shown({
                        $Sync.Form = $form
                        $Sync.Handle = [int64]$form.Handle
                        $Sync.Ready = $true
                    }.GetNewClosure())
                $Sync.Form = $form
                [System.Windows.Forms.Application]::Run($form)
            }
            catch {
                $Sync.Error = $_.Exception.Message
                $Sync.Ready = $true
            }
        }).AddArgument($sync)

    $script:BackdropRunspace = $runspace
    $script:BackdropPowerShell = $ps
    $script:BackdropHandle = $ps.BeginInvoke()

    $deadline = (Get-Date).AddSeconds(10)
    while (-not $sync.Ready -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 50
    }
    if ($sync.Error) { throw "Wallpaper backdrop failed: $($sync.Error)" }
    if (-not $sync.Ready -or -not $sync.Handle) {
        throw "Wallpaper backdrop form did not become visible"
    }

    $script:BackdropForm = $sync.Form
    $script:BackdropHwnd = [IntPtr]$sync.Handle
    $waitHandle = (Get-Date).AddSeconds(8)
    while ((Get-Date) -lt $waitHandle) {
        try {
            if ($script:BackdropForm -and $script:BackdropForm.IsHandleCreated -and $script:BackdropForm.Visible) { break }
        }
        catch { }
        Start-Sleep -Milliseconds 50
    }
    Send-CiBackdropToBottom
    [void](Minimize-NonBrowserWindows -ProcessId 0)
    Write-CaptureLog ("wallpaper backdrop hwnd={0}" -f [int64]$script:BackdropHwnd)
}

function Send-CiBackdropToBottom {
    if ($script:BackdropHwnd -eq [IntPtr]::Zero) { return }
    try {
        # HWND_BOTTOM = 1; SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
        [void][GorkUiShotNative]::SetWindowPos($script:BackdropHwnd, [IntPtr]1, 0, 0, 0, 0, (0x0001 -bor 0x0002 -bor 0x0010))
    }
    catch { }
}

function Get-CiVisibleConsoleWindows {
    $script:consoleWindows = New-Object System.Collections.Generic.List[object]
    $callback = [GorkUiShotNative+EnumProc]{
        param([IntPtr]$hWnd, [IntPtr]$lParam)
        if (-not [GorkUiShotNative]::IsWindowVisible($hWnd)) { return $true }
        if ([GorkUiShotNative]::IsIconic($hWnd)) { return $true }
        $cls = New-Object System.Text.StringBuilder 256
        [void][GorkUiShotNative]::GetClassName($hWnd, $cls, $cls.Capacity)
        $title = New-Object System.Text.StringBuilder 512
        [void][GorkUiShotNative]::GetWindowText($hWnd, $title, $title.Capacity)
        $className = $cls.ToString()
        $titleText = $title.ToString()
        $consoleLike = $false
        switch ($className) {
            'ConsoleWindowClass' { $consoleLike = $true }
            'CASCADIA_HOSTING_WINDOW_CLASS' { $consoleLike = $true }
            'PseudoConsoleWindow' { $consoleLike = $true }
            'WindowsTerminal' { $consoleLike = $true }
        }
        if (-not $consoleLike) {
            $blob = ('{0} {1}' -f $className, $titleText)
            $consoleLike = [bool]($blob -match '(?i)powershell|pwsh|\bcmd\.exe\b|\bconhost\b|WindowsTerminal|Runner\.Worker|Runner\.Listener|OpenConsole')
        }
        if ($consoleLike) {
            $script:consoleWindows.Add([pscustomobject]@{
                    Hwnd  = $hWnd
                    Class = $className
                    Title = $titleText
                }) | Out-Null
        }
        return $true
    }
    [void][GorkUiShotNative]::EnumWindows($callback, [IntPtr]::Zero)
    return @($script:consoleWindows.ToArray())
}

function Minimize-NonBrowserWindows {
    param([int]$ProcessId = 0)
    $minimized = 0
    try {
        $consoleHwnd = [GorkUiShotNative]::GetConsoleWindow()
        if ($consoleHwnd -ne [IntPtr]::Zero -and [GorkUiShotNative]::IsWindow($consoleHwnd) -and -not [GorkUiShotNative]::IsIconic($consoleHwnd)) {
            [void][GorkUiShotNative]::ShowWindow($consoleHwnd, [GorkUiShotNative]::SW_MINIMIZE)
            $minimized++
        }
    }
    catch { }

    $script:minimizeCount = 0
    $script:minimizeBrowserPid = [uint32]([Math]::Max(0, $ProcessId))
    $script:minimizeBackdrop = $script:BackdropHwnd
    $callback = [GorkUiShotNative+EnumProc]{
        param([IntPtr]$hWnd, [IntPtr]$lParam)
        if ($hWnd -eq [IntPtr]::Zero) { return $true }
        if ($script:minimizeBackdrop -ne [IntPtr]::Zero -and $hWnd -eq $script:minimizeBackdrop) { return $true }
        if (-not [GorkUiShotNative]::IsWindowVisible($hWnd)) { return $true }
        if ([GorkUiShotNative]::IsIconic($hWnd)) { return $true }

        $pidOut = [uint32]0
        [void][GorkUiShotNative]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
        if ($script:minimizeBrowserPid -gt 0 -and $pidOut -eq $script:minimizeBrowserPid) { return $true }

        $owner = [GorkUiShotNative]::GetWindow($hWnd, [GorkUiShotNative]::GW_OWNER)
        if ($owner -ne [IntPtr]::Zero) {
            if ($script:minimizeBackdrop -ne [IntPtr]::Zero -and $owner -eq $script:minimizeBackdrop) { return $true }
            $ownerPid = [uint32]0
            [void][GorkUiShotNative]::GetWindowThreadProcessId($owner, [ref]$ownerPid)
            if ($script:minimizeBrowserPid -gt 0 -and $ownerPid -eq $script:minimizeBrowserPid) { return $true }
        }

        $exStyle = [GorkUiShotNative]::GetWindowLong($hWnd, [GorkUiShotNative]::GWL_EXSTYLE)
        if (($exStyle -band [GorkUiShotNative]::WS_EX_TOOLWINDOW) -ne 0) { return $true }

        $cls = New-Object System.Text.StringBuilder 256
        [void][GorkUiShotNative]::GetClassName($hWnd, $cls, $cls.Capacity)
        $className = $cls.ToString()
        if ($className -eq 'Progman' -or $className -eq 'WorkerW' -or $className -eq 'Shell_TrayWnd' -or $className -eq 'Shell_SecondaryTrayWnd') {
            return $true
        }

        $rect = New-Object GorkUiShotNative+RECT
        if ([GorkUiShotNative]::GetWindowRect($hWnd, [ref]$rect)) {
            $w = $rect.Right - $rect.Left
            $h = $rect.Bottom - $rect.Top
            if ($w -lt 8 -or $h -lt 8) { return $true }
        }

        [void][GorkUiShotNative]::ShowWindow($hWnd, [GorkUiShotNative]::SW_MINIMIZE)
        $script:minimizeCount++
        return $true
    }
    [void][GorkUiShotNative]::EnumWindows($callback, [IntPtr]::Zero)
    $minimized += [int]$script:minimizeCount
    Start-Sleep -Milliseconds 120
    $remaining = @(Get-CiVisibleConsoleWindows)
    Write-CaptureLog ("minimized non-browser windows count={0} remaining_visible_consoles={1}" -f $minimized, $remaining.Count)
    foreach ($win in $remaining) {
        Write-CaptureLog ("visible console still present class={0} title={1} hwnd={2}" -f $win.Class, $win.Title, [int64]$win.Hwnd)
    }
    return $minimized
}

function Get-CiWindowBelow {
    param([IntPtr]$Hwnd)
    if ($Hwnd -eq [IntPtr]::Zero) { return [IntPtr]::Zero }
    return [GorkUiShotNative]::GetWindow($Hwnd, [GorkUiShotNative]::GW_HWNDNEXT)
}

function Write-CiCaptureZOrder {
    param([long]$MainHwnd, [int]$ProcessId)
    $browser = [IntPtr]$MainHwnd
    $below = Get-CiWindowBelow -Hwnd $browser
    $belowClass = ''
    $belowTitle = ''
    if ($below -ne [IntPtr]::Zero) {
        $belowClass = Get-HwndClass -Hwnd $below
        $belowTitle = Get-HwndTitle -Hwnd $below
    }
    $backdropIsBehind = ($script:BackdropHwnd -ne [IntPtr]::Zero -and $below -eq $script:BackdropHwnd)
    $consoles = @(Get-CiVisibleConsoleWindows)
    Write-CaptureLog ("z-order browser={0} below_hwnd={1} below_class={2} below_title={3} backdrop_immediately_behind={4} visible_consoles={5}" -f $MainHwnd, [int64]$below, $belowClass, $belowTitle, $backdropIsBehind, $consoles.Count)

    $overlays = @()
    if ($ProcessId -gt 0) {
        $overlays = @(Get-VisibleProcessWindows -ProcessId $ProcessId | Where-Object { $_.Class -ne 'GorkBrowserWindow' })
    }
    foreach ($ov in $overlays) {
        Write-CaptureLog ("overlay hwnd={0} class={1} title={2}" -f [int64]$ov.Hwnd, $ov.Class, $ov.Title)
    }
}

function Set-CiCaptureStack {
    param(
        [long]$MainHwnd,
        [int]$ProcessId = 0
    )
    if ($MainHwnd -le 0) { return }
    $browserPid = $ProcessId
    if ($browserPid -le 0 -and $script:BrowserProc) {
        try { $browserPid = [int]$script:BrowserProc.Id } catch { $browserPid = 0 }
    }
    [void](Minimize-NonBrowserWindows -ProcessId $browserPid)

    Invoke-FocusWindow -Hwnd $MainHwnd
    $overlays = @()
    if ($browserPid -gt 0) {
        $overlays = @(Get-VisibleProcessWindows -ProcessId $browserPid | Where-Object { $_.Class -ne 'GorkBrowserWindow' })
    }
    foreach ($ov in $overlays) {
        Invoke-FocusWindow -Hwnd ([int64]$ov.Hwnd)
    }

    $browser = [IntPtr]$MainHwnd
    $placeFlags = [GorkUiShotNative]::SWP_NOMOVE -bor [GorkUiShotNative]::SWP_NOSIZE -bor [GorkUiShotNative]::SWP_SHOWWINDOW
    $noActivateFlags = $placeFlags -bor [GorkUiShotNative]::SWP_NOACTIVATE
    [void][GorkUiShotNative]::SetWindowPos($browser, [GorkUiShotNative]::HWND_TOP, 0, 0, 0, 0, $placeFlags)
    foreach ($ov in $overlays) {
        [void][GorkUiShotNative]::SetWindowPos($ov.Hwnd, [GorkUiShotNative]::HWND_TOP, 0, 0, 0, 0, $noActivateFlags)
    }

    if ($script:BackdropHwnd -ne [IntPtr]::Zero) {
        # Insert the fullscreen wallpaper immediately beneath the browser so any
        # leftover console/background HWND cannot sit in the Acrylic sample.
        [void][GorkUiShotNative]::SetWindowPos(
            $script:BackdropHwnd,
            $browser,
            0, 0, 0, 0,
            $noActivateFlags
        )
        [void][GorkUiShotNative]::ShowWindow($script:BackdropHwnd, [GorkUiShotNative]::SW_SHOWNOACTIVATE)
    }

    foreach ($ov in $overlays) {
        [void][GorkUiShotNative]::BringWindowToTop($ov.Hwnd)
        [void][GorkUiShotNative]::SetWindowPos($ov.Hwnd, [GorkUiShotNative]::HWND_TOP, 0, 0, 0, 0, $noActivateFlags)
    }
    if ($overlays.Count -eq 0) {
        Invoke-FocusWindow -Hwnd $MainHwnd
        if ($script:BackdropHwnd -ne [IntPtr]::Zero) {
            [void][GorkUiShotNative]::SetWindowPos(
                $script:BackdropHwnd,
                $browser,
                0, 0, 0, 0,
                $noActivateFlags
            )
        }
    }

    Start-Sleep -Milliseconds 180
    Write-CiCaptureZOrder -MainHwnd $MainHwnd -ProcessId $browserPid
}

function Stop-CiBackdrop {
    Write-CaptureLog "stopping wallpaper backdrop"
    $form = $script:BackdropForm
    if (-not $form -and $script:BackdropSync) { $form = $script:BackdropSync.Form }
    if ($form) {
        try {
            [void]$form.BeginInvoke([Action] { $form.Close() })
        }
        catch { }
    }
    if ($script:BackdropHandle) {
        try { [void]$script:BackdropHandle.AsyncWaitHandle.WaitOne(3000) } catch { }
    }
    if ($script:BackdropPowerShell) {
        try { $script:BackdropPowerShell.Dispose() } catch { }
        $script:BackdropPowerShell = $null
    }
    if ($script:BackdropRunspace) {
        try { $script:BackdropRunspace.Close() } catch { }
        try { $script:BackdropRunspace.Dispose() } catch { }
        $script:BackdropRunspace = $null
    }
    if ($script:BackdropSync -and $script:BackdropSync.Image) {
        try { $script:BackdropSync.Image.Dispose() } catch { }
        $script:BackdropSync.Image = $null
    }
    $script:BackdropForm = $null
    $script:BackdropHwnd = [IntPtr]::Zero
    $script:BackdropHandle = $null
    $script:BackdropSync = $null
    $script:BackdropThread = $null
    if ($script:WallpaperBitmap) {
        try { $script:WallpaperBitmap.Dispose() } catch { }
        $script:WallpaperBitmap = $null
    }
    if ($script:WallpaperPath -and (Test-Path -LiteralPath $script:WallpaperPath)) {
        Remove-Item -Force -LiteralPath $script:WallpaperPath -ErrorAction SilentlyContinue
    }
    $script:WallpaperPath = $null
}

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

function Get-HwndClientScreenRect {
    param([IntPtr]$Hwnd)
    $client = New-Object GorkUiShotNative+RECT
    if (-not [GorkUiShotNative]::GetClientRect($Hwnd, [ref]$client)) {
        return $null
    }
    $origin = New-Object GorkUiShotNative+POINT
    $origin.X = 0
    $origin.Y = 0
    if (-not [GorkUiShotNative]::ClientToScreen($Hwnd, [ref]$origin)) {
        return $null
    }
    return [pscustomobject]@{
        Left   = [int]$origin.X
        Top    = [int]$origin.Y
        Right  = [int]($origin.X + $client.Right)
        Bottom = [int]($origin.Y + $client.Bottom)
        Width  = [int]$client.Right
        Height = [int]$client.Bottom
    }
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
    $setResult = [IntPtr]::Zero
    $set = [GorkUiShotNative]::SendMessageTimeout(
        $edit,
        [GorkUiShotNative]::WM_SETTEXT,
        [IntPtr]::Zero,
        $Url,
        [GorkUiShotNative]::SMTO_ABORTIFHUNG,
        2000,
        [ref]$setResult
    )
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
    Write-CaptureLog "starting local HTTP server on 127.0.0.1:$Port"
    $mainHtml = Get-ShowcaseHtml -Kind 'main'
    $splitHtml = Get-ShowcaseHtml -Kind 'split'
    $stopFlag = Join-Path $env:TEMP ("gork-ui-http-stop-" + [guid]::NewGuid().ToString('N'))
    if (Test-Path -LiteralPath $stopFlag) { Remove-Item -Force -LiteralPath $stopFlag }
    $runspace = [runspacefactory]::CreateRunspace()
    $runspace.Open()
    $ps = [powershell]::Create()
    $ps.Runspace = $runspace
    [void]$ps.AddScript({
            param($Port, $MainHtml, $SplitHtml, $StopFlag)
            $listener = [System.Net.HttpListener]::new()
            $listener.Prefixes.Add("http://127.0.0.1:$Port/")
            $listener.Start()
            try {
                while (-not (Test-Path -LiteralPath $StopFlag)) {
                    $ar = $listener.BeginGetContext($null, $null)
                    while (-not $ar.AsyncWaitHandle.WaitOne(200)) {
                        if (Test-Path -LiteralPath $StopFlag) { return }
                    }
                    if (Test-Path -LiteralPath $StopFlag) { return }
                    $ctx = $listener.EndGetContext($ar)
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
                # Listener closed or stop flag raised.
            }
            finally {
                try { $listener.Close() } catch { }
            }
        }).AddArgument($Port).AddArgument($mainHtml).AddArgument($splitHtml).AddArgument($stopFlag)
    $script:HttpRunspace = $runspace
    $script:HttpPowerShell = $ps
    $script:HttpStopFlag = $stopFlag
    $script:HttpHandle = $ps.BeginInvoke()
    $deadline = (Get-Date).AddSeconds(8)
    while ((Get-Date) -lt $deadline) {
        try {
            $probe = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/" -UseBasicParsing -TimeoutSec 2
            if ($probe.StatusCode -eq 200) {
                Write-CaptureLog "local HTTP server ready on 127.0.0.1:$Port"
                return
            }
        }
        catch {
            Start-Sleep -Milliseconds 150
        }
    }
    throw "Local showcase server on 127.0.0.1:$Port did not become ready"
}

function Stop-ShowcaseServer {
    Write-CaptureLog "stopping local HTTP server"
    if ($script:HttpStopFlag) {
        try { Set-Content -LiteralPath $script:HttpStopFlag -Value 'stop' -Encoding ascii } catch { }
    }
    if ($script:HttpHandle) {
        try { [void]$script:HttpHandle.AsyncWaitHandle.WaitOne(2000) } catch { }
    }
    if ($script:HttpPowerShell) {
        try { $script:HttpPowerShell.Dispose() } catch { }
        $script:HttpPowerShell = $null
    }
    if ($script:HttpRunspace) {
        try { $script:HttpRunspace.Close() } catch { }
        try { $script:HttpRunspace.Dispose() } catch { }
        $script:HttpRunspace = $null
    }
    if ($script:HttpStopFlag -and (Test-Path -LiteralPath $script:HttpStopFlag)) {
        Remove-Item -Force -LiteralPath $script:HttpStopFlag -ErrorAction SilentlyContinue
    }
    $script:HttpHandle = $null
    $script:HttpStopFlag = $null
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
    $stats = [GorkUiShotPixels]::Analyze($Bitmap)
    return [pscustomobject]@{
        width          = [int]$stats.Width
        height         = [int]$stats.Height
        samples        = [int]$stats.Samples
        unique_colors  = [int]$stats.UniqueColors
        dominant_ratio = [double]$stats.DominantRatio
        luminance_mean = [double]$stats.LuminanceMean
        variance       = [double]$stats.Variance
        uniform        = [bool]$stats.Uniform
        blank          = [bool]$stats.Blank
    }
}

function Get-SplitContentRects {
    param([long]$MainHwnd)
    $hwnd = [IntPtr]$MainHwnd
    $window = Get-HwndRect -Hwnd $hwnd
    if (-not $window) { throw "GetWindowRect failed for split-pane analysis" }

    # Liquid Glass sidebar is painted in Direct2D. QA child 1002 stays hidden, so
    # probe its rect without requiring IsWindowVisible. SIDEBAR_EXPANDED_DIP=236;
    # fall back to 260px when the strip HWND cannot be measured.
    $sidebarExpandedDip = 236
    $sidebarFallbackPx = 260
    $sidebarRailDip = 48
    $sidebarMaxDip = 280
    $glassRimDip = 6
    $glassGutterDip = 6
    $viewportHeaderDip = 36
    $splitDividerDip = 6
    $inset = 4

    $client = Get-HwndClientScreenRect -Hwnd $hwnd
    $originX = $window.Left
    $originY = $window.Top
    $frameRight = $window.Right
    $frameBottom = $window.Bottom
    if ($client -and $client.Width -gt 200 -and $client.Height -gt 200) {
        $originX = $client.Left
        $originY = $client.Top
        $frameRight = $client.Right
        $frameBottom = $client.Bottom
    }

    $sidebarWidth = $sidebarExpandedDip
    $probedSidebar = $false
    $strip = [GorkUiShotNative]::GetDlgItem($hwnd, 1002)
    if ($strip -ne [IntPtr]::Zero) {
        $stripRect = Get-HwndRect -Hwnd $strip
        if ($stripRect) {
            $stripWidth = $stripRect.Right - $stripRect.Left
            if ($stripWidth -ge $sidebarRailDip -and $stripWidth -le $sidebarMaxDip) {
                $sidebarWidth = $stripWidth
                $probedSidebar = $true
            }
        }
    }
    if (-not $probedSidebar) {
        $sidebarWidth = $sidebarFallbackPx
    }

    # Painted Liquid Glass card: GLASS_RIM_DIP + sidebar width. The hidden QA
    # strip is laid out at x=0, so its Right edge is origin+sidebarWidth.
    $sidebarRight = $originX + $glassRimDip + $sidebarWidth
    if ($probedSidebar) {
        $stripRect = Get-HwndRect -Hwnd $strip
        if ($stripRect -and $stripRect.Right -gt $originX) {
            $sidebarRight = [Math]::Max($sidebarRight, [int]$stripRect.Right + $glassRimDip)
        }
    }

    # Content starts after the sidebar card plus the glass gutter, matching
    # ChromeLayout::web_content_rect (sidebar.right + GLASS_GUTTER_DIP + 1).
    $contentLeft = $sidebarRight + $glassGutterDip + 1
    $contentTop = $originY + $glassRimDip + $viewportHeaderDip
    $contentRight = $frameRight - $glassRimDip
    $contentBottom = $frameBottom - $glassRimDip
    $contentWidth = [Math]::Max(2, $contentRight - $contentLeft)
    $divider = [Math]::Min($splitDividerDip, [Math]::Max(1, $contentWidth - 2))
    $usable = [Math]::Max(2, $contentWidth - $divider)
    $leftWidth = [int][Math]::Floor($usable / 2.0)
    $dividerLeft = $contentLeft + $leftWidth
    $dividerRight = $dividerLeft + $divider
    return [pscustomobject]@{
        LeftPane = [pscustomobject]@{
            Left   = $contentLeft + $inset
            Top    = $contentTop + $inset
            Right  = [Math]::Max($contentLeft + $inset + 1, $dividerLeft - $inset)
            Bottom = [Math]::Max($contentTop + $inset + 1, $contentBottom - $inset)
        }
        RightPane = [pscustomobject]@{
            Left   = [Math]::Min($contentRight - $inset - 1, $dividerRight + $inset)
            Top    = $contentTop + $inset
            Right  = $contentRight - $inset
            Bottom = [Math]::Max($contentTop + $inset + 1, $contentBottom - $inset)
        }
        SidebarRight = $sidebarRight
        ContentLeft  = $contentLeft
    }
}

function Measure-BitmapPane {
    param(
        [System.Drawing.Bitmap]$Bitmap,
        [int]$OriginX,
        [int]$OriginY,
        $PaneRect,
        [double]$SingleColorThreshold = 0.95
    )
    $x = [Math]::Max(0, $PaneRect.Left - $OriginX)
    $y = [Math]::Max(0, $PaneRect.Top - $OriginY)
    $right = [Math]::Min($Bitmap.Width, $PaneRect.Right - $OriginX)
    $bottom = [Math]::Min($Bitmap.Height, $PaneRect.Bottom - $OriginY)
    $w = [Math]::Max(1, $right - $x)
    $h = [Math]::Max(1, $bottom - $y)
    if (($x + $w) -gt $Bitmap.Width) { $w = [Math]::Max(1, $Bitmap.Width - $x) }
    if (($y + $h) -gt $Bitmap.Height) { $h = [Math]::Max(1, $Bitmap.Height - $y) }
    $cropRect = New-Object System.Drawing.Rectangle $x, $y, $w, $h
    $crop = $Bitmap.Clone($cropRect, $Bitmap.PixelFormat)
    try {
        $stats = Get-BitmapStats -Bitmap $crop
    }
    finally {
        $crop.Dispose()
    }
    $single = ([double]$stats.dominant_ratio -gt $SingleColorThreshold)
    return [ordered]@{
        left            = $PaneRect.Left
        top             = $PaneRect.Top
        width           = [Math]::Max(1, $PaneRect.Right - $PaneRect.Left)
        height          = [Math]::Max(1, $PaneRect.Bottom - $PaneRect.Top)
        unique_colors   = $stats.unique_colors
        dominant_ratio  = $stats.dominant_ratio
        variance        = $stats.variance
        luminance_mean  = $stats.luminance_mean
        single_color    = [bool]$single
        blank           = [bool]($stats.blank -or $single)
    }
}

function Measure-SplitViewPanes {
    param(
        [long]$MainHwnd,
        [string]$PngPath,
        $ShotRecord
    )
    $threshold = 0.95
    $rects = Get-SplitContentRects -MainHwnd $MainHwnd
    $originX = 0
    $originY = 0
    if ($ShotRecord.method -eq 'copyfromscreen' -and $ShotRecord.capture_rect) {
        # Pane crops are screen-space; subtract the capture rect origin so an
        # inset/centered browser window still maps onto the saved PNG.
        $originX = [int]$ShotRecord.capture_rect.left
        $originY = [int]$ShotRecord.capture_rect.top
    }
    else {
        $window = Get-HwndRect -Hwnd ([IntPtr]$MainHwnd)
        if ($window) {
            $originX = $window.Left
            $originY = $window.Top
        }
    }
    $bmp = [System.Drawing.Bitmap]::FromFile($PngPath)
    try {
        $left = Measure-BitmapPane -Bitmap $bmp -OriginX $originX -OriginY $originY -PaneRect $rects.LeftPane -SingleColorThreshold $threshold
        $right = Measure-BitmapPane -Bitmap $bmp -OriginX $originX -OriginY $originY -PaneRect $rects.RightPane -SingleColorThreshold $threshold
    }
    finally {
        $bmp.Dispose()
    }
    $any = [bool]($left.single_color -or $right.single_color -or $left.blank -or $right.blank)
    Write-CaptureLog ("split-view panes left=unique:{0} dominant:{1} variance:{2} single:{3} blank:{4} right=unique:{5} dominant:{6} variance:{7} single:{8} blank:{9}" -f $left.unique_colors, $left.dominant_ratio, $left.variance, $left.single_color, $left.blank, $right.unique_colors, $right.dominant_ratio, $right.variance, $right.single_color, $right.blank)
    return [ordered]@{
        left                      = $left
        right                     = $right
        any_single_color          = $any
        threshold_dominant_ratio  = $threshold
        sidebar_right             = $rects.SidebarRight
        content_left              = $rects.ContentLeft
    }
}

function New-PrintWindowBitmap {
    param([IntPtr]$Hwnd)
    $runspace = [runspacefactory]::CreateRunspace()
    $runspace.Open()
    $ps = [powershell]::Create()
    $ps.Runspace = $runspace
    [void]$ps.AddScript({
            param($HwndValue)
            return [GorkUiShotNative]::CapturePrintWindow([IntPtr]$HwndValue)
        }).AddArgument([int64]$Hwnd)
    $handle = $ps.BeginInvoke()
    $finished = $handle.AsyncWaitHandle.WaitOne(3000)
    if (-not $finished) {
        Write-CaptureLog "PrintWindow timed out after 3s; using a blank placeholder so CopyFromScreen can win"
        try { $ps.Dispose() } catch { }
        try { $runspace.Dispose() } catch { }
        $rect = Get-HwndRect -Hwnd $Hwnd
        $width = 1
        $height = 1
        if ($rect) {
            $width = [Math]::Max(1, $rect.Right - $rect.Left)
            $height = [Math]::Max(1, $rect.Bottom - $rect.Top)
        }
        return (New-Object System.Drawing.Bitmap $width, $height)
    }
    $result = $ps.EndInvoke($handle)
    $ps.Dispose()
    $runspace.Dispose()
    if ($result -and $result.Count -gt 0) { return $result[0] }
    throw "PrintWindow capture returned no bitmap"
}

function Get-CaptureUnionRect {
    param(
        [long]$MainHwnd,
        [int]$ProcessId
    )
    # Capture the full work area so CopyFromScreen includes the vibrant wallpaper
    # border around the inset browser plus DWM Acrylic / Liquid Glass compositing.
    $work = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $left = $work.Left
    $top = $work.Top
    $right = $work.Right
    $bottom = $work.Bottom
    if ($MainHwnd -gt 0) {
        $mainRect = Get-HwndRect -Hwnd ([IntPtr]$MainHwnd)
        if (-not $mainRect) { throw "GetWindowRect failed for main window" }
    }
    if ($ProcessId -gt 0) {
        foreach ($win in (Get-VisibleProcessWindows -ProcessId $ProcessId)) {
            $left = [Math]::Min($left, $win.Rect.Left)
            $top = [Math]::Min($top, $win.Rect.Top)
            $right = [Math]::Max($right, $win.Rect.Right)
            $bottom = [Math]::Max($bottom, $win.Rect.Bottom)
        }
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
    Write-CaptureLog "capturing $View via CopyFromScreen (PrintWindow diagnostic/fallback)"
    Set-CiCaptureStack -MainHwnd $MainHwnd -ProcessId $ProcessId
    Start-Sleep -Milliseconds 250
    $printBmp = New-PrintWindowBitmap -Hwnd ([IntPtr]$MainHwnd)
    $printStats = Get-BitmapStats -Bitmap $printBmp
    Write-CaptureLog ("PrintWindow stats {0}: {1}x{2} unique={3} variance={4} blank={5}" -f $View, $printStats.width, $printStats.height, $printStats.unique_colors, $printStats.variance, $printStats.blank)
    $union = Get-CaptureUnionRect -MainHwnd $MainHwnd -ProcessId $ProcessId
    $copyBmp = New-CopyFromScreenBitmap -Union $union
    $copyStats = Get-BitmapStats -Bitmap $copyBmp
    $fg = [GorkUiShotNative]::GetForegroundWindow()
    $fgPid = [uint32]0
    [void][GorkUiShotNative]::GetWindowThreadProcessId($fg, [ref]$fgPid)
    $isForeground = ([int]$fgPid -eq $ProcessId)

    $overlayVisible = $false
    foreach ($win in (Get-VisibleProcessWindows -ProcessId $ProcessId)) {
        if ($win.Class -ne 'GorkBrowserWindow') { $overlayVisible = $true; break }
    }
    Write-CaptureLog ("CopyFromScreen stats {0}: {1}x{2} unique={3} variance={4} blank={5} overlay={6}" -f $View, $copyStats.width, $copyStats.height, $copyStats.unique_colors, $copyStats.variance, $copyStats.blank, $overlayVisible)
    # Prefer CopyFromScreen for every view: PrintWindow does not capture DWM
    # Acrylic / Liquid Glass compositing over the wallpaper behind the window.
    $preferCopy = -not $copyStats.blank

    $method = 'printwindow'
    $chosen = $printBmp
    $stats = $printStats
    if ($preferCopy) {
        $method = 'copyfromscreen'
        $chosen = $copyBmp
        $stats = $copyStats
    }
    elseif ($printStats.blank -and -not $copyStats.blank) {
        $method = 'copyfromscreen'
        $chosen = $copyBmp
        $stats = $copyStats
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
    Write-CaptureLog ("saved {0} method={1} {2}x{3} bytes={4} unique={5} variance={6} uniform={7}" -f $record.file, $method, $stats.width, $stats.height, $bytes, $stats.unique_colors, $stats.variance, $stats.uniform)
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

function Get-MouseLParam {
    param([int]$X, [int]$Y)
    $packed = ((($Y -band 0xFFFF) -shl 16) -bor ($X -band 0xFFFF))
    return [IntPtr]$packed
}

function Send-WindowMouseMove {
    param([long]$Hwnd, [int]$ScreenX, [int]$ScreenY)
    if ($Hwnd -le 0) { return }
    $pt = New-Object GorkUiShotNative+POINT
    $pt.X = $ScreenX
    $pt.Y = $ScreenY
    if (-not [GorkUiShotNative]::ScreenToClient([IntPtr]$Hwnd, [ref]$pt)) {
        return
    }
    $lparam = Get-MouseLParam -X $pt.X -Y $pt.Y
    [void][GorkUiShotNative]::PostMessage([IntPtr]$Hwnd, [GorkUiShotNative]::WM_MOUSEMOVE, [IntPtr]::Zero, $lparam)
}

function Move-CiCursor {
    param(
        [long]$Hwnd,
        [int]$ScreenX,
        [int]$ScreenY,
        [int]$ProcessId = 0
    )
    [void][GorkUiShotNative]::SetCursorPos($ScreenX, $ScreenY)
    # Relative nudges make Win32 emit WM_MOUSEMOVE even when no physical mouse is present.
    [GorkUiShotNative]::mouse_event([GorkUiShotNative]::MOUSEEVENTF_MOVE, 1, 0, 0, [UIntPtr]::Zero)
    [GorkUiShotNative]::mouse_event([GorkUiShotNative]::MOUSEEVENTF_MOVE, [uint32]4294967295, 0, 0, [UIntPtr]::Zero)
    [void][GorkUiShotNative]::SetCursorPos($ScreenX, $ScreenY)
    Send-WindowMouseMove -Hwnd $Hwnd -ScreenX $ScreenX -ScreenY $ScreenY
    if ($ProcessId -gt 0) {
        foreach ($win in (Get-VisibleProcessWindows -ProcessId $ProcessId)) {
            if ($win.Class -eq 'GorkCompactEdgeSensor' -or $win.Class -eq 'GorkCompactSidebar') {
                Send-WindowMouseMove -Hwnd ([int64]$win.Hwnd) -ScreenX $ScreenX -ScreenY $ScreenY
            }
        }
    }
    $cursor = New-Object GorkUiShotNative+POINT
    if ([GorkUiShotNative]::GetCursorPos([ref]$cursor)) {
        Write-CaptureLog ("cursor at {0},{1} requested {2},{3}" -f $cursor.X, $cursor.Y, $ScreenX, $ScreenY)
    }
}

function Move-CiCursorToWindowCenter {
    param([long]$Hwnd, [int]$ProcessId = 0)
    $rect = Get-HwndRect -Hwnd ([IntPtr]$Hwnd)
    if (-not $rect) { return }
    $cx = [int][Math]::Floor(($rect.Left + $rect.Right) / 2.0)
    $cy = [int][Math]::Floor(($rect.Top + $rect.Bottom) / 2.0)
    Move-CiCursor -Hwnd $Hwnd -ScreenX $cx -ScreenY $cy -ProcessId $ProcessId
}

function Move-CiCursorToCompactEdge {
    param([long]$Hwnd, [int]$ProcessId = 0)
    $rect = Get-HwndRect -Hwnd ([IntPtr]$Hwnd)
    if (-not $rect) { throw "GetWindowRect failed before Compact Mode hover" }
    $screenX = [int]$rect.Left + 3
    $screenY = [int]$rect.Top + 200
    if ($screenY -ge $rect.Bottom) {
        $screenY = [int][Math]::Floor(($rect.Top + $rect.Bottom) / 2.0)
    }
    Move-CiCursor -Hwnd $Hwnd -ScreenX $screenX -ScreenY $screenY -ProcessId $ProcessId
}

function Toggle-CompactMode {
    param([long]$Hwnd)
    Invoke-FocusWindow -Hwnd $Hwnd
    # ACCEL_COMPACT=2013 is the same command Ctrl+Alt+C raises through TranslateAccelerator.
    Send-AccelCommand -Hwnd $Hwnd -AccelId 2013
    Start-Sleep -Milliseconds 400
}

function Open-CompactMode {
    param([long]$Hwnd, [int]$ProcessId)
    Toggle-CompactMode -Hwnd $Hwnd
    $sensor = Wait-WindowClass -ClassName 'GorkCompactEdgeSensor' -ProcessId $ProcessId -TimeoutSec 3
    if (-not $sensor) {
        Invoke-FocusWindow -Hwnd $Hwnd
        Send-KeyChord -Modifiers @([GorkUiShotNative]::VK_CONTROL, [GorkUiShotNative]::VK_MENU) -Vk ([GorkUiShotNative]::VK_C)
        $sensor = Wait-WindowClass -ClassName 'GorkCompactEdgeSensor' -ProcessId $ProcessId -TimeoutSec 3
    }
    if (-not $sensor) {
        Invoke-FocusWindow -Hwnd $Hwnd
        Send-AccelCommand -Hwnd $Hwnd -AccelId 5107
        $sensor = Wait-WindowClass -ClassName 'GorkCompactEdgeSensor' -ProcessId $ProcessId -TimeoutSec 3
    }
    return $sensor
}

function Close-CompactMode {
    param([long]$Hwnd, [int]$ProcessId)
    $sensor = Find-ProcessWindowByClass -ClassName 'GorkCompactEdgeSensor' -ProcessId $ProcessId -TimeoutSec 1
    if (-not $sensor) { return }
    Toggle-CompactMode -Hwnd $Hwnd
    Start-Sleep -Milliseconds 300
    if (Find-ProcessWindowByClass -ClassName 'GorkCompactEdgeSensor' -ProcessId $ProcessId -TimeoutSec 1) {
        Invoke-FocusWindow -Hwnd $Hwnd
        Send-KeyChord -Modifiers @([GorkUiShotNative]::VK_CONTROL, [GorkUiShotNative]::VK_MENU) -Vk ([GorkUiShotNative]::VK_C)
        Start-Sleep -Milliseconds 300
    }
}

function Restore-ShowcaseMainPage {
    param(
        [long]$Hwnd,
        [int]$ProcessId,
        [string]$MainUrl
    )
    Write-CaptureLog "restoring local showcase page before Compact Mode captures"
    Send-Escape -Hwnd $Hwnd
    Start-Sleep -Milliseconds 250
    if (Find-ProcessWindowByClass -ClassName 'GorkPasswordsDropdown' -ProcessId $ProcessId -TimeoutSec 1) {
        Send-Escape -Hwnd $Hwnd
    }
    if (Find-ProcessWindowByClass -ClassName 'GorkAskGorkDropdown' -ProcessId $ProcessId -TimeoutSec 1) {
        Send-Escape -Hwnd $Hwnd
    }
    Close-SettingsWindow -ProcessId $ProcessId -MainHwnd $Hwnd
    Close-CompactMode -Hwnd $Hwnd -ProcessId $ProcessId
    if (-not (Set-OmnibarUrl -Hwnd $Hwnd -Url $MainUrl)) {
        throw "Could not navigate back to the local showcase page $MainUrl"
    }
    Start-Sleep -Seconds 4
    Invoke-FocusWindow -Hwnd $Hwnd
    Move-CiCursorToWindowCenter -Hwnd $Hwnd -ProcessId $ProcessId
    Start-Sleep -Milliseconds 200
}

function Read-BrowserLogLines {
    param([string]$Path)
    if (-not $Path -or -not (Test-Path -LiteralPath $Path)) { return @() }
    try {
        return @(Get-Content -LiteralPath $Path -ErrorAction Stop)
    }
    catch {
        Start-Sleep -Milliseconds 200
        try { return @(Get-Content -LiteralPath $Path -ErrorAction Stop) }
        catch { return @() }
    }
}

function Write-SplitViewDiagLogs {
    $lines = @()
    $lines += @(Read-BrowserLogLines -Path $script:BrowserStderrLog)
    $lines += @(Read-BrowserLogLines -Path $script:BrowserStdoutLog)
    $diag = @($lines | Where-Object { $_ -match 'qa-split' })
    if ($diag.Count -eq 0) {
        Write-CaptureLog "split-view-diag: no qa-split HWND diagnostic lines yet"
        return
    }
    foreach ($line in $diag) {
        Write-CaptureLog ("split-view-diag: {0}" -f $line.Trim())
    }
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
        $req.Timeout = 5000
        $req.ReadWriteTimeout = 5000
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
if (-not $FailOnBlankSplitPane -and $env:GORK_FAIL_ON_BLANK_SPLIT_PANE -match '^(1|true|yes|on)$') {
    $FailOnBlankSplitPane = $true
}

if (Test-Path -LiteralPath $OutDir) {
    Get-ChildItem -LiteralPath $OutDir -Force | Remove-Item -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$frame = Get-BrowserFrame
$work = $frame.Work
$winX = [int]$frame.X
$winY = [int]$frame.Y
$winW = [int]$frame.Width
$winH = [int]$frame.Height

$profile = Join-Path $env:TEMP ("gork-ui-shot-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $profile | Out-Null

$httpsUrl = 'https://example.com/'
Write-CaptureLog "checking HTTPS reachability for $httpsUrl (5s timeout)"
$httpsReachable = Test-HttpsReachable -Url $httpsUrl
Write-CaptureLog "HTTPS reachable=$httpsReachable"
$vaultPath = $null
$vaultSeeded = $false
try {
    Write-CaptureLog "seeding demo password vault"
    $vaultPath = Write-DemoPasswordVault -UserDataDir $profile -HttpsUrl $httpsUrl
    $vaultSeeded = Test-Path -LiteralPath $vaultPath
    Write-CaptureLog "vault seeded=$vaultSeeded"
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
    window         = @{ x = $winX; y = $winY; width = $winW; height = $winH; work_area = "$($work.Width)x$($work.Height)"; screen = "$($frame.Screen.Width)x$($frame.Screen.Height)" }
    backdrop       = @{
        wallpaper      = 'generated-1920x1080-bmp'
        spi_wallpaper  = $false
        fullscreen     = $true
        capture        = 'work-area-copyfromscreen'
    }
    dwm            = $null
    triggers       = @{
        ask_gork  = 'Ctrl+Shift+A / WM_COMMAND ACCEL_ASK_GORK=2024, fallback ASK_GORK_BUTTON=1032; class GorkAskGorkDropdown'
        settings  = 'WM_COMMAND SETTINGS_BUTTON=1018; class GorkSettingsWindow (no accelerator in shell/src/app.rs)'
        split     = 'Ctrl+Alt+S / WM_COMMAND ACCEL_SPLIT=2018; toggle_split_view creates a partner tab if needed'
        passwords = 'Ctrl+Shift+P / WM_COMMAND ACCEL_PASSWORDS=2010; class GorkPasswordsDropdown; rows require HTTPS + vault match'
        compact   = 'Ctrl+Alt+C / WM_COMMAND ACCEL_COMPACT=2013, fallback menu 5107; hover uses SetCursorPos + WM_MOUSEMOVE; classes GorkCompactEdgeSensor / GorkCompactSidebar'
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
    Write-CaptureLog "capture start exe=$Exe out=$OutDir window=${winW}x${winH} at ${winX},${winY}"
    $manifest.dwm = Enable-CiDwmAcrylic
    Start-CiBackdrop
    $manifest.backdrop.spi_wallpaper = [bool]$script:WallpaperSpiOk
    Start-ShowcaseServer -Port $port

    Write-CaptureLog "launching browser $mainUrl"
    $script:BrowserStdoutLog = Join-Path $env:TEMP ("gork-ui-stdout-" + [guid]::NewGuid().ToString('N') + ".log")
    $script:BrowserStderrLog = Join-Path $env:TEMP ("gork-ui-stderr-" + [guid]::NewGuid().ToString('N') + ".log")
    # WindowStyle cannot be combined with stdout/stderr redirection on Windows PowerShell 5.1.
    # --qa-mode writes qa-split HWND diagnostics to stderr; capture them for the CI job log.
    $start = @{
        FilePath               = $Exe
        WorkingDirectory       = (Split-Path -Parent $Exe)
        ArgumentList           = @('--qa-mode', "--user-data-dir=$profile", $mainUrl)
        PassThru               = $true
        RedirectStandardOutput = $script:BrowserStdoutLog
        RedirectStandardError  = $script:BrowserStderrLog
    }
    $script:BrowserProc = Start-Process @start
    try { $null = $script:BrowserProc.Handle } catch { }
    Write-CaptureLog "browser pid=$($script:BrowserProc.Id)"

    Write-CaptureLog "waiting for main window"
    $hwnd = Find-ProcessMainWindow -ProcessId $script:BrowserProc.Id -TimeoutSec 30
    if (-not $hwnd) { throw "Gork Browser main window did not appear" }
    $script:MainHwnd = $hwnd
    Write-CaptureLog "main hwnd=$hwnd"

    Write-CaptureLog "sizing and focusing main window"
    [void](Minimize-NonBrowserWindows -ProcessId $script:BrowserProc.Id)
    [void][GorkUiShotNative]::MoveWindow([IntPtr]$hwnd, $winX, $winY, $winW, $winH, $true)
    Set-CiCaptureStack -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id
    Write-CaptureLog "waiting for WebKitWebProcess render"
    $webkitReady = Wait-WebKitRender -ProcessId $script:BrowserProc.Id -TimeoutSec 20
    $manifest.webkit_webprocess = [bool]$webkitReady
    Write-CaptureLog "webkit_webprocess=$webkitReady"
    if (-not $webkitReady) {
        Write-Warning "WebKitWebProcess.exe was not observed; capturing anyway after the render wait."
    }
    Start-Sleep -Seconds 1

    Write-CaptureLog "view 01-main-page begin"
    $shot1 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '01-main-page.png') -View 'main-page'
    [void]$manifest.shots.Add($shot1)
    Write-CaptureLog "view 01-main-page end"

    Write-CaptureLog "view 02-ask-gork begin"
    $ask = Open-AskGork -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    if (-not $ask) { throw "Ask Gork dropdown (GorkAskGorkDropdown) did not open via Ctrl+Shift+A / WM_COMMAND 2024" }
    Start-Sleep -Milliseconds 500
    $shot2 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '02-ask-gork.png') -View 'ask-gork'
    [void]$manifest.shots.Add($shot2)
    Write-CaptureLog "dismissing Ask Gork"
    Send-Escape -Hwnd $hwnd
    Start-Sleep -Milliseconds 300
    if (Find-ProcessWindowByClass -ClassName 'GorkAskGorkDropdown' -ProcessId $script:BrowserProc.Id -TimeoutSec 1) {
        Send-Escape -Hwnd $ask
    }
    Write-CaptureLog "view 02-ask-gork end"

    Write-CaptureLog "view 03-settings begin"
    $settings = Open-Settings -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    if (-not $settings) { throw "Settings window (GorkSettingsWindow) did not open via SETTINGS_BUTTON=1018" }
    $settingsH = [Math]::Min(740, [Math]::Max(480, $work.Height - 16))
    $settingsW = [Math]::Min(480, [Math]::Max(360, $work.Width - 24))
    $settingsX = [Math]::Max(0, $work.Width - $settingsW - 12)
    [void][GorkUiShotNative]::MoveWindow([IntPtr]$settings, $settingsX, 8, $settingsW, $settingsH, $true)
    Start-Sleep -Milliseconds 800
    $shot3 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '03-settings.png') -View 'settings'
    [void]$manifest.shots.Add($shot3)
    Write-CaptureLog "closing Settings"
    Close-SettingsWindow -ProcessId $script:BrowserProc.Id -MainHwnd $hwnd
    Write-CaptureLog "view 03-settings end"

    Write-CaptureLog "view 04-split-view begin"
    Open-NewTab -Hwnd $hwnd
    Start-Sleep -Milliseconds 400
    if (-not (Set-OmnibarUrl -Hwnd $hwnd -Url $splitUrl)) {
        throw "Could not navigate the second tab to $splitUrl"
    }
    Start-Sleep -Seconds 4
    Open-SplitView -Hwnd $hwnd
    Start-Sleep -Seconds 5
    Write-SplitViewDiagLogs
    $splitPng = Join-Path $OutDir '04-split-view.png'
    $shot4 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath $splitPng -View 'split-view'
    $shot4.split_panes = Measure-SplitViewPanes -MainHwnd $hwnd -PngPath $splitPng -ShotRecord $shot4
    if ($shot4.split_panes.any_single_color) {
        Write-CaptureLog "WARNING: Split View has a blank or single-color pane; Phase 5a tracks the left-pane paint bug"
        if ($FailOnBlankSplitPane) {
            throw "Split View pane is blank or single-color (FailOnBlankSplitPane)"
        }
    }
    [void]$manifest.shots.Add($shot4)
    Write-SplitViewDiagLogs
    Open-SplitView -Hwnd $hwnd
    Start-Sleep -Milliseconds 400
    Write-CaptureLog "view 04-split-view end"

    Write-CaptureLog "view 05-passwords begin"
    $passwordNote = $manifest.passwords.note
    if ($httpsReachable) {
        Write-CaptureLog "navigating to $httpsUrl for Passwords"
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
    Write-CaptureLog "view 05-passwords end"

    Restore-ShowcaseMainPage -Hwnd $hwnd -ProcessId $script:BrowserProc.Id -MainUrl $mainUrl

    Write-CaptureLog "view 06-compact-mode begin"
    $compact = Open-CompactMode -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    if (-not $compact) { throw "Compact Mode edge sensor (GorkCompactEdgeSensor) did not appear via Ctrl+Alt+C / WM_COMMAND 2013" }
    # Park the cursor away from the 4 DIP edge so suppress_initial_hover clears
    # and 06-compact-mode.png shows Compact Mode with the sidebar hidden.
    Move-CiCursorToWindowCenter -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    Start-Sleep -Milliseconds 500
    Set-CiCaptureStack -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id
    $shot6 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '06-compact-mode.png') -View 'compact-mode'
    [void]$manifest.shots.Add($shot6)
    Write-CaptureLog "view 06-compact-mode end"

    Write-CaptureLog "view 07-compact-hover begin"
    Invoke-FocusWindow -Hwnd $hwnd
    Move-CiCursorToCompactEdge -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    Start-Sleep -Milliseconds 500
    $hoverSidebar = Wait-WindowClass -ClassName 'GorkCompactSidebar' -ProcessId $script:BrowserProc.Id -TimeoutSec 3
    if (-not $hoverSidebar) {
        Move-CiCursorToCompactEdge -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
        Start-Sleep -Milliseconds 500
        $hoverSidebar = Wait-WindowClass -ClassName 'GorkCompactSidebar' -ProcessId $script:BrowserProc.Id -TimeoutSec 3
    }
    if (-not $hoverSidebar) { throw "Compact Mode floating sidebar (GorkCompactSidebar) did not appear after left-edge hover" }
    $shot7 = Save-UiScreenshot -MainHwnd $hwnd -ProcessId $script:BrowserProc.Id -OutPath (Join-Path $OutDir '07-compact-hover.png') -View 'compact-hover'
    [void]$manifest.shots.Add($shot7)
    Move-CiCursorToWindowCenter -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    Start-Sleep -Milliseconds 300
    Close-CompactMode -Hwnd $hwnd -ProcessId $script:BrowserProc.Id
    Write-CaptureLog "view 07-compact-hover end"

    $manifest.ok = $true
    $manifest.shots = @($manifest.shots.ToArray())
    ($manifest | ConvertTo-Json -Depth 8) | Set-Content -Path (Join-Path $OutDir 'manifest.json') -Encoding utf8
    Write-CaptureLog "wrote $(Join-Path $OutDir 'manifest.json')"
    Get-ChildItem -LiteralPath $OutDir | ForEach-Object { Write-CaptureLog $_.FullName }
}
catch {
    Write-CaptureLog "capture failed: $($_.Exception.Message)"
    Write-CaptureLog $_.ScriptStackTrace
    $manifest.ok = $false
    $manifest.error = $_.Exception.Message
    if ($script:DwmCaptureState) { $manifest.dwm = $script:DwmCaptureState }
    if ($manifest.shots -is [System.Collections.IList] -and $manifest.shots.GetType().IsGenericType) {
        $manifest.shots = @($manifest.shots.ToArray())
    }
    try {
        ($manifest | ConvertTo-Json -Depth 8) | Set-Content -Path (Join-Path $OutDir 'manifest.json') -Encoding utf8
    }
    catch { }
    throw
}
finally {
    Write-CaptureLog "cleanup begin"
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
    foreach ($logPath in @($script:BrowserStdoutLog, $script:BrowserStderrLog)) {
        if ($logPath -and (Test-Path -LiteralPath $logPath)) {
            Remove-Item -Force -LiteralPath $logPath -ErrorAction SilentlyContinue
        }
    }
    $script:BrowserStdoutLog = $null
    $script:BrowserStderrLog = $null
    Stop-ShowcaseServer
    Stop-CiBackdrop
    Restore-CiDwmAcrylic
    if (Test-Path -LiteralPath $profile) {
        Remove-Item -Recurse -Force -LiteralPath $profile -ErrorAction SilentlyContinue
    }
    Write-CaptureLog "cleanup end"
}
