//! Audio Visualizer module (feature `visualizer`).
//!
//! Visualizes **real playing audio** — not a prepared animation. Samples come from
//! [`crate::audio::tap::SampleRing`], a real-time tap on the actual mixed output stream. Two
//! signals are provided: **Frequency Spectrum** (FFT magnitudes) and **Audio Waves** (waveform).
//! Several visual modes, smooth temporal smoothing, configurable sensitivity, and a cheap render
//! budget so CPU/GPU stay low.

use crate::audio::tap::SampleRing;
use std::sync::Arc;

/// Visualizer mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VisualMode {
    /// Bar spectrum (frequency magnitudes).
    #[default]
    SpectrumBars,
    /// Filled spectrum curve.
    SpectrumFilled,
    /// Oscilloscope waveform.
    Waveform,
    /// Circular "radial" spectrum.
    RadialSpectrum,
    /// Simple VU level meter.
    VuMeter,
    /// Spectrum + waveform combined.
    Combined,
}

impl VisualMode {
    pub fn label(self) -> &'static str {
        match self {
            VisualMode::SpectrumBars => "Spectrum",
            VisualMode::SpectrumFilled => "Spectrum (filled)",
            VisualMode::Waveform => "Wave",
            VisualMode::RadialSpectrum => "Radial",
            VisualMode::VuMeter => "VU Meter",
            VisualMode::Combined => "Combined",
        }
    }

    pub const ALL: [VisualMode; 6] = [
        VisualMode::SpectrumBars,
        VisualMode::SpectrumFilled,
        VisualMode::Waveform,
        VisualMode::RadialSpectrum,
        VisualMode::VuMeter,
        VisualMode::Combined,
    ];

    pub fn next(self) -> VisualMode {
        let i = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// Live frame produced from the real signal.
#[derive(Clone, Debug, Default)]
pub struct VisualFrame {
    /// `bands` spectrum magnitudes, normalized ~0..1.
    pub spectrum: Vec<f32>,
    /// Waveform samples, normalized ~-1..1.
    pub waveform: Vec<f32>,
    /// Overall RMS level ~0..1.
    pub rms: f32,
    /// Peak level ~0..1.
    pub peak: f32,
    /// Whether any signal was present.
    pub active: bool,
}

/// Stateful visualizer: pulls from a [`SampleRing`], smooths, applies sensitivity.
pub struct Visualizer {
    tap: Option<Arc<SampleRing>>,
    pub mode: VisualMode,
    /// 0.1..=4.0; multiplies magnitudes.
    pub sensitivity: f32,
    /// FFT size (power of two).
    pub fft_size: usize,
    /// Number of spectrum bands produced.
    pub bands: usize,
    /// Number of waveform points produced.
    pub wave_points: usize,
    /// Smoothing factor 0..1 (0 = no smoothing, higher = smoother). Separate for attack/release.
    pub smoothing: f32,
    prev_spectrum: Vec<f32>,
    prev_wave: Vec<f32>,
}

impl Default for Visualizer {
    fn default() -> Self {
        Visualizer {
            tap: None,
            mode: VisualMode::SpectrumBars,
            sensitivity: 1.0,
            fft_size: 1024,
            bands: 48,
            wave_points: 128,
            smoothing: 0.5,
            prev_spectrum: Vec::new(),
            prev_wave: Vec::new(),
        }
    }
}

impl Visualizer {
    pub fn new(tap: Option<Arc<SampleRing>>) -> Self {
        Visualizer {
            tap,
            ..Default::default()
        }
    }

    pub fn set_tap(&mut self, tap: Option<Arc<SampleRing>>) {
        self.tap = tap;
    }

    pub fn has_signal_source(&self) -> bool {
        self.tap.is_some()
    }

    /// Compute a frame from the **current real audio**. Cheap: one FFT + downsample.
    pub fn frame(&mut self) -> VisualFrame {
        let (samples, rate) = match &self.tap {
            Some(tap) => (tap.latest_mono(self.fft_size), tap.sample_rate()),
            None => (Vec::new(), 48_000),
        };
        let _ = rate;

        let active = samples.iter().any(|s| s.abs() > 1e-4);

        // Waveform: downsample real samples.
        let waveform = downsample(&samples, self.wave_points);

        // Spectrum: FFT magnitudes -> log-spaced bands, normalized.
        let spectrum = spectrum_bands(&samples, self.fft_size, self.bands, self.sensitivity);

        // Temporal smoothing (attack fast, release slow) — purely cosmetic, applied to real data.
        let smoothed_spectrum = smooth(&mut self.prev_spectrum, &spectrum, self.smoothing);
        let smoothed_wave = smooth(&mut self.prev_wave, &waveform, self.smoothing * 0.5);

        let rms = rms(&samples);
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs())).min(1.0);

        VisualFrame {
            spectrum: smoothed_spectrum,
            waveform: smoothed_wave,
            rms: (rms * self.sensitivity).min(1.0),
            peak: (peak * self.sensitivity).min(1.0),
            active,
        }
    }
}

fn smooth(prev: &mut Vec<f32>, current: &[f32], factor: f32) -> Vec<f32> {
    let factor = factor.clamp(0.0, 0.95);
    if prev.len() != current.len() {
        *prev = current.to_vec();
        return current.to_vec();
    }
    for (p, c) in prev.iter_mut().zip(current.iter()) {
        // fast attack, slow release
        let f = if *c > *p { factor * 0.5 } else { factor };
        *p = *p + (*c - *p) * (1.0 - f);
    }
    prev.clone()
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().map(|s| s * s).sum();
    (sum / samples.len() as f32).sqrt().min(1.0)
}

