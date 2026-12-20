using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Point = System.Windows.Point;
using Size = System.Windows.Size;

namespace TaskbarMedia;

public partial class MainWindow : Window
{
    private const double WindowHeight = 32;
    private const double ButtonWidth = 26;
    private const double SidePadding = 10;
    private const double TitleMaxWidth = 180;
    private const string PlayGlyph = "\uE768";
    private const string PauseGlyph = "\uE769";
    private const string VolGlyph = "\uE767";
    private const string MuteGlyph = "\uE74F";

    private readonly MediaWatcher _media = new();
    private readonly Audio _audio = new();
    private readonly Settings _settings = Settings.Load();
    private DispatcherTimer _geometry = null!;
    private DispatcherTimer _refresh = null!;
    private TrayIcon _tray = null!;
    private VolumePopup? _volume;

    private IntPtr _hwnd;
    private Native.TaskbarInfo? _bar;
    private int _tick;
    private bool _taskbarVisible = true;
    private bool _idleHidden;
    private bool _suppressed;
    private bool _fullscreen;
    private bool _loaded;

    // Drag state
    private bool _dragging;
    private int _dragStartCursorX;
    private double _dragStartLeft;

    public MainWindow()
    {
        InitializeComponent();

        SourceInitialized += (_, _) =>
        {
            _hwnd = new WindowInteropHelper(this).Handle;
            Native.MakeToolWindowNoActivate(_hwnd);
            HwndSource.FromHwnd(_hwnd)?.AddHook(WndProc);
        };

        Loaded += (_, _) =>
        {
            _loaded = true;

            _volume = new VolumePopup(_audio);
            _audio.Changed += () => Dispatcher.BeginInvoke(UpdateVisualState);

            _tray = new TrayIcon();
            _tray.ShowTitleClicked += () => { _settings.ShowTitle = !_settings.ShowTitle; _settings.Save(); SyncMenu(); UpdateVisualState(); };
            _tray.ShowVolumeClicked += () => { _settings.ShowVolume = !_settings.ShowVolume; _settings.Save(); SyncMenu(); UpdateVisualState(); };
            _tray.HideIdleClicked += () => { _settings.HideWhenIdle = !_settings.HideWhenIdle; _settings.Save(); SyncMenu(); UpdateVisualState(); };
            _tray.StartupClicked += () => { Startup.Set(!Startup.IsEnabled()); SyncMenu(); };
            _tray.ResetPositionClicked += () => ResetPosition();
            _tray.ToggleVisibilityClicked += () =>
            {
                _suppressed = !_suppressed;
                if (_suppressed) { Hide(); if (_volume is { IsVisible: true }) _volume.Hide(); }
                else { UpdateVisualState(); }
            };
            _tray.ExitClicked += () => Close();

            _media.Changed += () => Dispatcher.BeginInvoke(() =>
            {
                // Volume controls the app that is playing, not the whole system.
                _audio.SetTarget(_media.HasSession ? _media.SourceAppId : null);
                UpdateVisualState();
            });

            _geometry = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(800) };
            _geometry.Tick += (_, _) => Place();
            _geometry.Start();

            _refresh = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(1500) };
            _refresh.Tick += async (_, _) =>
            {
                // SMTC events drive updates; this is only a safety net for players that never
                // raise them, so a lazy 3 s poll is enough.
                _tick++;
                if (_tick % 2 == 0 || !_media.HasSession) await _media.RefreshAsync();
            };
            _refresh.Start();

