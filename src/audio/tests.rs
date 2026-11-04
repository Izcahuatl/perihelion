use super::buffer::AudioBuffer;
use super::resample_linear;
use std::sync::atomic::{AtomicBool, Ordering};

fn fixture() -> Vec<f32> {
    (0..4411)
        .map(|i| (((i * 7919 + 17) % 65536) - 32768) as f32 / 32768.0)
        .collect()
}

fn fingerprint(samples: &[f32]) -> u64 {
    samples
        .iter()
        .flat_map(|s| s.to_bits().to_le_bytes())
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn resampling_matches_pre_refactor_sample_bits() {
    let cases = [
        (16000, 16000, 4411, 0x3bafd527e045b732),
        (44100, 16000, 1600, 0x3f98959042d1d6f7),
        (48000, 16000, 1470, 0x6d5983a8f5c8ee66),
        (8000, 16000, 8822, 0x4e44b9011bf711f9),
        (22050, 16000, 3201, 0x67f7252979ad9885),
        (96000, 16000, 735, 0xb6264612bf03a6d6),
    ];
    let input = fixture();
    let mut scratch = Vec::new();
    for (in_rate, out_rate, len, hash) in cases {
        let output = resample_linear(&input, in_rate, out_rate, &mut scratch);
        assert_eq!(output.len(), len, "{in_rate} -> {out_rate}");
        assert_eq!(fingerprint(output), hash, "{in_rate} -> {out_rate}");
    }
}

#[test]
fn matching_rate_borrows_original_audio() {
    let input = fixture();
    let mut scratch = vec![123.0];
    let output = resample_linear(&input, 16000, 16000, &mut scratch);
    assert_eq!(output.as_ptr(), input.as_ptr());
    assert_eq!(scratch, [123.0]);
}

#[test]
fn resampling_handles_empty_and_single_sample_buffers() {
    let mut scratch = vec![123.0; 10];
    for rate in [8000, 16000, 44100, 48000] {
        assert!(resample_linear(&[], rate, 16000, &mut scratch).is_empty());
        let output = resample_linear(&[0.25], rate, 16000, &mut scratch);
        assert_eq!(
            output,
            if rate == 8000 {
                &[0.25, 0.25][..]
            } else {
                &[0.25][..]
            }
        );
    }
}

#[test]
fn resampling_reuses_capacity_across_utterances() {
    let input = fixture();
    let mut scratch = Vec::new();
    let expected = resample_linear(&input, 44100, 16000, &mut scratch).to_vec();
    let allocation = scratch.as_ptr();
    let capacity = scratch.capacity();
    for _ in 0..10 {
        assert_eq!(resample_linear(&[0.5], 48000, 16000, &mut scratch), [0.5]);
        assert_eq!(
            resample_linear(&input, 44100, 16000, &mut scratch),
            expected
        );
        assert_eq!(scratch.as_ptr(), allocation);
        assert_eq!(scratch.capacity(), capacity);
    }
}

#[test]
fn handoff_reuses_both_allocations_and_preserves_sample_bits() {
    let buffer = AudioBuffer::default();
    let mut output = Vec::new();
    let input = [0.0f32, -0.0, 0.25, -1.0, f32::MIN_POSITIVE];
    buffer.extend_samples(input);
    buffer.take_prefix_into(&mut output, usize::MAX);
    let first_allocation = output.as_ptr();
    assert_eq!(
        output.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        input.map(f32::to_bits)
    );

    buffer.extend_samples([0.5]);
    buffer.take_prefix_into(&mut output, usize::MAX);
    let second_allocation = output.as_ptr();
    assert_ne!(first_allocation, second_allocation);
    assert_eq!(output, [0.5]);

    buffer.extend_samples(input);
    buffer.take_prefix_into(&mut output, usize::MAX);
    assert_eq!(output.as_ptr(), first_allocation);
    buffer.discard();
    buffer.extend_samples([0.75]);
    buffer.take_prefix_into(&mut output, usize::MAX);
    assert_eq!(output.as_ptr(), second_allocation);
    assert_eq!(output, [0.75]);
}

#[test]
fn rms_uses_only_new_samples_and_obeys_minimum_length() {
    let buffer = AudioBuffer::default();
    assert_eq!(buffer.check_new_audio(0, 1), None);
    buffer.extend_samples([0.5; 4]);
    assert_eq!(buffer.check_new_audio(0, 5), None);
    assert_eq!(buffer.check_new_audio(0, 4), Some((0.5, 4)));
    assert_eq!(buffer.check_new_audio(4, 4), None);
    buffer.extend_samples([-0.75]);
    assert_eq!(buffer.check_new_audio(4, 4), Some((0.75, 5)));
    buffer.discard();
    assert_eq!(buffer.check_new_audio(0, 1), None);
}

#[test]
fn concurrent_capture_handoffs_do_not_drop_or_duplicate_samples() {
    let buffer = AudioBuffer::default();
    let done = AtomicBool::new(false);
    let mut received = Vec::new();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for sample in 0..10000 {
                buffer.extend_samples([sample as f32]);
            }
            done.store(true, Ordering::Release);
        });
        let mut output = Vec::new();
        while !done.load(Ordering::Acquire) {
            buffer.take_prefix_into(&mut output, usize::MAX);
            received.extend_from_slice(&output);
            std::thread::yield_now();
        }
        buffer.take_prefix_into(&mut output, usize::MAX);
        received.extend_from_slice(&output);
    });
    assert_eq!(received, (0..10000).map(|s| s as f32).collect::<Vec<_>>());
}

#[test]
fn independent_capture_sessions_have_independent_pending_audio() {
    let old_session = AudioBuffer::default();
    let new_session = AudioBuffer::default();
    let mut output = Vec::new();
    old_session.extend_samples([0.25]);
    new_session.extend_samples([0.75]);
    new_session.take_prefix_into(&mut output, usize::MAX);
    assert_eq!(output, [0.75]);
    old_session.take_prefix_into(&mut output, usize::MAX);
    assert_eq!(output, [0.25]);
}

#[test]
fn empty_and_tag_only_decodes_still_emit_completion() {
    for text in ["", "  ", "<|en|><|asr|><|text|>"] {
        let (tx, rx) = std::sync::mpsc::channel();
        super::send_decode_result(Ok(text.to_string()), &tx);
        assert!(
            matches!(rx.try_recv().unwrap(), crate::events::TranscriptionEvent::FinalResult(text) if text.is_empty())
        );
    }
}

#[test]
fn decode_failures_are_reported_instead_of_silently_ignored() {
    let (tx, rx) = std::sync::mpsc::channel();
    super::send_decode_result(Err("native recognition failed".to_string()), &tx);
    assert!(
        matches!(rx.try_recv().unwrap(), crate::events::TranscriptionEvent::Error(error) if error.contains("native recognition failed"))
    );
}

#[test]
fn oversized_audio_is_split_into_bounded_ordered_chunks() {
    let buffer = AudioBuffer::default();
    let input = (0..35).map(|s| s as f32).collect::<Vec<_>>();
    buffer.extend_samples(input.iter().copied());
    let mut output = Vec::new();
    let mut recovered = Vec::new();
    let mut sizes = Vec::new();
    while buffer.take_prefix_into(&mut output, 10) {
        sizes.push(output.len());
        recovered.extend_from_slice(&output);
        if sizes.len() == 1 {
            buffer.extend_samples([35.0, 36.0]);
        }
    }
    assert_eq!(sizes, [10, 10, 10, 7]);
    assert_eq!(recovered, (0..37).map(|s| s as f32).collect::<Vec<_>>());
    assert!(output.is_empty());
}
