//! Real-time sample tap for the audio visualizer.
//!
//! The mixer writes its final interleaved-stereo output blocks into a lock-free-ish ring buffer
//! (short critical sections). The visualizer reads a snapshot — **real playing audio**, never a
//! canned animation. Capacity is small (a fraction of a second); old samples are overwritten.

use std::sync::Mutex;

/// Number of interleaved-stereo f32 samples retained.
pub const RING_CAPACITY: usize = 8192;

pub struct SampleRing {
    buf: Mutex<RingBuf>,
}

struct RingBuf {
    data: Vec<f32>,
    /// Write cursor (next write position).
    pos: usize,
    /// Total samples ever written (for "how much is available").
    written: u64,
    sample_rate: u32,
}

impl SampleRing {
    pub fn new(sample_rate: u32) -> SampleRing {
        SampleRing {
            buf: Mutex::new(RingBuf {
                data: vec![0.0; RING_CAPACITY],
                pos: 0,
                written: 0,
                sample_rate: sample_rate.max(1),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RingBuf> {
        self.buf.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Append interleaved-stereo samples. Called from the audio thread; no allocation.
    pub fn push(&self, samples: &[f32]) {
        let mut g = self.lock();
        for &s in samples {
            let s = if s.is_finite() { s } else { 0.0 };
            let len = g.data.len();
            let pos = g.pos;
            g.data[pos] = s;
            g.pos = (pos + 1) % len;
            g.written += 1;
        }
    }

    /// Set the sample rate (output may open at a device rate).
    pub fn set_sample_rate(&self, rate: u32) {
        self.lock().sample_rate = rate.max(1);
    }

    pub fn sample_rate(&self) -> u32 {
        self.lock().sample_rate
    }

    /// Latest `n` samples in chronological order (oldest first). Fewer if not yet available.
    pub fn latest(&self, n: usize) -> Vec<f32> {
        let g = self.lock();
        let available = (g.written as usize).min(g.data.len()).min(n);
        let len = g.data.len();
        let mut out = Vec::with_capacity(available);
        // start index of the oldest requested sample
        let start = (g.pos + len - available) % len;
        for i in 0..available {
            out.push(g.data[(start + i) % len]);
        }
        out
    }

    /// Latest `n` **mono** samples (average of L/R), chronological order. Real signal.
    pub fn latest_mono(&self, n: usize) -> Vec<f32> {
        let stereo = self.latest(n.saturating_mul(2));
        let mut out = Vec::with_capacity(stereo.len() / 2);
        let mut i = 0;
        while i + 1 < stereo.len() {
            out.push((stereo[i] + stereo[i + 1]) * 0.5);
            i += 2;
        }
        out
    }

    /// Total samples written since creation.
    pub fn written(&self) -> u64 {
        self.lock().written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_keeps_chronological_order() {
        let r = SampleRing::new(48_000);
        r.push(&[1.0, 1.0, 2.0, 2.0, 3.0, 3.0]);
        assert_eq!(r.latest(6), vec![1.0, 1.0, 2.0, 2.0, 3.0, 3.0]);
        assert_eq!(r.latest_mono(3), vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn ring_wraps() {
        let r = SampleRing::new(48_000);
        for i in 0..(RING_CAPACITY + 10) {
            let v = i as f32;
            r.push(&[v, v]);
        }
        let latest = r.latest(2);
        assert_eq!(latest.len(), 2);
        // newest samples retained
        assert!(latest[1] >= (RING_CAPACITY + 9) as f32 - 1.0);
    }

    #[test]
    fn nonfinite_becomes_silence() {
        let r = SampleRing::new(48_000);
        r.push(&[f32::NAN, f32::INFINITY]);
        assert_eq!(r.latest(1), vec![0.0]);
    }
}
