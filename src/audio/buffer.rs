use parking_lot::Mutex;

pub(super) const INITIAL_CAPACITY: usize = 16000 * 30;

pub(super) struct AudioBuffer {
    samples: Mutex<Vec<f32>>,
}

impl Default for AudioBuffer {
    fn default() -> Self {
        Self {
            samples: Mutex::new(Vec::with_capacity(INITIAL_CAPACITY)),
        }
    }
}

impl AudioBuffer {
    pub fn extend_samples<I: IntoIterator<Item = f32>>(&self, iter: I) {
        let mut buffer = self.samples.lock();
        buffer.extend(iter);
    }

    pub fn check_new_audio(&self, since: usize, min_total: usize) -> Option<(f32, usize)> {
        let buffer = self.samples.lock();
        if buffer.len() < min_total || buffer.len() <= since {
            return None;
        }
        let new_samples = &buffer[since..];
        let mut sum_sq: f32 = 0.0;
        let chunks = new_samples.chunks_exact(4);
        let remainder = chunks.remainder();
        for chunk in chunks {
            sum_sq += chunk[0] * chunk[0]
                + chunk[1] * chunk[1]
                + chunk[2] * chunk[2]
                + chunk[3] * chunk[3];
        }
        for &s in remainder {
            sum_sq += s * s;
        }
        let rms = (sum_sq / new_samples.len() as f32).sqrt();
        Some((rms, buffer.len()))
    }

    pub fn discard(&self) {
        self.samples.lock().clear();
    }

    pub fn take_prefix_into(&self, destination: &mut Vec<f32>, max_samples: usize) -> bool {
        assert!(max_samples > 0);
        destination.clear();
        if destination.capacity() < INITIAL_CAPACITY {
            destination.reserve(INITIAL_CAPACITY);
        }
        let mut pending = self.samples.lock();
        if pending.len() <= max_samples {
            std::mem::swap(&mut *pending, destination);
        } else {
            destination.extend_from_slice(&pending[..max_samples]);
            pending.drain(..max_samples);
        }
        !destination.is_empty()
    }
}