fn downsample(samples: &[f32], n: usize) -> Vec<f32> {
    if n == 0 {
        return Vec::new();
    }
    if samples.is_empty() {
        return vec![0.0; n];
    }
    (0..n)
        .map(|i| {
            let a = i * samples.len() / n;
            let b = ((i + 1) * samples.len() / n).max(a + 1).min(samples.len());
            let slice = &samples[a..b.min(samples.len())];
            if slice.is_empty() {
                0.0
            } else {
                slice.iter().sum::<f32>() / slice.len() as f32
            }
        })
        .collect()
}

/// Compute `bands` log-spaced spectrum magnitudes from real samples via FFT.
pub fn spectrum_bands(samples: &[f32], fft_size: usize, bands: usize, sensitivity: f32) -> Vec<f32> {
    if bands == 0 {
        return Vec::new();
    }
    let n = fft_size.max(16).next_power_of_two();
    // Build complex input, Hann-windowed, zero-padded.
    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    let avail = samples.len().min(n);
    for (i, r) in re.iter_mut().enumerate().take(avail) {
        let w = 0.5 - 0.5 * ((2.0 * std::f32::consts::PI * i as f32) / (n as f32 - 1.0)).cos();
        *r = samples[i] * w;
    }
    fft(&mut re, &mut im);

    // Magnitudes for the lower half (real input).
    let half = n / 2;
    let mag: Vec<f32> = (0..half)
        .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() / n as f32)
        .collect();

    // Log-spaced bands (ignore DC bin 0).
    let min_bin = 1usize;
    let max_bin = half.saturating_sub(1).max(min_bin + 1);
    (0..bands)
        .map(|b| {
            let lo = band_edge(b, bands, min_bin, max_bin);
            let hi = band_edge(b + 1, bands, min_bin, max_bin).max(lo + 1);
            let slice = &mag[lo.min(half - 1)..hi.min(half)];
            let v = if slice.is_empty() {
                0.0
            } else {
                slice.iter().sum::<f32>() / slice.len() as f32
            };
            // sqrt for perceptual scaling + sensitivity
            (v.sqrt() * sensitivity * 8.0).clamp(0.0, 1.0)
        })
        .collect()
}

fn band_edge(b: usize, bands: usize, min_bin: usize, max_bin: usize) -> usize {
    // geometric spacing
    let ratio = (max_bin as f32 / min_bin as f32).powf(b as f32 / bands as f32);
    ((min_bin as f32 * ratio).round() as usize).clamp(min_bin, max_bin)
}

/// In-place iterative radix-2 Cooley–Tukey FFT. `re`/`im` length must be a power of two.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    if n <= 1 {
        return;
    }
    // bit-reversal permutation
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
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let half = len / 2;
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let a = i + k;
                let b = i + k + half;
                let t_re = w_re * re[b] - w_im * im[b];
                let t_im = w_re * im[b] + w_im * re[b];
                re[b] = re[a] - t_re;
                im[b] = im[a] - t_im;
                re[a] += t_re;
                im[a] += t_im;
                let nw_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = nw_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_of_silence_is_zero() {
        let mut re = vec![0.0; 16];
        let mut im = vec![0.0; 16];
        fft(&mut re, &mut im);
        assert!(re.iter().all(|x| x.abs() < 1e-6));
        assert!(im.iter().all(|x| x.abs() < 1e-6));
    }

    #[test]
    fn fft_detects_pure_tone_energy() {
        // A pure sine at bin 2 of 16 has all energy at bin 2.
        let n = 16;
        let mut re: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 2.0 * i as f32 / n as f32).sin())
            .collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        let mag = |k: usize| (re[k] * re[k] + im[k] * im[k]).sqrt();
        assert!(mag(2) > 1.0, "energy at bin 2");
        assert!(mag(5) < 0.5, "little energy elsewhere");
    }

    #[test]
    fn spectrum_bands_silence_is_quiet() {
        let bands = spectrum_bands(&[0.0; 1024], 1024, 16, 1.0);
        assert_eq!(bands.len(), 16);
        assert!(bands.iter().all(|b| *b < 0.01));
    }

    #[test]
    fn spectrum_bands_tone_is_not_silent() {
        let n = 1024;
        let samples: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 20.0 * i as f32 / n as f32).sin())
            .collect();
        let bands = spectrum_bands(&samples, n, 16, 1.0);
        assert!(bands.iter().any(|b| *b > 0.05), "tone produces energy: {bands:?}");
    }

    #[test]
    fn visualizer_uses_real_tap() {
        let tap = Arc::new(SampleRing::new(48_000));
        let mut v = Visualizer::new(Some(tap.clone()));
        assert!(v.has_signal_source());
        // feed real samples
        let n = 2048;
        let samples: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 100.0 * i as f32 / 48_000.0).sin())
            .collect();
        tap.push(&samples.iter().flat_map(|s| [*s, *s]).collect::<Vec<f32>>());
        let frame = v.frame();
        assert!(frame.active);
        assert!(frame.spectrum.iter().any(|b| *b > 0.01));
        assert!(!frame.waveform.is_empty());
    }

    #[test]
    fn visualizer_without_source_is_quiet() {
        let mut v = Visualizer::new(None);
        let f = v.frame();
        assert!(!f.active);
        assert!(f.spectrum.iter().all(|b| *b < 1e-6));
    }

    #[test]
    fn modes_cycle() {
        let mut m = VisualMode::SpectrumBars;
        let start = m;
        for _ in 0..VisualMode::ALL.len() {
            m = m.next();
        }
        assert_eq!(m, start);
    }
}
