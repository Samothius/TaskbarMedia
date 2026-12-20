using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Media.Imaging;
using Windows.Media.Control;

namespace TaskbarMedia;

/// <summary>
/// Thin wrapper around the Windows System Media Transport Controls (SMTC).
/// Works with any player that publishes a media session: Spotify, Groove, browsers,
/// VLC, foobar2000, Tidal, YouTube in Edge, etc.
/// </summary>
internal sealed class MediaWatcher : IDisposable
{
    private GlobalSystemMediaTransportControlsSessionManager? _manager;
    private GlobalSystemMediaTransportControlsSession? _session;
    private bool _started;
    private string _artKey = "";

    public event Action? Changed;

    public string Title { get; private set; } = "";
    public string Artist { get; private set; } = "";
    public bool IsPlaying { get; private set; }
    public bool HasSession { get; private set; }
    public string SourceAppId { get; private set; } = "";
    public BitmapImage? Art { get; private set; }

    public string DisplayText =>
        string.IsNullOrWhiteSpace(Title) ? "" :
        string.IsNullOrWhiteSpace(Artist) ? Title : $"{Artist} — {Title}";

    public async void Start()
    {
        if (_started) return;
        _started = true;
        try
        {
            _manager = await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            _manager.CurrentSessionChanged += (_, _) => HookCurrentSession();
            _manager.SessionsChanged += (_, _) => HookCurrentSession();
            HookCurrentSession();
        }
        catch
        {
            // No SMTC at all (very old Windows / broken service): buttons still send media keys.
            HasSession = false;
            Raise();
        }
    }

    private void HookCurrentSession()
    {
        try
        {
            var session = _manager?.GetCurrentSession();
            if (ReferenceEquals(session, _session)) { _ = RefreshAsync(); return; }
            Unhook();
            _session = session;
            if (_session != null)
            {
                _session.MediaPropertiesChanged += OnSessionEvent;
                _session.PlaybackInfoChanged += OnSessionEvent;
                _session.TimelinePropertiesChanged += OnSessionEvent;
            }
        }
        catch { _session = null; }
        _ = RefreshAsync();
    }

    private void OnSessionEvent(GlobalSystemMediaTransportControlsSession sender, object args) => _ = RefreshAsync();

    private void Unhook()
    {
        if (_session == null) return;
        try
        {
            _session.MediaPropertiesChanged -= OnSessionEvent;
            _session.PlaybackInfoChanged -= OnSessionEvent;
            _session.TimelinePropertiesChanged -= OnSessionEvent;
        }
        catch { }
    }

    public async Task RefreshAsync()
    {
        try
        {
            var session = _session;
            if (session == null) session = _manager?.GetCurrentSession();
            if (session == null)
            {
                HasSession = false; Title = ""; Artist = ""; IsPlaying = false; Art = null; _artKey = ""; SourceAppId = "";
                Raise();
                return;
            }
            _session = session;
            HasSession = true;
            try { SourceAppId = session.SourceAppUserModelId ?? ""; } catch { }

            try
            {
                IsPlaying = session.GetPlaybackInfo().PlaybackStatus ==
                            GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing;
            }
            catch { IsPlaying = false; }

            try
            {
                var props = await session.TryGetMediaPropertiesAsync();
                if (props != null)
                {
                    Title = props.Title ?? "";
                    Artist = props.Artist ?? "";

                    // Decoding the artwork on every poll is the single most expensive thing this
                    // app does: only reload it when the track actually changed.
                    var key = Title + "\u0001" + Artist;
                    if (key != _artKey || Art == null)
                    {
                        _artKey = key;
                        try { Art = await LoadArtAsync(props); } catch { Art = null; }
                    }
                }
            }
            catch { }
            Raise();
        }
        catch { }
    }

    private static async Task<BitmapImage?> LoadArtAsync(GlobalSystemMediaTransportControlsSessionMediaProperties props)
    {
        var reference = props.Thumbnail;
        if (reference == null) return null;

        using var winStream = await reference.OpenReadAsync();
        using var netStream = winStream.AsStreamForRead();
        using var buffer = new MemoryStream();
        await netStream.CopyToAsync(buffer);
        if (buffer.Length == 0) return null;
        buffer.Position = 0;

        var image = new BitmapImage();
        image.BeginInit();
        image.CacheOption = BitmapCacheOption.OnLoad;
        image.StreamSource = buffer;
        image.DecodePixelWidth = 48;
        image.EndInit();
        image.Freeze();
        return image;
    }

    private void Raise()
    {
        var handler = Changed;
        if (handler == null) return;
        try
        {
            var app = System.Windows.Application.Current;
            if (app != null) app.Dispatcher.BeginInvoke(handler);
            else handler();
        }
        catch { }
    }

    // ---- transport commands -------------------------------------------------

    public async Task TogglePlayPause()
    {
        if (await TrySession(s => s.TryTogglePlayPauseAsync())) return;
        MediaKeys.Send(MediaKeys.VK_MEDIA_PLAY_PAUSE);
    }

    public async Task Next()
    {
        if (await TrySession(s => s.TrySkipNextAsync())) return;
        MediaKeys.Send(MediaKeys.VK_MEDIA_NEXT_TRACK);
    }

    public async Task Previous()
    {
        if (await TrySession(s => s.TrySkipPreviousAsync())) return;
        MediaKeys.Send(MediaKeys.VK_MEDIA_PREV_TRACK);
    }

    private async Task<bool> TrySession(
        Func<GlobalSystemMediaTransportControlsSession, Windows.Foundation.IAsyncOperation<bool>> action)
    {
        var session = _session ?? _manager?.GetCurrentSession();
        if (session == null) return false;
        try
        {
            if (!await action(session)) return false;
            await Task.Delay(120);
            await RefreshAsync();
            return true;
        }
        catch { return false; }
    }

    public void Dispose() => Unhook();
}

internal static class MediaKeys
{
    public const byte VK_MEDIA_NEXT_TRACK = 0xB0;
    public const byte VK_MEDIA_PREV_TRACK = 0xB1;
    public const byte VK_MEDIA_PLAY_PAUSE = 0xB3;

    private const uint KEYEVENTF_KEYUP = 0x0002;

    [DllImport("user32.dll")]
    private static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);

    public static void Send(byte vk)
    {
        keybd_event(vk, 0, 0, UIntPtr.Zero);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
    }
}
