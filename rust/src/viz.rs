//! Taskbar audio visualizer: WASAPI loopback capture of the playback mix + a small radix-2
//! FFT reduced to log-spaced bars with automatic gain (so quiet and loud tracks both fill the
//! bars). No dependencies beyond `windows`; no allocations per frame.

use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

pub const BARS: usize = 9;
pub const BAR_W: i32 = 3;
pub const BAR_GAP: i32 = 2;
pub const VIZ_W: i32 = BARS as i32 * BAR_W + (BARS as i32 - 1) * BAR_GAP;
pub const VIZ_H: i32 = 20;

const N: usize = 1024;
const F_LO: f32 = 45.0;
const F_HI: f32 = 12000.0;
/// Below this captured amplitude we treat the mix as silence (noise gate).
const GATE: f32 = 0.0025;
/// Lower bound of the auto-gain reference so silence cannot be amplified into bars.
const REF_FLOOR: f32 = 0.004;

pub struct Viz {
    client: Option<IAudioClient>,
    capture: Option<IAudioCaptureClient>,
    channels: usize,
    rate: f32,
    float32: bool,
    bits: u16,
    samples: Vec<f32>,
    /// Auto-gain references: recent peak amplitude per band (keeps highs visible next to bass).
    reference: [f32; BARS],
    pub bars: [f32; BARS],
    /// Last raw (un-gained) band amplitudes, for diagnostics.
    pub amps: [f32; BARS],
    pub avail: bool,
}

impl Viz {
    pub fn new() -> Self {
        let mut v = Self {
            client: None,
            capture: None,
            channels: 2,
            rate: 48000.0,
            float32: true,
            bits: 32,
            samples: Vec::with_capacity(N * 2),
            reference: [REF_FLOOR; BARS],
            bars: [0.0; BARS],
            amps: [0.0; BARS],
            avail: false,
        };
        v.open();
        v
    }

    pub fn retry(&mut self) {
        if !self.avail {
            self.open();
        }
    }

    fn open(&mut self) {
        unsafe {
            let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
                return;
            };
            let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                return;
            };
            let Ok(client) = dev.Activate::<IAudioClient>(CLSCTX_ALL, None) else {
                return;
            };
            let Ok(fmt) = client.GetMixFormat() else {
                return;
            };
            self.channels = (*fmt).nChannels.max(1) as usize;
            self.rate = (*fmt).nSamplesPerSec.max(8000) as f32;
            self.bits = (*fmt).wBitsPerSample;

            // Sub-format of WAVE_FORMAT_EXTENSIBLE (tag 0xFFFE) lives after WAVEFORMATEX.
            let tag = (*fmt).wFormatTag;
            let sub: u32 = if tag == 0xFFFE {
                // wValidBitsPerSample (2) + dwChannelMask (4), then the 16-byte SubFormat GUID
                let p = (fmt as *const u8).add(std::mem::size_of::<WAVEFORMATEX>() + 6);
                *(p as *const u32)
            } else {
                tag as u32
            };
            self.float32 = self.bits == 32 && sub == 3;
            if !(self.float32 || (self.bits == 16 && sub == 1)) {
                CoTaskMemFree(Some(fmt as *const _));
                return;
            }

