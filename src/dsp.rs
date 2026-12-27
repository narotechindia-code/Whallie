//! Real-time stereo audio DSP pipeline for Whallie.
//!
//! Processing order:
//! 1. Preamp + 10-band peaking biquad equalizer (bypassable)
//! 2. Bass enhancement (85 Hz low-shelf + gentle harmonic warmth)
//! 3. Stereo width (Mid/Side matrix scaling)
//! 4. Stereo spatial ambience (decorrelated early-reflection crossfeed — stereo only, NOT multichannel)
//! 5. Algorithmic stereo reverb (4 damped comb + 2 series allpass, Schroeder/Freeverb-style)
//! 6. Sound enhancement (9 kHz high-shelf air)
//! 7. Soft-clip safety limiter preventing digital clipping and sudden volume spikes

use crate::models::{AmbienceConfig, EqualizerConfig, EQ_FREQUENCIES};
use std::f32::consts::PI;

#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }
}

impl Biquad {
    fn set_peaking(&mut self, sample_rate: f32, freq: f32, q: f32, gain_db: f32) {
        let clamped_f = freq.clamp(20.0, sample_rate * 0.45);
        let a = 10.0f32.powf(gain_db.clamp(-12.0, 12.0) / 40.0);
        let w0 = 2.0 * PI * clamped_f / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    fn set_low_shelf(&mut self, sample_rate: f32, freq: f32, gain_db: f32) {
        let clamped_f = freq.clamp(20.0, sample_rate * 0.4);
        let a = 10.0f32.powf(gain_db.clamp(-12.0, 12.0) / 40.0);
        let w0 = 2.0 * PI * clamped_f / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / 2.0 * 2.0f32.sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    fn set_high_shelf(&mut self, sample_rate: f32, freq: f32, gain_db: f32) {
        let clamped_f = freq.clamp(500.0, sample_rate * 0.45);
        let a = 10.0f32.powf(gain_db.clamp(-12.0, 12.0) / 40.0);
        let w0 = 2.0 * PI * clamped_f / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / 2.0 * 2.0f32.sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        let out_l = self.b0 * l + self.z1_l;
        self.z1_l = self.b1 * l - self.a1 * out_l + self.z2_l;
        self.z2_l = self.b2 * l - self.a2 * out_l;

        let out_r = self.b0 * r + self.z1_r;
        self.z1_r = self.b1 * r - self.a1 * out_r + self.z2_r;
        self.z2_r = self.b2 * r - self.a2 * out_r;

        // Guard against denormals
        if self.z1_l.abs() < 1e-20 { self.z1_l = 0.0; }
        if self.z2_l.abs() < 1e-20 { self.z2_l = 0.0; }
        if self.z1_r.abs() < 1e-20 { self.z1_r = 0.0; }
        if self.z2_r.abs() < 1e-20 { self.z2_r = 0.0; }
        (out_l, out_r)
    }

    fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }
}

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    filter_store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
            filter_store: 0.0,
        }
    }
    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.filter_store = out * (1.0 - damp) + self.filter_store * damp;
        if self.filter_store.abs() < 1e-20 {
            self.filter_store = 0.0;
        }
        self.buf[self.idx] = input + self.filter_store * feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.filter_store = 0.0;
        self.idx = 0;
    }
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
        }
    }
    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let out = -input + buf_out;
        self.buf[self.idx] = input + buf_out * 0.5;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }
}

struct DelayLine {
    buf: Vec<f32>,
    idx: usize,
    lp: f32,
}

impl DelayLine {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
            lp: 0.0,
        }
    }
    #[inline]
    fn push_read(&mut self, x: f32) -> f32 {
        let out = self.buf[self.idx];
        self.lp = self.lp * 0.45 + out * 0.55;
        self.buf[self.idx] = x;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        self.lp
    }
    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.lp = 0.0;
        self.idx = 0;
    }
}

pub struct DspProcessor {
    sample_rate: f32,
    eq_bands: [Biquad; 10],
    preamp_lin: f32,
    bass_shelf: Biquad,
    air_shelf: Biquad,
    combs_l: [Comb; 4],
    combs_r: [Comb; 4],
    ap_l: [Allpass; 2],
    ap_r: [Allpass; 2],
    spatial_l: DelayLine,
    spatial_r: DelayLine,
    eq_sig: [f32; 11],
    bass_sig: f32,
    air_sig: f32,
    smooth_gain: f32,
}

