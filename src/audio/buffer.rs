use parking_lot::Mutex;

pub(super) const INITIAL_CAPACITY: usize = 16000 * 30;
pub(super) const DEFAULT_MAX_SAMPLES: usize = 48000 * 15;

struct BufferState {
    samples: Vec<f32>,
    dropped_samples: usize,
}

pub(super) struct AudioBuffer {
    state: Mutex<BufferState>,
    max_samples: usize,
}

impl Default for AudioBuffer {
    fn default() -> Self {
        Self::with_max_samples(DEFAULT_MAX_SAMPLES)
    }
}

pub(super) fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq: f32 = 0.0;
    let chunks = samples.chunks_exact(4);
    let remainder = chunks.remainder();
    for chunk in chunks {
        sum_sq +=
            chunk[0] * chunk[0] + chunk[1] * chunk[1] + chunk[2] * chunk[2] + chunk[3] * chunk[3];
    }
    for &s in remainder {
        sum_sq += s * s;
    }
    (sum_sq / samples.len() as f32).sqrt()
}

impl AudioBuffer {
    pub fn with_max_samples(max_samples: usize) -> Self {
        let max_samples = max_samples.max(1);
        Self {
            state: Mutex::new(BufferState {
                samples: Vec::with_capacity(INITIAL_CAPACITY.min(max_samples)),
                dropped_samples: 0,
            }),
            max_samples,
        }
    }

    pub fn extend_samples<I: IntoIterator<Item = f32>>(&self, iter: I) {
        let mut state = self.state.lock();
        state.samples.extend(iter);
        if state.samples.len() > self.max_samples {
            let overflow = state.samples.len() - self.max_samples;
            state.samples.drain(..overflow);
            state.dropped_samples += overflow;
        }
    }

    /// Swaps out all buffered samples into `destination` and returns how many
    /// oldest samples were dropped due to buffer overflow since the last drain.
    pub fn drain_into(&self, destination: &mut Vec<f32>) -> usize {
        destination.clear();
        let mut state = self.state.lock();
        if !state.samples.is_empty() {
            std::mem::swap(&mut state.samples, destination);
        }
        std::mem::take(&mut state.dropped_samples)
    }

    #[cfg(test)]
    pub fn check_new_audio(&self, since: usize, min_total: usize) -> Option<(f32, usize)> {
        let state = self.state.lock();
        if state.samples.len() < min_total || state.samples.len() <= since {
            return None;
        }
        let rms = compute_rms(&state.samples[since..]);
        Some((rms, state.samples.len()))
    }

    #[cfg(test)]
    pub fn discard(&self) {
        let mut state = self.state.lock();
        state.samples.clear();
        state.dropped_samples = 0;
    }

    #[cfg(test)]
    pub fn take_prefix_into(&self, destination: &mut Vec<f32>, max_samples: usize) -> bool {
        assert!(max_samples > 0);
        destination.clear();
        if destination.capacity() < INITIAL_CAPACITY {
            destination.reserve(INITIAL_CAPACITY);
        }
        let mut state = self.state.lock();
        let pending = &mut state.samples;
        if pending.len() <= max_samples {
            std::mem::swap(&mut *pending, destination);
        } else {
            destination.extend_from_slice(&pending[..max_samples]);
            pending.drain(..max_samples);
        }
        !destination.is_empty()
    }
}
