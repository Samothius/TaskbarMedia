using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Color = System.Windows.Media.Color;

namespace TaskbarMedia;

/// <summary>
/// Vertical volume flyout shown above the pill. Deliberately a separate NOACTIVATE window
/// (not a WPF Popup) so it can open from a non-activating widget and never steals focus.
/// </summary>
internal partial class VolumePopup : Window
{
    private const double TrackHeight = 120;
    private const double ThumbSize = 14;
    private const string VolIcon = "\uE767";
    private const string MuteIcon = "\uE74F";

    private readonly Audio _audio;
    private readonly DispatcherTimer _outside;
    private bool _dragging;
    private bool _leftWasDown;
    private long _openedAt;
    private Native.LowLevelMouseProc? _mouseHook;
    private IntPtr _hookHandle = IntPtr.Zero;

    public VolumePopup(Audio audio)
    {
        InitializeComponent();
        _audio = audio;

        SourceInitialized += (_, _) =>
        {
            var hwnd = new WindowInteropHelper(this).Handle;
            Native.MakeToolWindowNoActivate(hwnd);
        };

        _audio.Changed += () => Dispatcher.BeginInvoke(Render);

        _outside = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(80) };
        _outside.Tick += (_, _) => PollOutside();

        IsVisibleChanged += (_, _) =>
        {
            if (IsVisible)
            {
                // The opening click is still held down when the flyout appears: treat that press as
                // already consumed so PollOutside does not close the flyout on the same click.
                _leftWasDown = true;
                _openedAt = Environment.TickCount64;
                _outside.Start();
                InstallHook();
                _audio.Refresh();
                Render();
            }
            else
            {
                _outside.Stop();
                RemoveHook();
            }
        };

