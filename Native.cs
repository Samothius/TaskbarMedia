using System.Runtime.InteropServices;
using System.Text;
using System.Collections.Generic;

namespace TaskbarMedia;

internal static class Native
{
    public const int GWL_EXSTYLE = -20;
    public const int WS_EX_TOOLWINDOW = 0x00000080;
    public const int WS_EX_NOACTIVATE = 0x08000000;

    public static readonly IntPtr HWND_TOPMOST = new(-1);
    public const uint SWP_NOACTIVATE = 0x0010;
    public const uint SWP_SHOWWINDOW = 0x0040;
    public const uint SWP_NOOWNERZORDER = 0x0200;
    public const uint SWP_NOSIZE = 0x0001;
    public const uint SWP_NOMOVE = 0x0002;
    public const uint SWP_NOZORDER = 0x0004;

    public const int WM_MOUSEACTIVATE = 0x0021;
    public const int WM_WINDOWPOSCHANGING = 0x0046;
    public const int MA_NOACTIVATE = 3;

    public const int ABM_GETSTATE = 0x00000004;
    public const int ABS_AUTOHIDE = 0x0000001;

    public const uint MONITOR_DEFAULTTONEAREST = 2;
    public const uint GA_ROOT = 2;

    public const int VK_LBUTTON = 0x01;
    public const int VK_RBUTTON = 0x02;
    public const int VK_ESCAPE = 0x1B;

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT
    {
        public int Left, Top, Right, Bottom;
        public int Width => Right - Left;
        public int Height => Bottom - Top;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X, Y; }

    [StructLayout(LayoutKind.Sequential)]
    public struct APPBARDATA
    {
        public int cbSize;
        public IntPtr hWnd;
        public uint uCallbackMessage;
        public uint uEdge;
        public RECT rc;
        public IntPtr lParam;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MONITORINFO { public int cbSize; public RECT rcMonitor; public RECT rcWork; public uint dwFlags; }