            SyncMenu();
            UpdateVisualState();
            Place();
            _media.Start();
        };
    }

    // ---- window message hook ------------------------------------------------

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == Native.WM_MOUSEACTIVATE)
        {
            // Never take activation from whatever the user is working in.
            handled = true;
            return new IntPtr(Native.MA_NOACTIVATE);
        }

        if (msg == Native.WM_WINDOWPOSCHANGING && lParam != IntPtr.Zero)
        {
            // The taskbar is topmost too; raising it (a click on it) used to bury the pill until
            // the next timer tick, which read as "the app closes and reopens". Force the z-order
            // back to topmost before the change is applied.
            var pos = System.Runtime.InteropServices.Marshal.PtrToStructure<Native.WINDOWPOS>(lParam);
            if ((pos.flags & Native.SWP_NOZORDER) == 0 && pos.hwndInsertAfter != Native.HWND_TOPMOST)
            {
                pos.hwndInsertAfter = Native.HWND_TOPMOST;
                System.Runtime.InteropServices.Marshal.StructureToPtr(pos, lParam, false);
            }
        }

        return IntPtr.Zero;
    }

    // ---- visual state -------------------------------------------------------

    private string _lastVisualKey = "";

    private void UpdateVisualState()
    {
        var key = string.Join("|",
            _media.IsPlaying, _media.DisplayText, _media.Art != null, _media.HasSession,
            _settings.ShowTitle, _settings.ShowVolume, _suppressed,
            _audio.Available, _audio.Muted, _audio.TargetName, Math.Round(_audio.Volume * 100));
        if (key == _lastVisualKey && _loaded) return;
        _lastVisualKey = key;

        PlayButton.Content = _media.IsPlaying ? PauseGlyph : PlayGlyph;
        PlayButton.ToolTip = _media.IsPlaying ? "Pause" : "Play";

        var text = _media.DisplayText;
        var showText = _settings.ShowTitle && text.Length > 0;
        NowPlaying.Text = text;
        NowPlaying.Visibility = showText ? Visibility.Visible : Visibility.Collapsed;
        NowPlaying.MaxWidth = TitleMaxWidth;

        var showArt = _media.Art != null && _settings.ShowTitle;
        ArtImage.Source = showArt ? _media.Art : null;
        ArtHost.Visibility = showArt ? Visibility.Visible : Visibility.Collapsed;

        VolumeButton.Visibility = _settings.ShowVolume ? Visibility.Visible : Visibility.Collapsed;
        VolumeSeparator.Visibility = _settings.ShowVolume ? Visibility.Visible : Visibility.Collapsed;
        if (!_settings.ShowVolume && _volume is { IsVisible: true }) _volume.Hide();

        if (_audio.Available)
        {
            VolumeButton.Content = _audio.Muted ? MuteGlyph : VolGlyph;
            var pct = (int)Math.Round((_audio.Muted ? 0 : _audio.Volume) * 100);
            VolumeButton.ToolTip = _audio.Muted
                ? $"{_audio.TargetName}: muted"
                : $"{_audio.TargetName}: {pct}%";
        }
        else
        {
            VolumeButton.Content = VolGlyph;
            VolumeButton.ToolTip = "Volume";
            VolumeButton.Visibility = Visibility.Collapsed;
            VolumeSeparator.Visibility = Visibility.Collapsed;
        }

        ToolTip = text.Length > 0 ? text : null;
        _tray?.SetTooltip(text);

        _idleHidden = _settings.HideWhenIdle && !_media.HasSession;

        if (_loaded) { Resize(); Place(); }
    }

    private void SyncMenu()
    {
        if (_tray == null) return;
        _tray.ShowTitleChecked = _settings.ShowTitle;
        _tray.ShowVolumeChecked = _settings.ShowVolume;
        _tray.HideIdleChecked = _settings.HideWhenIdle;
        _tray.StartupChecked = Startup.IsEnabled();
    }

    private void Resize()
    {
        // Measure the content at its natural width and resize the window only when the width
        // really changed. Resizing on every poll forces a full re-render of the layered window,
        // which is measurable CPU for a widget that sits there all day.
        Shell.Measure(new Size(10000, WindowHeight));
        double w = Math.Max(SidePadding + ButtonWidth * 3, Math.Ceiling(Shell.DesiredSize.Width));
        if (Math.Abs(Width - w) > 0.01) Width = w;
        if (Math.Abs(Height - WindowHeight) > 0.01) Height = WindowHeight;
    }

    // ---- docking ------------------------------------------------------------

    private void Place()
    {
        if (!_loaded) return;

        // Hide entirely in fullscreen games / borderless videos: never paint over them and
        // never leave a clickable overlay for anti-cheat to flag.
        bool fs = Native.IsFullscreenAppActive(_hwnd);
        if (fs != _fullscreen)
        {
            _fullscreen = fs;
            if (fs)
            {
                if (_volume is { IsVisible: true }) _volume.Hide();
                if (IsVisible) Hide();
            }
        }
        if (_fullscreen) return;

        if (_dragging) return;

        var bar = PickTargetBar(null);
        if (bar == null) return;
        _bar = bar;

        bool autoHide = IsAutoHide();
        var taskbar = bar.Bar;
        var tray = bar.Tray;

        _taskbarVisible = !(autoHide && taskbar.Height < 12 && taskbar.Width > 12) &&
                          !(autoHide && taskbar.Width < 12 && taskbar.Height > 12);

        if (!_taskbarVisible || _idleHidden || _suppressed)
        {
            if (IsVisible) Hide();
            return;
        }
        if (!IsVisible) Show();

        var dpi = VisualTreeHelper.GetDpi(this);
        double scaleX = dpi.DpiScaleX <= 0 ? 1 : dpi.DpiScaleX;
        double scaleY = dpi.DpiScaleY <= 0 ? 1 : dpi.DpiScaleY;

        bool horizontalBar = taskbar.Width >= taskbar.Height;
        double left, top;
        if (horizontalBar)
        {
            double defaultLeft = tray.Left - _settings.GapFromTray - Width * scaleX;
            double maxLeft = defaultLeft;
            double minLeft = taskbar.Left + 4;
            left = Math.Clamp(defaultLeft + _settings.OffsetPx, minLeft, Math.Max(minLeft, maxLeft));
            top = taskbar.Top + (taskbar.Height - Height * scaleY) / 2.0;
        }
        else
        {
            double defaultTop = tray.Top - _settings.GapFromTray - Height * scaleY;
            double maxTop = defaultTop;
            double minTop = taskbar.Top + 4;
            top = Math.Clamp(defaultTop + _settings.OffsetPx, minTop, Math.Max(minTop, maxTop));
            left = taskbar.Left + (taskbar.Width - Width * scaleX) / 2.0;
            if (left < taskbar.Left) left = taskbar.Left;
        }

        double newLeft = left / scaleX;
        double newTop = top / scaleY;

        // Only touch the window when something actually moved: a no-op SetWindowPos re-composites
        // the layered window every tick and burns idle CPU.
        if (Math.Abs(newLeft - Left) > 0.01 || Math.Abs(newTop - Top) > 0.01)
        {
            Left = newLeft;
            Top = newTop;
        }

        // Cheap z-order guard: only re-raise when something actually sits on top of the pill.
        var center = new Native.POINT
        {
            X = (int)Math.Round((Left + Width / 2) * scaleX),
            Y = (int)Math.Round((Top + Height / 2) * scaleY),
        };
        var under = Native.GetAncestor(Native.WindowFromPoint(center), Native.GA_ROOT);
        if (under != _hwnd)
        {
            Native.GetWindowThreadProcessId(under, out uint underPid);
            Native.GetWindowThreadProcessId(_hwnd, out uint ownPid);
            if (underPid != ownPid) Native.KeepTopmost(_hwnd);
        }
    }

    private static bool IsAutoHide()
    {
        var abd = new Native.APPBARDATA { cbSize = System.Runtime.InteropServices.Marshal.SizeOf<Native.APPBARDATA>() };
        var state = Native.SHAppBarMessage(Native.ABM_GETSTATE, ref abd).ToInt64();
        return (state & Native.ABS_AUTOHIDE) != 0;
    }

    /// <summary>Picks the taskbar to dock to: the cursor's monitor while dragging, else the saved one.</summary>
    private Native.TaskbarInfo? PickTargetBar(Native.POINT? cursor)
    {
        var bars = Native.GetTaskbars();
        if (bars.Count == 0) return null;

        if (cursor.HasValue)
        {
            foreach (var b in bars)
                if (CursorInRect(cursor.Value, b.Monitor)) return b;
        }

        if (_settings.TargetMonitorLeft != int.MinValue)
        {
            foreach (var b in bars)
                if (b.Monitor.Left == _settings.TargetMonitorLeft) return b;
        }

        foreach (var b in bars) if (b.Primary) return b;
        return bars[0];
    }

    private static bool CursorInRect(Native.POINT p, Native.RECT r) =>
        p.X >= r.Left && p.X < r.Right && p.Y >= r.Top && p.Y < r.Bottom;

    private void ResetPosition()
    {
        _settings.OffsetPx = 0;
        _settings.TargetMonitorLeft = int.MinValue;
        _settings.Save();
        _suppressed = false;
        UpdateVisualState();
        Place();
    }

    protected override void OnDpiChanged(DpiScale oldDpi, DpiScale newDpi)
    {
        base.OnDpiChanged(oldDpi, newDpi);
        Place();
    }

    // ---- pill interactions --------------------------------------------------

    private void Shell_LeftDown(object sender, MouseButtonEventArgs e)
    {
        if (_fullscreen) return;
        if (!Native.GetCursorPos(out var pt)) return;
        _dragging = true;
        _dragStartCursorX = pt.X;
        _dragStartLeft = Left;
        Shell.CaptureMouse();
        e.Handled = true;
    }

    private void Shell_MouseMove(object sender, MouseEventArgs e)
    {
        if (!_dragging || e.LeftButton != MouseButtonState.Pressed) return;
        if (!Native.GetCursorPos(out var pt)) return;

        // Follow the cursor's monitor: dragging onto the other screen's taskbar re-docks there.
        var bar = PickTargetBar(pt);
        if (bar == null) return;

        var dpi = VisualTreeHelper.GetDpi(this);
        double scaleX = dpi.DpiScaleX <= 0 ? 1 : dpi.DpiScaleX;
        double scaleY = dpi.DpiScaleY <= 0 ? 1 : dpi.DpiScaleY;

        var taskbar = bar.Bar;
        var tray = bar.Tray;

        if (taskbar.Width >= taskbar.Height)
        {
            double deltaDip = (pt.X - _dragStartCursorX) / scaleX;
            double defaultLeftDip = (tray.Left - _settings.GapFromTray - Width * scaleX) / scaleX;
            double minDip = taskbar.Left / scaleX + 4;
            double maxDip = defaultLeftDip;
            double newLeft = Math.Clamp(_dragStartLeft + deltaDip, minDip, Math.Max(minDip, maxDip));

            Left = newLeft;
            Top = (taskbar.Top + (taskbar.Height - Height * scaleY) / 2.0) / scaleY;
            _settings.OffsetPx = (int)Math.Round((newLeft - defaultLeftDip) * scaleX);
        }
        else
        {
            double defaultTopDip = (tray.Top - _settings.GapFromTray - Height * scaleY) / scaleY;
            double minDip = taskbar.Top / scaleY + 4;
            Top = Math.Clamp(Top, minDip, Math.Max(minDip, defaultTopDip));
            _settings.OffsetPx = 0;
        }

        _settings.TargetMonitorLeft = bar.Monitor.Left;
        _bar = bar;
    }

    private void Shell_LeftUp(object sender, MouseButtonEventArgs e)
    {
        if (!_dragging) return;
        _dragging = false;
        if (Shell.IsMouseCaptured) Shell.ReleaseMouseCapture();
        _settings.Save();
        Place();
    }

    private void Shell_RightClick(object sender, MouseButtonEventArgs e)
    {
        if (_fullscreen) return;
        if (_volume is { IsVisible: true }) _volume.Hide();
        SyncMenu();
        _tray.ShowMenu();
        e.Handled = true;
    }

    // ---- commands -----------------------------------------------------------

    private async void Prev_Click(object sender, RoutedEventArgs e) => await _media.Previous();

    private async void Play_Click(object sender, RoutedEventArgs e) => await _media.TogglePlayPause();

    private async void Next_Click(object sender, RoutedEventArgs e) => await _media.Next();

    private void Volume_Click(object sender, RoutedEventArgs e)
    {
        if (_volume == null || !_audio.Available) return;

        if (_volume.IsVisible)
        {
            _volume.Hide();
            return;
        }

        _audio.SetTarget(_media.HasSession ? _media.SourceAppId : null);
        var center = VolumeButton.PointToScreen(new Point(VolumeButton.ActualWidth / 2, 0));
        int barTop = _bar != null ? _bar.Bar.Top : 1040;
        _volume.ShowAbove((int)Math.Round(center.X), (int)Math.Round(center.Y), barTop);
    }

    protected override void OnClosed(EventArgs e)
    {
        _geometry?.Stop();
        _refresh?.Stop();
        _media.Dispose();
        _audio.Dispose();
        _tray?.Dispose();
        _volume?.Close();
        base.OnClosed(e);
    }
}
