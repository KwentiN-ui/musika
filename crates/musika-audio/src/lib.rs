//! Tonausgabe: spielt einen fertig gerechneten Puffer (Schleife oder einmal) über cpal.
//! Der Audio-Rückruf allokiert nicht und wartet nicht: gesperrt ist der Puffertausch nur kurz,
//! bei Belegung läuft der alte Puffer weiter.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Abtastrate der gerechneten Puffer.
pub const SOURCE_RATE: f64 = 44100.0;

pub type Samples = Arc<Vec<[f32; 2]>>;

/// Gemeinsamer Zustand zwischen Oberfläche und Audio-Rückruf.
pub struct Core {
    buf: Mutex<Samples>,
    /// Position in Abtastwerten des Puffers (f64-Bits)
    pos: AtomicU64,
    playing: AtomicBool,
    looping: AtomicBool,
    /// Noch erlaubte Abtastwerte (Quellrate), danach Stille ohne Fortschritt; `u64::MAX` = unbegrenzt.
    /// Beim Scrubben spielt jede Bewegung nur kurz, bei stillstehender Maus herrscht Stille.
    hold: AtomicU64,
    /// Der Puffer wächst noch: am Ende warten statt von vorn beginnen.
    growing: AtomicBool,
}

impl Default for Core {
    fn default() -> Self {
        Core {
            buf: Mutex::new(Arc::new(vec![])),
            pos: AtomicU64::new(0f64.to_bits()),
            playing: AtomicBool::new(false),
            looping: AtomicBool::new(true),
            hold: AtomicU64::new(u64::MAX),
            growing: AtomicBool::new(false),
        }
    }
}

impl Core {
    pub fn new() -> Arc<Core> {
        Arc::new(Core::default())
    }

    /// Neuen Puffer einsetzen; die Position bleibt (modulo Länge) erhalten.
    pub fn set_buffer(&self, b: Samples) {
        let len = b.len() as f64;
        *self.buf.lock().unwrap() = b;
        if len > 0.0 {
            let p = f64::from_bits(self.pos.load(Ordering::Relaxed));
            self.pos.store((p % len).to_bits(), Ordering::Relaxed);
        }
    }

    pub fn play(&self) {
        self.playing.store(true, Ordering::Relaxed);
    }
    pub fn stop(&self) {
        self.playing.store(false, Ordering::Relaxed);
    }
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }
    pub fn set_growing(&self, g: bool) {
        self.growing.store(g, Ordering::Relaxed);
    }
    pub fn set_looping(&self, l: bool) {
        self.looping.store(l, Ordering::Relaxed);
    }
    pub fn seek_secs(&self, s: f64) {
        self.pos.store((s * SOURCE_RATE).to_bits(), Ordering::Relaxed);
    }
    /// Springen beim Scrubben: spielt von dort nur `burst` Sekunden, dann Stille bis zur nächsten Bewegung.
    pub fn scrub_to(&self, s: f64, burst: f64) {
        self.seek_secs(s);
        self.hold.store((burst * SOURCE_RATE) as u64, Ordering::Relaxed);
    }
    /// Scrubben beendet: normal weiterspielen.
    pub fn release_scrub(&self) {
        self.hold.store(u64::MAX, Ordering::Relaxed);
    }
    pub fn position_secs(&self) -> f64 {
        f64::from_bits(self.pos.load(Ordering::Relaxed)) / SOURCE_RATE
    }

    /// Füllt `out` (verschränkt, `channels` Kanäle) bei Ausgaberate `rate`.
    pub fn fill(&self, out: &mut [f32], channels: usize, rate: f64) {
        out.fill(0.0);
        if !self.playing.load(Ordering::Relaxed) || channels == 0 {
            return;
        }
        if self.hold.load(Ordering::Relaxed) == 0 {
            return;
        }
        let buf = match self.buf.try_lock() {
            Ok(g) => g.clone(),
            Err(_) => return,
        };
        let len = buf.len();
        if len < 2 {
            return;
        }
        let looping = self.looping.load(Ordering::Relaxed);
        let step = SOURCE_RATE / rate;
        let mut pos = f64::from_bits(self.pos.load(Ordering::Relaxed));
        let mut left = self.hold.load(Ordering::Relaxed);
        for frame in out.chunks_mut(channels) {
            if left == 0 {
                break;
            }
            let mut i = pos.floor() as usize;
            if i + 1 >= len {
                if self.growing.load(Ordering::Relaxed) {
                    // Rest ist noch nicht gerechnet: am Ende warten (Stille), nicht von vorn beginnen
                    pos = (len - 1) as f64;
                    break;
                }
                if looping {
                    pos -= len as f64;
                    i = pos.max(0.0).floor() as usize;
                } else {
                    self.playing.store(false, Ordering::Relaxed);
                    pos = 0.0;
                    break;
                }
            }
            let f = (pos - i as f64) as f32;
            let (a, b) = (buf[i], buf[(i + 1) % len]);
            let l = a[0] + (b[0] - a[0]) * f;
            let r = a[1] + (b[1] - a[1]) * f;
            frame[0] = l;
            if channels > 1 {
                frame[1] = r;
            }
            pos += step;
            if left != u64::MAX {
                left = left.saturating_sub(step.ceil() as u64);
            }
        }
        if left != u64::MAX {
            self.hold.store(left, Ordering::Relaxed);
        }
        self.pos.store(pos.to_bits(), Ordering::Relaxed);
    }
}

