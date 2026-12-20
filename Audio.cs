using System.Diagnostics;
using NAudio.CoreAudioApi;

namespace TaskbarMedia;

/// <summary>
/// Per-app volume for the application that owns the current media session (Spotify, the browser
/// playing a video, ...). Falls back to the system master volume when no media app is found.
/// </summary>
internal sealed class Audio : IDisposable
{
    private MMDevice? _device;
    private bool _subscribed;
    private string _appId = "";
    private string _targetName = "";
    private AudioSessionControl? _session;
    private SimpleAudioVolume? _sessionVolume;

    public event Action? Changed;

    public bool Available { get; private set; }
    public bool Muted { get; private set; }
    public float Volume { get; private set; }   // 0..1
    public bool UsingAppVolume { get; private set; }
    public string TargetName => UsingAppVolume ? _targetName : "System";

    public Audio()
    {
        try
        {
            _device = new MMDeviceEnumerator().GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            var vol = _device.AudioEndpointVolume;
            vol.OnVolumeNotification += OnMasterNotification;
            _subscribed = true;
            Available = true;
            Read();
        }
        catch
        {
            Available = false;
        }
    }

    private void OnMasterNotification(AudioVolumeNotificationData data)
    {
        if (UsingAppVolume) return;
        Muted = data.Muted;
        Volume = data.MasterVolume;
        Changed?.Invoke();
    }

    /// <summary>Tells the controller which app to follow. Empty appId = system master volume.</summary>
    public void SetTarget(string? appId)
    {
        appId ??= "";
        if (appId == _appId) return;
        _appId = appId;
        ResolveSession();
        Read();
        Changed?.Invoke();
    }

    private void ResolveSession()
    {
        _session = null;
        _sessionVolume = null;
        UsingAppVolume = false;
        _targetName = "";
        if (_device == null || string.IsNullOrWhiteSpace(_appId)) return;

        try
        {
            var mgr = _device.AudioSessionManager;
            mgr.RefreshSessions();
            var sessions = mgr.Sessions;
            string wanted = NormalizeAppId(_appId);

            for (int i = 0; i < sessions.Count; i++)
            {
                var s = sessions[i];
                if (s.GetProcessID == 0) continue;
                string procName = "";
                try
                {
                    using var p = Process.GetProcessById((int)s.GetProcessID);
                    procName = p.ProcessName;
                }
                catch { continue; }

                if (!Matches(wanted, procName.ToLowerInvariant())) continue;

                _session = s;
                _sessionVolume = s.SimpleAudioVolume;
                _targetName = procName;
                UsingAppVolume = true;
                break;
            }
        }
        catch
        {
            // fall back to master
        }
    }

    private static string NormalizeAppId(string appId)
    {
        // "Spotify.exe" / "MSEdge" / "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic" / paths
        var s = appId.Trim().ToLowerInvariant();
        int bang = s.LastIndexOf('!');
        if (bang >= 0) s = s[(bang + 1)..];
        int slash = s.LastIndexOfAny(new[] { '\\', '/' });
        if (slash >= 0) s = s[(slash + 1)..];
        if (s.EndsWith(".exe")) s = s[..^4];
        if (s.StartsWith("microsoft.")) s = s[(s.LastIndexOf('.') + 1)..];
        return s;
    }

    private static bool Matches(string wanted, string procName)
    {
        if (wanted.Length == 0 || procName.Length == 0) return false;
        if (wanted == procName) return true;
        if (procName.Length >= 3 && wanted.Contains(procName)) return true;
        if (wanted.Length >= 3 && procName.Contains(wanted)) return true;
        // Edge registers as "msedge" while browsers report "MSEdge"; chrome reports "chrome".
        if (wanted is "msedge" or "microsoftedge" && procName.StartsWith("msedge")) return true;
        return false;
    }

    private void Read()
    {
        if (_device == null) return;
        try
        {
            if (UsingAppVolume && _sessionVolume != null)
            {
                Muted = _sessionVolume.Mute;
                Volume = _sessionVolume.Volume;
            }
            else
            {
                var vol = _device.AudioEndpointVolume;
                Muted = vol.Mute;
                Volume = vol.MasterVolumeLevelScalar;
            }
        }
        catch
        {
            ResolveSession();
        }
    }

    /// <summary>Revalidates the app session (the user may have changed volume elsewhere).</summary>
    public void Refresh()
    {
        if (UsingAppVolume && _session == null) ResolveSession();
        Read();
    }

    public void SetVolume(double scalar)
    {
        scalar = Math.Clamp(scalar, 0.0, 1.0);
        try
        {
            if (_device == null) return;
            if (UsingAppVolume && _sessionVolume != null)
            {
                if (_sessionVolume.Mute && scalar > 0) _sessionVolume.Mute = false;
                _sessionVolume.Volume = (float)scalar;
            }
            else
            {
                var vol = _device.AudioEndpointVolume;
                if (vol.Mute && scalar > 0) vol.Mute = false;
                vol.MasterVolumeLevelScalar = (float)scalar;
            }
        }
        catch { }
        Read();
        Changed?.Invoke();
    }

    public void SetMuted(bool muted)
    {
        try
        {
            if (_device == null) return;
            if (UsingAppVolume && _sessionVolume != null) _sessionVolume.Mute = muted;
            else _device.AudioEndpointVolume.Mute = muted;
        }
        catch { }
        Read();
        Changed?.Invoke();
    }

    public void ToggleMute() => SetMuted(!Muted);

    public void Dispose()
    {
        if (_device != null && _subscribed)
        {
            try { _device.AudioEndpointVolume.OnVolumeNotification -= OnMasterNotification; } catch { }
        }
        _sessionVolume = null;
        _session = null;
        _device?.Dispose();
        _device = null;
    }
}
