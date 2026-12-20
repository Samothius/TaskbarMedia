using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace TaskbarMedia;

/// <summary>
/// Notification-area icon + context menu. The menu is a native WinForms ContextMenuStrip,
/// which always renders above the taskbar (a WPF ContextMenu from a NOACTIVATE window does not).
/// </summary>
internal sealed class TrayIcon : IDisposable
{
    private readonly NotifyIcon _icon;
    private readonly ContextMenuStrip _menu;
    private Icon? _generatedIcon;

    public event Action? ShowTitleClicked;
    public event Action? ShowVolumeClicked;
    public event Action? HideIdleClicked;
    public event Action? StartupClicked;
    public event Action? ResetPositionClicked;
    public event Action? ExitClicked;
    public event Action? ToggleVisibilityClicked;

    public bool ShowTitleChecked
    {
        set { if (_menu.Items.Count > 0 && _menu.Items[0] is ToolStripMenuItem i) i.Checked = value; }
    }

    public bool ShowVolumeChecked
    {
        set { if (_menu.Items.Count > 1 && _menu.Items[1] is ToolStripMenuItem i) i.Checked = value; }
    }

    public bool HideIdleChecked
    {
        set { if (_menu.Items.Count > 2 && _menu.Items[2] is ToolStripMenuItem i) i.Checked = value; }
    }

    public bool StartupChecked
    {
        set { if (_menu.Items.Count > 3 && _menu.Items[3] is ToolStripMenuItem i) i.Checked = value; }
    }

    public TrayIcon()
    {
        _menu = new ContextMenuStrip
        {
            ShowImageMargin = false,
            ShowCheckMargin = true,
            Renderer = new DarkRenderer(),
            BackColor = Color.FromArgb(27, 28, 28),
            ForeColor = Color.FromArgb(230, 237, 239),
            Font = new Font("Segoe UI", 9f),
        };
        _menu.Items.Add(MakeCheck("Show track title", () => ShowTitleClicked?.Invoke()));
        _menu.Items.Add(MakeCheck("Show volume button", () => ShowVolumeClicked?.Invoke()));
        _menu.Items.Add(MakeCheck("Hide when nothing is playing", () => HideIdleClicked?.Invoke()));
        _menu.Items.Add(MakeCheck("Start with Windows", () => StartupClicked?.Invoke()));
        _menu.Items.Add(new ToolStripSeparator());
        _menu.Items.Add(MakeItem("Reset position", () => ResetPositionClicked?.Invoke()));
        _menu.Items.Add(MakeItem("Hide for now", () => ToggleVisibilityClicked?.Invoke()));
        _menu.Items.Add(new ToolStripSeparator());
        _menu.Items.Add(MakeItem("Exit", () => ExitClicked?.Invoke()));

        _generatedIcon = CreateIcon();
        _icon = new NotifyIcon
        {
            Icon = _generatedIcon,
            Text = "Taskbar Media",
            Visible = true,
            ContextMenuStrip = _menu,
        };
        _icon.MouseClick += (_, e) =>
        {
            if (e.Button == MouseButtons.Left)
            {
                // Left click opens the same menu: the widget itself is tiny, the tray is the anchor.
                _menu.Show(Cursor.Position);
            }
        };
    }

    private static ToolStripMenuItem MakeItem(string text, Action onClick)
    {
        var item = new ToolStripMenuItem(text) { ForeColor = Color.FromArgb(230, 237, 239) };
        item.Click += (_, _) => onClick();
        return item;
    }

    private static ToolStripMenuItem MakeCheck(string text, Action onClick)
    {
        var item = new ToolStripMenuItem(text) { CheckOnClick = false, ForeColor = Color.FromArgb(230, 237, 239) };
        item.Click += (_, _) => onClick();
        return item;
    }

    /// <summary>
    /// Opens the context menu at the cursor, above the taskbar. Used for right-clicking the pill.
    /// </summary>
    public void ShowMenu()
    {
        _menu.Show(Cursor.Position);
    }

    public void SetTooltip(string text)
    {
        if (string.IsNullOrWhiteSpace(text)) text = "Taskbar Media";
        // NotifyIcon.Text is limited to 127 characters.
        if (text.Length > 120) text = text[..117] + "...";
        _icon.Text = text;
    }

    /// <summary>Paints the whole menu, including the check-mark gutter, in the dark palette.</summary>
    private sealed class DarkRenderer : ToolStripProfessionalRenderer
    {
        private static readonly Color Bg = Color.FromArgb(27, 28, 28);
        private static readonly Color Hover = Color.FromArgb(48, 50, 52);
        private static readonly Color Border = Color.FromArgb(64, 66, 68);
        private static readonly Color Check = Color.FromArgb(76, 194, 255);