/// Offener Ausgabestrom (hält den cpal-Strom am Leben).
pub struct Output {
    pub core: Arc<Core>,
    _stream: cpal::Stream,
}

impl Output {
    pub fn start() -> Result<Output, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("No output device found")?;
        let default = device.default_output_config().map_err(|e| e.to_string())?;
        let config = default.config();
        let (channels, rate) = (config.channels as usize, config.sample_rate as f64);
        let core = Core::new();
        let c = core.clone();
        let err = |e| eprintln!("Audio: {e}");
        let stream = match default.sample_format() {
            cpal::SampleFormat::F32 => {
                device.build_output_stream(config, move |d: &mut [f32], _| c.fill(d, channels, rate), err, None)
            }
            cpal::SampleFormat::I16 => {
                let mut tmp: Vec<f32> = vec![0.0; 16384];
                device.build_output_stream(
                    config,
                    move |d: &mut [i16], _| {
                        for chunk in d.chunks_mut(tmp.len()) {
                            let t = &mut tmp[..chunk.len()];
                            c.fill(t, channels, rate);
                            for (o, x) in chunk.iter_mut().zip(t.iter()) {
                                *o = (x.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            }
                        }
                    },
                    err,
                    None,
                )
            }
            other => return Err(format!("Unsupported sample format: {other:?}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Output { core, _stream: stream })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(n: usize) -> Samples {
        Arc::new((0..n).map(|i| [i as f32, -(i as f32)]).collect())
    }

    #[test]
    fn plays_loops_and_stops() {
        let c = Core::new();
        c.set_buffer(ramp(10));
        let mut out = [0.0f32; 8];
        c.fill(&mut out, 2, SOURCE_RATE);
        assert_eq!(out, [0.0; 8], "gestoppt ist still");
        c.play();
        c.fill(&mut out, 2, SOURCE_RATE);
        assert_eq!(out, [0.0, -0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0]);
        let mut big = [0.0f32; 40];
        c.fill(&mut big, 2, SOURCE_RATE);
        assert!(c.is_playing(), "loop keeps running");
        c.set_looping(false);
        c.seek_secs(5.0 / SOURCE_RATE);
        c.fill(&mut big, 2, SOURCE_RATE);
        assert!(!c.is_playing(), "without loop it stops at the end");
    }

    #[test]
    fn scrubbing_plays_a_short_burst_then_goes_silent() {
        let c = Core::new();
        c.set_buffer(ramp(1000));
        c.play();
        c.scrub_to(100.0 / SOURCE_RATE, 20.0 / SOURCE_RATE);
        let mut out = [0.0f32; 80];
        c.fill(&mut out, 2, SOURCE_RATE);
        assert!(out[..40].iter().any(|x| *x != 0.0), "burst");
        assert!(out[44..].iter().all(|x| *x == 0.0), "then silence");
        let pos = c.position_secs();
        c.fill(&mut out, 2, SOURCE_RATE);
        assert_eq!(c.position_secs(), pos, "no progress while held");
        c.release_scrub();
        c.fill(&mut out, 2, SOURCE_RATE);
        assert!(out.iter().any(|x| *x != 0.0));
    }

    #[test]
    fn a_growing_buffer_waits_at_its_end() {
        let c = Core::new();
        c.set_buffer(ramp(10));
        c.set_growing(true);
        c.play();
        let mut out = [0.0f32; 40];
        c.fill(&mut out, 2, SOURCE_RATE);
        assert!(c.is_playing());
        assert!(out[30..].iter().all(|x| *x == 0.0), "silence at the end");
        c.set_buffer(ramp(100));
        c.set_growing(false);
        c.fill(&mut out, 2, SOURCE_RATE);
        assert!(out.iter().any(|x| *x != 0.0), "continues where the old end was");
        assert!(c.position_secs() * SOURCE_RATE > 9.0);
    }

    #[test]
    fn resamples_to_device_rate() {
        let c = Core::new();
        c.set_buffer(ramp(100));
        c.play();
        let mut out = [0.0f32; 4];
        c.fill(&mut out, 1, SOURCE_RATE * 2.0);
        assert_eq!(out, [0.0, 0.5, 1.0, 1.5]);
    }

    #[test]
    fn buffer_swap_keeps_position() {
        let c = Core::new();
        c.set_buffer(ramp(1000));
        c.seek_secs(500.0 / SOURCE_RATE);
        c.set_buffer(ramp(300));
        assert!((c.position_secs() * SOURCE_RATE - 200.0).abs() < 1e-6);
    }
}