        Render();
    }

    public void RefreshFromAudio()
    {
        _audio.Refresh();
        Render();
    }

    private void Render()
    {
        double scalar = _audio.Muted ? 0 : _audio.Volume;
        int percent = (int)Math.Round(scalar * 100);
        PercentText.Text = _audio.Muted ? "—" : percent.ToString();
        PercentText.Foreground = _audio.Muted
            ? new SolidColorBrush(Color.FromRgb(0x7C, 0x8A, 0x8E))
            : new SolidColorBrush(Color.FromRgb(0xA8, 0xB6, 0xBA));

        double fillHeight = Math.Max(0, Math.Min(TrackHeight, scalar * TrackHeight));
        Fill.Height = fillHeight;
        Canvas.SetTop(Fill, TrackHeight - fillHeight);

        double thumbTop = TrackHeight - fillHeight - ThumbSize / 2;
        thumbTop = Math.Clamp(thumbTop, -ThumbSize / 2, TrackHeight - ThumbSize / 2);
        Canvas.SetLeft(Thumb, (24 - ThumbSize) / 2);
        Canvas.SetTop(Thumb, thumbTop);

        MuteGlyph.Text = _audio.Muted ? MuteIcon : VolIcon;
        MuteGlyph.Foreground = _audio.Muted
            ? new SolidColorBrush(Color.FromRgb(0xF0, 0x7A, 0x7A))
            : new SolidColorBrush(Color.FromRgb(0xDC, 0xE5, 0xE8));
    }

    // ---- slider interaction -------------------------------------------------

    private void Canvas_MouseDown(object sender, MouseButtonEventArgs e)
    {
        _dragging = true;
        VolCanvas.CaptureMouse();
        SetFromPoint(e.GetPosition(VolCanvas).Y);
        e.Handled = true;
    }

    private void Canvas_MouseMove(object sender, MouseEventArgs e)
    {
        if (!_dragging) return;
        SetFromPoint(e.GetPosition(VolCanvas).Y);
    }

    private void Canvas_MouseUp(object sender, MouseButtonEventArgs e)
    {
        _dragging = false;
        if (VolCanvas.IsMouseCaptured) VolCanvas.ReleaseMouseCapture();
        e.Handled = true;
    }

    private void Canvas_LostCapture(object sender, MouseEventArgs e) => _dragging = false;

    private void SetFromPoint(double y)
    {
        double value = 1.0 - (y / TrackHeight);
        value = Math.Clamp(value, 0.0, 1.0);
        if (_audio.Muted && value > 0) _audio.SetMuted(false);
        _audio.SetVolume(value);
        Render();
    }

    private void Mute_MouseDown(object sender, MouseButtonEventArgs e)
    {
        _audio.ToggleMute();
        Render();
        e.Handled = true;
    }

    private void Shell_MouseDown(object sender, MouseButtonEventArgs e)
    {
        // Swallow: keeps clicks on the panel chrome from doing anything else.
        e.Handled = true;
    }

    // ---- dismiss behaviour --------------------------------------------------

    private void InstallHook()
    {
        if (_hookHandle != IntPtr.Zero) return;
        _mouseHook ??= HookProc;
        _hookHandle = Native.SetWindowsHookExW(Native.WH_MOUSE_LL, _mouseHook, Native.GetModuleHandleW(null), 0);
    }

    private void RemoveHook()
    {
        if (_hookHandle == IntPtr.Zero) return;
        Native.UnhookWindowsHookEx(_hookHandle);
        _hookHandle = IntPtr.Zero;
    }

    private IntPtr HookProc(int nCode, IntPtr wParam, IntPtr lParam)
    {
        if (nCode >= 0 && (wParam == Native.WM_LBUTTONDOWN || wParam == Native.WM_RBUTTONDOWN))
        {
            // A button went down anywhere: if it is outside this flyout, dismiss.
            var info = System.Runtime.InteropServices.Marshal.PtrToStructure<Native.MSLLHOOKSTRUCT>(lParam);
            bool inside = info.pt.X >= _rect.Left && info.pt.X <= _rect.Right &&
                          info.pt.Y >= _rect.Top && info.pt.Y <= _rect.Bottom;
            if (!inside && IsVisible && Environment.TickCount64 - _openedAt > 200)
                Dispatcher.BeginInvoke(new Action(Hide));
        }
        return Native.CallNextHookEx(_hookHandle, nCode, wParam, lParam);
    }

    private void PollOutside()
    {
        if (!IsVisible || _dragging) return;
        if (Environment.TickCount64 - _openedAt < 250) { _leftWasDown = true; return; }

        // Escape closes the flyout.
        if ((Native.GetAsyncKeyState(Native.VK_ESCAPE) & 0x8000) != 0)
        {
            Hide();
            return;
        }

        bool leftDown = (Native.GetAsyncKeyState(Native.VK_LBUTTON) & 0x8000) != 0;
        bool rightDown = (Native.GetAsyncKeyState(Native.VK_RBUTTON) & 0x8000) != 0;

        if ((leftDown && !_leftWasDown) || (rightDown && !_leftWasDown))
        {
            if (!CursorInside()) Hide();
        }
        _leftWasDown = leftDown || rightDown;
    }

    private Native.RECT _rect;

    private bool CursorInside()
    {
        if (!Native.GetCursorPos(out var pt)) return true;
        return pt.X >= _rect.Left && pt.X <= _rect.Right && pt.Y >= _rect.Top && pt.Y <= _rect.Bottom;
    }

    /// <summary>Places the flyout so its bottom-centre sits just above the given screen point (physical px).</summary>
    public void ShowAbove(int screenX, int screenYTop, int taskbarTop)
    {
        var source = PresentationSource.FromVisual(this);
        double scaleX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
        double scaleY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;
        if (scaleX <= 0) scaleX = 1.0;
        if (scaleY <= 0) scaleY = 1.0;

        double w = Width;
        double h = Height;

        Left = (screenX - w * scaleX / 2) / scaleX;
        Top = (Math.Min(screenYTop, taskbarTop) - h * scaleY - 8) / scaleY;

        Show();
        var hwnd = new WindowInteropHelper(this).Handle;
        if (Native.GetWindowRect(hwnd, out var rr)) _rect = rr;
        Native.KeepTopmost(hwnd);
        Native.SetNoActivate(hwnd, true);
    }

    /// <summary>Re-asserts no-activate after a window flag change.</summary>
    public void EnsureNoActivate()
    {
        var hwnd = new WindowInteropHelper(this).Handle;
        Native.SetNoActivate(hwnd, true);
    }
}