impl DspProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate.max(8000)) as f32;
        let s = |ms: f32| -> usize { ((ms / 1000.0) * sr).round().max(1.0) as usize };
        Self {
            sample_rate: sr,
            eq_bands: [Biquad::default(); 10],
            preamp_lin: 1.0,
            bass_shelf: Biquad::default(),
            air_shelf: Biquad::default(),
            combs_l: [Comb::new(s(29.7)), Comb::new(s(37.1)), Comb::new(s(41.1)), Comb::new(s(43.7))],
            combs_r: [Comb::new(s(30.9)), Comb::new(s(38.3)), Comb::new(s(42.2)), Comb::new(s(44.9))],
            ap_l: [Allpass::new(s(5.0)), Allpass::new(s(1.7))],
            ap_r: [Allpass::new(s(5.6)), Allpass::new(s(2.1))],
            spatial_l: DelayLine::new(s(11.3)),
            spatial_r: DelayLine::new(s(16.7)),
            eq_sig: [f32::NAN; 11],
            bass_sig: f32::NAN,
            air_sig: f32::NAN,
            smooth_gain: 1.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        if (sample_rate as f32 - self.sample_rate).abs() > 1.0 {
            *self = Self::new(sample_rate);
        }
    }

    pub fn reset_state(&mut self) {
        for b in &mut self.eq_bands {
            b.reset();
        }
        self.bass_shelf.reset();
        self.air_shelf.reset();
        for c in &mut self.combs_l { c.clear(); }
        for c in &mut self.combs_r { c.clear(); }
        for a in &mut self.ap_l { a.clear(); }
        for a in &mut self.ap_r { a.clear(); }
        self.spatial_l.clear();
        self.spatial_r.clear();
    }

    fn update_eq(&mut self, eq: &EqualizerConfig) {
        let mut changed = (eq.preamp_db - self.eq_sig[10]).abs() > 0.01 || self.eq_sig[10].is_nan();
        if changed {
            self.eq_sig[10] = eq.preamp_db;
            self.preamp_lin = 10.0f32.powf(eq.preamp_db.clamp(-12.0, 12.0) / 20.0);
        }
        for i in 0..10 {
            if (eq.bands_db[i] - self.eq_sig[i]).abs() > 0.01 || self.eq_sig[i].is_nan() {
                self.eq_sig[i] = eq.bands_db[i];
                self.eq_bands[i].set_peaking(
                    self.sample_rate,
                    EQ_FREQUENCIES[i],
                    1.41,
                    eq.bands_db[i],
                );
                changed = true;
            }
        }
        let _ = changed;
    }

    #[inline]
    fn soft_limit(x: f32) -> f32 {
        let ax = x.abs();
        if ax <= 0.92 {
            x
        } else {
            let excess = ax - 0.92;
            let limited = 0.92 + 0.08 * (excess / 0.08).tanh();
            x.signum() * limited
        }
    }

    /// Processes an interleaved stereo f32 slice in-place.
    /// `pre_tap` receives mono samples BEFORE DSP if provided; `post_tap` AFTER DSP.
    pub fn process_block<F1, F2>(
        &mut self,
        samples: &mut [f32],
        eq: &EqualizerConfig,
        amb: &AmbienceConfig,
        target_gain: f32,
        mut pre_tap: F1,
        mut post_tap: F2,
    ) where
        F1: FnMut(f32),
        F2: FnMut(f32),
    {
        if eq.enabled {
            self.update_eq(eq);
        }
        let amb_audio = amb.mode.audio_active() && !amb.bypass_all_dsp;

        if amb_audio && amb.bass_boost_enabled {
            let target_bass = amb.bass_boost_db.clamp(0.0, 9.0);
            if (target_bass - self.bass_sig).abs() > 0.02 || self.bass_sig.is_nan() {
                self.bass_sig = target_bass;
                self.bass_shelf.set_low_shelf(self.sample_rate, 85.0, target_bass);
            }
        }

        if amb_audio && amb.sound_enhance_enabled {
            let target_air = (amb.sound_enhance_amount.clamp(0.0, 1.0)) * 3.8;
            if (target_air - self.air_sig).abs() > 0.02 || self.air_sig.is_nan() {
                self.air_sig = target_air;
                self.air_shelf.set_high_shelf(self.sample_rate, 9000.0, target_air);
            }
        }

        let gain_coeff = (-1.0 / (0.012 * self.sample_rate)).exp();
        let rev_feedback = (0.45 + amb.reverb_room_size.clamp(0.0, 1.0) * 0.42).min(0.88);
        let rev_damp = 0.12 + amb.reverb_damping.clamp(0.0, 1.0) * 0.70;
        let rev_mix = amb.reverb_mix.clamp(0.0, 0.75);
        let spatial_amt = amb.spatial_amount.clamp(0.0, 1.0) * 0.34;
        let width = amb.stereo_width.clamp(0.0, 2.0);
        let harm_drive = amb.bass_boost_db.clamp(0.0, 9.0) * 0.012;

        // Gentle headroom compensation when EQ + Ambience are both active to prevent spikes
        let eq_headroom = if eq.enabled && amb_audio { 0.88 } else { 1.0 };

        for frame in samples.chunks_exact_mut(2) {
            let mut l = frame[0];
            let mut r = frame[1];
            pre_tap(0.5 * (l + r));

            // 1. 10-band EQ + Preamp
            if eq.enabled {
                l *= self.preamp_lin * eq_headroom;
                r *= self.preamp_lin * eq_headroom;
                for band in &mut self.eq_bands {
                    let (nl, nr) = band.process_stereo(l, r);
                    l = nl;
                    r = nr;
                }
            }

            // 2. Ambience DSP Chain (stereo)
            if amb_audio {
                // Bass enhancement
                if amb.bass_boost_enabled {
                    let (bl, br) = self.bass_shelf.process_stereo(l, r);
                    l = bl + harm_drive * (bl * 1.4).tanh();
                    r = br + harm_drive * (br * 1.4).tanh();
                }

                // Stereo Width (M/S)
                if amb.stereo_width_enabled {
                    let mid = 0.5 * (l + r);
                    let side = 0.5 * (l - r) * width;
                    l = mid + side;
                    r = mid - side;
                }

                // Stereo Spatial Ambience (early-reflection crossfeed)
                if amb.spatial_enabled && spatial_amt > 0.001 {
                    let dl = self.spatial_l.push_read(l);
                    let dr = self.spatial_r.push_read(r);
                    l = l + dr * spatial_amt - dl * (spatial_amt * 0.25);
                    r = r + dl * spatial_amt - dr * (spatial_amt * 0.25);
                }

                // Algorithmic Stereo Reverb
                if amb.reverb_enabled && rev_mix > 0.001 {
                    let input = 0.5 * (l + r) * 0.25;
                    let mut wl = 0.0f32;
                    let mut wr = 0.0f32;
                    for c in &mut self.combs_l {
                        wl += c.process(input, rev_feedback, rev_damp);
                    }
                    for c in &mut self.combs_r {
                        wr += c.process(input, rev_feedback, rev_damp);
                    }
                    for a in &mut self.ap_l {
                        wl = a.process(wl);
                    }
                    for a in &mut self.ap_r {
                        wr = a.process(wr);
                    }
                    l = l * (1.0 - rev_mix * 0.35) + wl * rev_mix;
                    r = r * (1.0 - rev_mix * 0.35) + wr * rev_mix;
                }

                // Sound enhancement (air shelf)
                if amb.sound_enhance_enabled {
                    let (al, ar) = self.air_shelf.process_stereo(l, r);
                    l = al;
                    r = ar;
                }
            }

            // Soft-clip safety limiter
            l = Self::soft_limit(l);
            r = Self::soft_limit(r);

            // Tap post-DSP BEFORE mute/volume scaling so visuals reflect true signal energy
            post_tap(0.5 * (l + r));

            // Smooth gain ramp (avoids clicks/pops)
            self.smooth_gain = self.smooth_gain * gain_coeff + target_gain * (1.0 - gain_coeff);
            frame[0] = l * self.smooth_gain;
            frame[1] = r * self.smooth_gain;
        }
    }
}

