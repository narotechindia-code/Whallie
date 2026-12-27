use parking_lot::Mutex;
use rustfft::{num_complex::Complex, Fft, FftPlanner};
use std::f32::consts::PI;
use std::sync::Arc;

pub const FFT_SIZE: usize = 2048;
pub const SPECTRUM_BINS: usize = 64;
pub const WAVEFORM_SAMPLES: usize = 128;

#[derive(Clone)]
pub struct AudioAnalysisSnapshot {
    pub spectrum: [f32; SPECTRUM_BINS],
    pub waveform: [f32; WAVEFORM_SAMPLES],
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub energy: f32,
    pub peak: f32,
    pub is_live: bool,
}

impl Default for AudioAnalysisSnapshot {
    fn default() -> Self {
        Self {
            spectrum: [0.0; SPECTRUM_BINS],
            waveform: [0.0; WAVEFORM_SAMPLES],
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            energy: 0.0,
            peak: 0.0,
            is_live: false,
        }
    }
}

struct SharedRing {
    samples: Vec<f32>,
    write_pos: usize,
    sample_rate: u32,
    active: bool,
}

#[derive(Clone)]
pub struct AudioAnalyzer {
    ring: Arc<Mutex<SharedRing>>,
    fft: Arc<dyn Fft<f32>>,
    window: Arc<Vec<f32>>,
    state: Arc<Mutex<AnalyzerState>>,
}

struct AnalyzerState {
    smooth_bins: [f32; SPECTRUM_BINS],
    smooth_wave: [f32; WAVEFORM_SAMPLES],
    bass: f32,
    mid: f32,
    treble: f32,
    energy: f32,
    peak: f32,
}