        public DarkRenderer() : base(new DarkColors()) { }

        protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e)
        {
            using var b = new SolidBrush(Bg);
            e.Graphics.FillRectangle(b, e.AffectedBounds);
        }

        protected override void OnRenderImageMargin(ToolStripRenderEventArgs e)
        {
            // Without this the check-mark column falls through to WinForms' default light gutter.
            using var b = new SolidBrush(Bg);
            e.Graphics.FillRectangle(b, e.AffectedBounds);
        }

        protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e)
        {
            using var pen = new Pen(Border);
            var r = new Rectangle(0, 0, e.ToolStrip.Width - 1, e.ToolStrip.Height - 1);
            e.Graphics.DrawRectangle(pen, r);
        }

        protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e)
        {
            var r = new Rectangle(1, 0, e.Item.Width - 2, e.Item.Height);
            using var b = new SolidBrush(e.Item.Selected || e.Item.Pressed ? Hover : Bg);
            e.Graphics.FillRectangle(b, r);
        }

        protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
        {
            var r = e.ImageRectangle;
            // A simple check tick, drawn by hand so it does not depend on any system glyph.
            using var pen = new Pen(Check, 2f) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round };
            var pts = new[]
            {
                new PointF(r.Left + r.Width * 0.22f, r.Top + r.Height * 0.52f),
                new PointF(r.Left + r.Width * 0.42f, r.Top + r.Height * 0.72f),
                new PointF(r.Left + r.Width * 0.78f, r.Top + r.Height * 0.28f),
            };
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            e.Graphics.DrawLines(pen, pts);
        }
    }

    /// <summary>Dark palette so the menu matches the taskbar instead of WinForms' default white.</summary>
    private sealed class DarkColors : ProfessionalColorTable
    {
        private static readonly Color Bg = Color.FromArgb(27, 28, 28);
        private static readonly Color Hover = Color.FromArgb(48, 50, 52);
        private static readonly Color Border = Color.FromArgb(64, 66, 68);

        public override Color ToolStripDropDownBackground => Bg;
        public override Color ImageMarginGradientBegin => Bg;
        public override Color ImageMarginGradientMiddle => Bg;
        public override Color ImageMarginGradientEnd => Bg;
        public override Color MenuBorder => Border;
        public override Color MenuItemBorder => Hover;
        public override Color MenuItemSelected => Hover;
        public override Color MenuItemSelectedGradientBegin => Hover;
        public override Color MenuItemSelectedGradientEnd => Hover;
        public override Color MenuItemPressedGradientBegin => Hover;
        public override Color MenuItemPressedGradientMiddle => Hover;
        public override Color MenuItemPressedGradientEnd => Hover;
        public override Color SeparatorDark => Border;
        public override Color SeparatorLight => Bg;
        public override Color CheckBackground => Hover;
        public override Color CheckSelectedBackground => Hover;
        public override Color CheckPressedBackground => Hover;
    }

    private static Icon CreateIcon()
    {
        // Draw a small dark rounded square with a play triangle, then convert to an Icon.
        using var bmp = new Bitmap(32, 32);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Color.Transparent);

            using (var bg = new SolidBrush(Color.FromArgb(28, 29, 30)))
            using (var path = RoundedRect(new RectangleF(1, 1, 30, 30), 7))
                g.FillPath(bg, path);

            using (var border = new Pen(Color.FromArgb(70, 255, 255, 255), 1.2f))
            using (var path = RoundedRect(new RectangleF(1, 1, 30, 30), 7))
                g.DrawPath(border, path);

            var play = new PointF[] { new(11, 8), new(24, 16), new(11, 24) };
            using var accent = new SolidBrush(Color.FromArgb(76, 194, 255));
            g.FillPolygon(accent, play);
        }

        var hIcon = bmp.GetHicon();
        try
        {
            return (Icon)Icon.FromHandle(hIcon).Clone();
        }
        finally
        {
            DestroyIcon(hIcon);
        }
    }

    private static GraphicsPath RoundedRect(RectangleF r, float radius)
    {
        var path = new GraphicsPath();
        float d = radius * 2;
        path.AddArc(r.X, r.Y, d, d, 180, 90);
        path.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        path.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        path.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool DestroyIcon(IntPtr hIcon);

    public void Dispose()
    {
        _icon.Visible = false;
        _icon.Dispose();
        _menu.Dispose();
        _generatedIcon?.Dispose();
    }
}