            let init = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 0, 0, fmt, None);
            CoTaskMemFree(Some(fmt as *const _));
            if init.is_err() {
                return;
            }
            let Ok(cap) = client.GetService::<IAudioCaptureClient>() else {
                return;
            };
            if client.Start().is_err() {
                return;
            }
            self.capture = Some(cap);
            self.client = Some(client);
            self.avail = true;
        }
    }

    /// Reads all pending loopback packets into the mono ring. Returns true when audio arrived.
    pub fn pull(&mut self) -> bool {
        self.pull_impl(true)
    }

    /// Throws away pending packets without decoding them (used while the pill is hidden).
    pub fn drain(&mut self) {
        let _ = self.pull_impl(false);
    }

    fn pull_impl(&mut self, decode: bool) -> bool {
        let Some(cap) = &self.capture else { return false };
        let mut got = false;
        unsafe {
            let mut pending = cap.GetNextPacketSize().unwrap_or(0);
            let mut guard = 0;
            while pending > 0 && guard < 64 {
                guard += 1;
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames: u32 = 0;
                let mut flags: u32 = 0;
                if cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                    break;
                }
                let silent = (flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null();
                if decode && !silent && frames > 0 {
                    let ch = self.channels.max(1);
                    for i in 0..frames as usize {
                        let mut acc = 0.0f32;
                        for c in 0..ch {
                            acc += if self.float32 {
                                let p = data as *const f32;
                                *p.add(i * ch + c)
                            } else {
                                let p = data as *const i16;
                                *p.add(i * ch + c) as f32 / 32768.0
                            };
                        }
                        self.samples.push(acc / ch as f32);
                    }
                    got = true;
                }
                let _ = cap.ReleaseBuffer(frames);
                pending = cap.GetNextPacketSize().unwrap_or(0);
            }
        }
        // keep only what the FFT needs
        if decode && self.samples.len() > N * 3 {
            let drop = self.samples.len() - N * 2;
            self.samples.drain(..drop);
        }
        got
    }

    /// Recomputes the bars. Returns true when at least one bar moved perceptibly.
    pub fn update(&mut self, got_data: bool) -> bool {
        let before = self.bars;
        let mut active = false;
        if got_data && self.samples.len() >= N / 2 {
            active = self.spectrum();
        }
        if !active {
            // silence (or no packets): stop driving the bars, let them fall, relax the gain
            for b in self.bars.iter_mut() {
                *b *= 0.80;
                if *b < 0.012 {
                    *b = 0.0;
                }
            }
            for r in self.reference.iter_mut() {
                *r = (*r * 0.97).max(REF_FLOOR);
            }
        }
        let mut moved = false;
        for i in 0..BARS {
            if (self.bars[i] - before[i]).abs() > 0.0025 {
                moved = true;
            }
        }
        moved
    }

    /// Returns true when real signal was found and the bars were driven.
    fn spectrum(&mut self) -> bool {
        let mut re = [0.0f32; N];
        let mut im = [0.0f32; N];
        let len = self.samples.len();
        let start = len.saturating_sub(N);
        let have = len - start;
        let pad = N - have;
        // Hann window over the N-sample frame (zeros at the front while the buffer fills)
        for i in 0..have {
            let t = i as f32 / (N - 1) as f32;
            let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * t).cos();
            re[pad + i] = self.samples[start + i] * w;
        }
        fft(&mut re, &mut im);

        let bin_hz = self.rate / N as f32;
        let ratio = F_HI / F_LO;
        let mut amps = [0.0f32; BARS];
        let mut peak_amp = 0.0f32;
        for b in 0..BARS {
            let f0 = F_LO * ratio.powf(b as f32 / BARS as f32);
            let f1 = F_LO * ratio.powf((b + 1) as f32 / BARS as f32);
            let k0 = ((f0 / bin_hz).floor() as usize).max(1).min(N / 2 - 1);
            let k1 = ((f1 / bin_hz).ceil() as usize).max(k0 + 1).min(N / 2);
            let mut peak = 0.0f32;
            for k in k0..k1 {
                let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
                peak = peak.max(mag);
            }
            // Hann coherent gain 0.5 → amplitude of a sine = 4*mag/N
            let amp = 4.0 * peak / N as f32;
            amps[b] = amp;
            peak_amp = peak_amp.max(amp);
        }

        self.amps = amps;
        if peak_amp < GATE {
            return false;
        }

        // Auto gain per band: fast attack towards louder content, slow release when it gets
        // quieter. Bands that sit far below the loudest band (or below the noise gate) are
        // treated as silent so hiss is never amplified into bars.
        for i in 0..BARS {
            let a = amps[i];
            let active_band = a >= GATE * 0.5 && a >= peak_amp * 0.02;
            let target = if active_band {
                if a > self.reference[i] {
                    self.reference[i] += (a - self.reference[i]) * 0.5;
                } else {
                    self.reference[i] = (self.reference[i] * 0.994).max(REF_FLOOR);
                }
                let reference = self.reference[i].max(REF_FLOOR);
                let rel = (a / reference).clamp(0.0, 1.0);
                ((rel - 0.10) / 0.90).clamp(0.0, 1.0).powf(0.65)
            } else {
                self.reference[i] = (self.reference[i] * 0.994).max(REF_FLOOR);
                0.0
            };
            let prev = self.bars[i];
            // Fast attack, gentler release: reaches the level quickly, falls smoothly.
            self.bars[i] = if target > prev { prev + (target - prev) * 0.52 } else { prev + (target - prev) * 0.20 };
            if self.bars[i] < 0.004 {
                self.bars[i] = 0.0;
            }
        }
        true
    }

    pub fn is_idle(&self) -> bool {
        self.bars.iter().all(|b| *b == 0.0)
    }
}

/// In-place iterative radix-2 FFT (N must be a power of two).
fn fft(re: &mut [f32; N], im: &mut [f32; N]) {
    let n = N;
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        let half = len / 2;
        let mut i = 0;
        while i < n {
            let mut cr = 1.0f32;
            let mut ci = 0.0f32;
            for k in 0..half {
                let ur = re[i + k];
                let ui = im[i + k];
                let vr = re[i + k + half] * cr - im[i + k + half] * ci;
                let vi = re[i + k + half] * ci + im[i + k + half] * cr;
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + half] = ur - vr;
                im[i + k + half] = ui - vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }
}

impl Drop for Viz {
    fn drop(&mut self) {
        if let Some(c) = &self.client {
            unsafe {
                let _ = c.Stop();
            }
        }
    }
}