/// Builds an equivalent `libmpv` audio filter string for video / fallback playback
/// so the equalizer and basic enhancements stay genuinely active across both engines.
pub fn build_mpv_af(eq: &EqualizerConfig, amb: &AmbienceConfig) -> String {
    let mut filters = Vec::new();
    let amb_audio = amb.mode.audio_active() && !amb.bypass_all_dsp;

    if eq.enabled {
        if eq.preamp_db.abs() > 0.1 {
            filters.push(format!("volume={:.1}dB", eq.preamp_db.clamp(-12.0, 12.0)));
        }
        for (i, &freq) in EQ_FREQUENCIES.iter().enumerate() {
            let g = eq.bands_db[i].clamp(-12.0, 12.0);
            if g.abs() > 0.15 {
                filters.push(format!(
                    "equalizer=f={:.1}:t=q:w=1.41:g={:.1}",
                    freq, g
                ));
            }
        }
    }
    if amb_audio {
        if amb.bass_boost_enabled && amb.bass_boost_db > 0.1 {
            filters.push(format!(
                "bass=g={:.1}:f=85:w=0.7",
                amb.bass_boost_db.clamp(0.0, 9.0)
            ));
        }
        if amb.stereo_width_enabled && (amb.stereo_width - 1.0).abs() > 0.05 {
            let w = amb.stereo_width.clamp(0.1, 2.0);
            filters.push(format!("extrastereo=m={:.2}", w));
        }
        if amb.reverb_enabled && amb.reverb_mix > 0.05 {
            let delay_ms = (35.0 + amb.reverb_room_size * 55.0).round() as u32;
            let decay = (0.18 + amb.reverb_mix * 0.42).clamp(0.1, 0.6);
            filters.push(format!("aecho=0.82:0.78:{}:{:.2}", delay_ms, decay));
        }
        if amb.sound_enhance_enabled && amb.sound_enhance_amount > 0.05 {
            let g = amb.sound_enhance_amount.clamp(0.0, 1.0) * 3.5;
            filters.push(format!("treble=g={:.1}:f=9000:w=0.7", g));
        }
        // Limiter to avoid clipping
        filters.push("alimiter=limit=0.95:attack=5:release=50".to_string());
    }
    filters.join(",")
}