impl AudioAnalyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect();
        Self {
            ring: Arc::new(Mutex::new(SharedRing {
                samples: vec![0.0; FFT_SIZE * 2],
                write_pos: 0,
                sample_rate: 44100,
                active: false,
            })),
            fft,
            window: Arc::new(window),
            state: Arc::new(Mutex::new(AnalyzerState {
                smooth_bins: [0.0; SPECTRUM_BINS],
                smooth_wave: [0.0; WAVEFORM_SAMPLES],
                bass: 0.0,
                mid: 0.0,
                treble: 0.0,
                energy: 0.0,
                peak: 0.0,
            })),
        }
    }

    pub fn set_sample_rate(&self, sr: u32) {
        self.ring.lock().sample_rate = sr.max(8000);
    }

    pub fn set_active(&self, active: bool) {
        let mut r = self.ring.lock();
        r.active = active;
        if !active {
            r.samples.fill(0.0);
        }
    }

    #[inline]
    pub fn push_mono(&self, sample: f32) {
        if let Some(mut r) = self.ring.try_lock() {
            let wp = r.write_pos;
            r.samples[wp] = sample;
            r.write_pos = (wp + 1) % r.samples.len();
            r.active = true;
        }
    }

    /// Runs 2048-point Hann-windowed FFT and returns smoothed frequency & waveform snapshot.
    pub fn compute_snapshot(&self, smoothing: f32, sensitivity: f32, playing: bool) -> AudioAnalysisSnapshot {
        let (buf, sr, active) = {
            let r = self.ring.lock();
            if !playing || !r.active {
                (Vec::new(), r.sample_rate, false)
            } else {
                let mut out = vec![0.0f32; FFT_SIZE];
                let len = r.samples.len();
                let start = (r.write_pos + len - FFT_SIZE) % len;
                for i in 0..FFT_SIZE {
                    out[i] = r.samples[(start + i) % len];
                }
                (out, r.sample_rate, true)
            }
        };

        let mut st = self.state.lock();
        let atk = 0.55;
        let dec = (1.0 - smoothing.clamp(0.1, 0.96)).max(0.04);

        if !active || buf.is_empty() {
            // Smoothly decay to zero when paused/stopped (zero fake idle bounce!)
            for b in &mut st.smooth_bins {
                *b *= 0.86;
            }
            for w in &mut st.smooth_wave {
                *w *= 0.84;
            }
            st.bass *= 0.85;
            st.mid *= 0.85;
            st.treble *= 0.85;
            st.energy *= 0.85;
            st.peak *= 0.85;
            return AudioAnalysisSnapshot {
                spectrum: st.smooth_bins,
                waveform: st.smooth_wave,
                bass: st.bass,
                mid: st.mid,
                treble: st.treble,
                energy: st.energy,
                peak: st.peak,
                is_live: false,
            };
        }

        // Waveform downsample + peak
        let mut peak = 0.0f32;
        let step = FFT_SIZE / WAVEFORM_SAMPLES;
        for i in 0..WAVEFORM_SAMPLES {
            let s = buf[i * step];
            peak = peak.max(s.abs());
            st.smooth_wave[i] = st.smooth_wave[i] * 0.45 + s * 0.55;
        }

        // FFT
        let mut complex: Vec<Complex<f32>> = buf
            .iter()
            .zip(self.window.iter())
            .map(|(s, w)| Complex::new(s * w, 0.0))
            .collect();
        self.fft.process(&mut complex);

        let nyquist = sr as f32 / 2.0;
        let bin_hz = nyquist / (FFT_SIZE / 2) as f32;
        let f_min = 24.0f32;
        let f_max = 17500.0f32.min(nyquist);
        let log_ratio = (f_max / f_min).ln();
        let sens = sensitivity.clamp(0.3, 3.0);

        let mut bass_acc = 0.0f32;
        let mut mid_acc = 0.0f32;
        let mut treble_acc = 0.0f32;
        let mut bass_n = 0.0f32;
        let mut mid_n = 0.0f32;
        let mut treble_n = 0.0f32;

        for i in 0..SPECTRUM_BINS {
            let t0 = i as f32 / SPECTRUM_BINS as f32;
            let t1 = (i + 1) as f32 / SPECTRUM_BINS as f32;
            let hz0 = f_min * (log_ratio * t0).exp();
            let hz1 = f_min * (log_ratio * t1).exp();
            let b0 = ((hz0 / bin_hz) as usize).clamp(1, FFT_SIZE / 2 - 2);
            let b1 = ((hz1 / bin_hz) as usize).clamp(b0 + 1, FFT_SIZE / 2 - 1);

            let mut max_mag = 0.0f32;
            for b in b0..b1 {
                let m = complex[b].norm() / (FFT_SIZE as f32 * 0.25);
                if m > max_mag {
                    max_mag = m;
                }
            }
            // Perceptual weighting: slightly lift upper frequencies
            let tilt = 1.0 + t0 * 1.35;
            let val = ((max_mag * tilt * sens).sqrt()).clamp(0.0, 1.35).min(1.0);

            let prev = st.smooth_bins[i];
            st.smooth_bins[i] = if val > prev {
                prev + (val - prev) * atk
            } else {
                prev + (val - prev) * dec
            };

            let center_hz = (hz0 + hz1) * 0.5;
            if center_hz < 220.0 {
                bass_acc += st.smooth_bins[i];
                bass_n += 1.0;
            } else if center_hz < 2400.0 {
                mid_acc += st.smooth_bins[i];
                mid_n += 1.0;
            } else {
                treble_acc += st.smooth_bins[i];
                treble_n += 1.0;
            }
        }

        st.bass = if bass_n > 0.0 { bass_acc / bass_n } else { 0.0 };
        st.mid = if mid_n > 0.0 { mid_acc / mid_n } else { 0.0 };
        st.treble = if treble_n > 0.0 { treble_acc / treble_n } else { 0.0 };
        st.energy = (st.bass * 0.45 + st.mid * 0.35 + st.treble * 0.20).clamp(0.0, 1.0);
        st.peak = st.peak * 0.72 + peak * 0.28;

        AudioAnalysisSnapshot {
            spectrum: st.smooth_bins,
            waveform: st.smooth_wave,
            bass: st.bass,
            mid: st.mid,
            treble: st.treble,
            energy: st.energy,
            peak: st.peak,
            is_live: true,
        }
    }
}