    [StructLayout(LayoutKind.Sequential)]
    public struct WINDOWPOS
    {
        public IntPtr hwnd, hwndInsertAfter;
        public int x, y, cx, cy;
        public uint flags;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindWindowW(string? cls, string? title);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string? cls, string? title);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr hWnd);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);

    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")]
    private static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int index);

    [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW")]
    private static extern IntPtr SetWindowLongPtr(IntPtr hWnd, int index, IntPtr value);

    [DllImport("shell32.dll")]
    public static extern IntPtr SHAppBarMessage(int msg, ref APPBARDATA data);

    [DllImport("user32.dll")]
    public static extern IntPtr MonitorFromWindow(IntPtr hWnd, uint flags);

    [DllImport("user32.dll")]
    public static extern bool GetMonitorInfoW(IntPtr monitor, ref MONITORINFO info);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassNameW(IntPtr hWnd, StringBuilder buffer, int max);

    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);

    [DllImport("user32.dll")]
    public static extern IntPtr GetAncestor(IntPtr hWnd, uint flags);

    [DllImport("user32.dll")]
    public static extern IntPtr WindowFromPoint(POINT pt);

    [DllImport("user32.dll")]
    public static extern bool GetCursorPos(out POINT pt);

    [DllImport("user32.dll")]
    public static extern short GetAsyncKeyState(int vk);

    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();

    // ---- low-level mouse hook (dismiss flyouts on outside click) ------------
    public const int WH_MOUSE_LL = 14;
    public const int WM_LBUTTONDOWN = 0x0201;
    public const int WM_RBUTTONDOWN = 0x0204;

    [StructLayout(LayoutKind.Sequential)]
    public struct MSLLHOOKSTRUCT { public POINT pt; public uint mouseData; public uint flags; public uint time; public IntPtr dwExtraInfo; }

    public delegate IntPtr LowLevelMouseProc(int nCode, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr SetWindowsHookExW(int idHook, LowLevelMouseProc lpfn, IntPtr hMod, uint dwThreadId);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool UnhookWindowsHookEx(IntPtr hhk);

    [DllImport("user32.dll")]
    public static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr GetModuleHandleW(string? moduleName);

    public static void MakeToolWindowNoActivate(IntPtr hwnd)
    {
        var style = GetWindowLongPtr(hwnd, GWL_EXSTYLE).ToInt64();
        style |= WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        SetWindowLongPtr(hwnd, GWL_EXSTYLE, new IntPtr(style));
    }

    /// <summary>Keeps the window above the taskbar without activating it.</summary>
    public static void KeepTopmost(IntPtr hwnd)
    {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE | SWP_NOOWNERZORDER);
    }

    public sealed class TaskbarInfo
    {
        public IntPtr Hwnd;
        public RECT Bar;
        public RECT Tray;
        public bool Primary;
        public RECT Monitor;
    }

    public delegate bool EnumWindowsProc(IntPtr hwnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc proc, IntPtr lParam);

    /// <summary>
    /// Every visible taskbar, primary and secondary. The tray edge is the notification area for the
    /// primary bar (TrayNotifyWnd) and the clock button for secondary bars on Windows 10.
    /// </summary>
    public static List<TaskbarInfo> GetTaskbars()
    {
        var result = new List<TaskbarInfo>();
        EnumWindows((h, _) =>
        {
            var sb = new StringBuilder(64);
            GetClassNameW(h, sb, sb.Capacity);
            var cls = sb.ToString();
            bool primary = cls == "Shell_TrayWnd";
            if (!primary && cls != "Shell_SecondaryTrayWnd") return true;
            if (!IsWindowVisible(h)) return true;
            if (!GetWindowRect(h, out var bar) || bar.Width <= 0 || bar.Height <= 0) return true;

            var tray = default(RECT);
            var hTray = FindWindowExW(h, IntPtr.Zero, "TrayNotifyWnd", null);
            if (hTray == IntPtr.Zero) hTray = FindWindowExW(h, IntPtr.Zero, "ClockButton", null);
            if (hTray == IntPtr.Zero) hTray = FindWindowExW(h, IntPtr.Zero, "TopLevelWindowForOverflowXamlIsland", null);
            if (hTray != IntPtr.Zero && GetWindowRect(hTray, out tray) && tray.Width > 0 && tray.Height > 0)
            {
                // use as is
            }
            else
            {
                tray = bar;
                tray.Left = bar.Right - (primary ? 320 : 72);
            }

            var mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
            var mi = new MONITORINFO { cbSize = Marshal.SizeOf<MONITORINFO>() };
            RECT monRect = bar;
            if (GetMonitorInfoW(mon, ref mi)) monRect = mi.rcMonitor;

            result.Add(new TaskbarInfo { Hwnd = h, Bar = bar, Tray = tray, Primary = primary, Monitor = monRect });
            return true;
        }, IntPtr.Zero);
        return result;
    }

    /// <summary>First taskbar (primary preferred) whose rect satisfies the predicate.</summary>
    public static TaskbarInfo? FindTaskbar(System.Predicate<TaskbarInfo> match)
    {
        var bars = GetTaskbars();
        foreach (var b in bars) if (b.Primary && match(b)) return b;
        foreach (var b in bars) if (match(b)) return b;
        return bars.Count > 0 ? bars[0] : null;
    }

    /// <summary>Toggle the no-activate style (needed when showing native menus / pickers).</summary>
    public static void SetNoActivate(IntPtr hwnd, bool noActivate)
    {
        var style = GetWindowLongPtr(hwnd, GWL_EXSTYLE).ToInt64();
        if (noActivate) style |= WS_EX_NOACTIVATE;
        else style &= ~(long)WS_EX_NOACTIVATE;
        SetWindowLongPtr(hwnd, GWL_EXSTYLE, new IntPtr(style));
    }

    /// <summary>Physical-pixel rect of the primary taskbar, plus the left edge of the notification area.</summary>
    public static bool TryGetTaskbarGeometry(out RECT taskbar, out RECT tray, out bool autoHide)
    {
        taskbar = default; tray = default; autoHide = false;

        var hTaskbar = FindWindowW("Shell_TrayWnd", null);
        if (hTaskbar == IntPtr.Zero) return false;
        if (!GetWindowRect(hTaskbar, out taskbar)) return false;

        var abd = new APPBARDATA { cbSize = Marshal.SizeOf<APPBARDATA>() };
        var state = SHAppBarMessage(ABM_GETSTATE, ref abd).ToInt64();
        autoHide = (state & ABS_AUTOHIDE) != 0;

        var hTray = FindWindowExW(hTaskbar, IntPtr.Zero, "TrayNotifyWnd", null);
        if (hTray == IntPtr.Zero)
            hTray = FindWindowExW(hTaskbar, IntPtr.Zero, "TopLevelWindowForOverflowXamlIsland", null);

        if (hTray != IntPtr.Zero && GetWindowRect(hTray, out tray) && tray.Width > 0) return true;

        tray = taskbar;
        tray.Left = taskbar.Right - 320;
        return true;
    }

    private static bool IsShellWindow(IntPtr hwnd)
    {
        // Explorer (taskbar, desktop, Start) owns the shell windows; no string allocation needed.
        var shell = FindWindowW("Shell_TrayWnd", null);
        if (shell == IntPtr.Zero) return false;
        GetWindowThreadProcessId(shell, out uint shellPid);
        GetWindowThreadProcessId(hwnd, out uint pid);
        return pid == shellPid;
    }

    /// <summary>
    /// True when a fullscreen app (a game, a borderless video, ...) covers the screen the taskbar is on.
    /// Checked two ways: the foreground window covers its monitor edge-to-edge, or the taskbar itself
    /// is buried under a foreign window at a point that should belong to the tray.
    /// </summary>
    public static bool IsFullscreenAppActive(IntPtr ownHwnd)
    {
        var hTaskbar = FindWindowW("Shell_TrayWnd", null);

        // 1) Foreground window fills its monitor and is not the shell.
        var fg = GetForegroundWindow();
        if (fg != IntPtr.Zero && fg != ownHwnd && fg != hTaskbar)
        {
            GetWindowThreadProcessId(fg, out uint fgPid);
            GetWindowThreadProcessId(ownHwnd, out uint ownPid);
            if (fgPid != ownPid)
            {
                var root = GetAncestor(fg, GA_ROOT);
                if (!IsShellWindow(root) && GetWindowRect(root, out var r))
                {
                    var monitor = MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST);
                    var mi = new MONITORINFO { cbSize = Marshal.SizeOf<MONITORINFO>() };
                    if (GetMonitorInfoW(monitor, ref mi))
                    {
                        var scr = mi.rcMonitor;
                        bool covers = r.Left <= scr.Left && r.Top <= scr.Top &&
                                      r.Right >= scr.Right && r.Bottom >= scr.Bottom;
                        // A window exactly matching the full monitor is fullscreen, not just maximized
                        // (a maximized window stops at the taskbar so Bottom < scr.Bottom).
                        if (covers) return true;
                    }
                }
            }
        }

        // 2) The taskbar is covered by something else at its own screen position.
        if (hTaskbar != IntPtr.Zero && GetWindowRect(hTaskbar, out var tb))
        {
            GetWindowThreadProcessId(hTaskbar, out uint shellPid);
            GetWindowThreadProcessId(ownHwnd, out uint ownPid2);
            var pts = new[]
            {
                new POINT { X = (tb.Left + tb.Right) / 2, Y = (tb.Top + tb.Bottom) / 2 },
                new POINT { X = tb.Right - 60, Y = (tb.Top + tb.Bottom) / 2 },
                new POINT { X = 60, Y = (tb.Top + tb.Bottom) / 2 },
            };
            foreach (var pt in pts)
            {
                var under = WindowFromPoint(pt);
                if (under == IntPtr.Zero) continue;
                var root = GetAncestor(under, GA_ROOT);
                GetWindowThreadProcessId(root, out uint pid);
                if (root == hTaskbar || pid == shellPid || pid == ownPid2) continue;

                // Foreign window over the taskbar: fullscreen iff it spans its whole monitor.
                if (GetWindowRect(root, out var r2))
                {
                    var monitor = MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST);
                    var mi = new MONITORINFO { cbSize = Marshal.SizeOf<MONITORINFO>() };
                    if (GetMonitorInfoW(monitor, ref mi))
                    {
                        var scr = mi.rcMonitor;
                        if (r2.Left <= scr.Left && r2.Top <= scr.Top && r2.Right >= scr.Right && r2.Bottom >= scr.Bottom)
                            return true;
                    }
                }
            }
        }

        return false;
    }
}
