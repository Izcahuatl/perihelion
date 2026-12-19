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

#[test]
fn audio_buffer_caps_growth_and_reports_dropped_samples() {
    let buffer = AudioBuffer::with_max_samples(6);
    buffer.extend_samples([1.0, 2.0, 3.0, 4.0]);
    buffer.extend_samples([5.0, 6.0, 7.0, 8.0, 9.0]);
    let mut drained = Vec::new();
    let dropped = buffer.drain_into(&mut drained);
    assert_eq!(dropped, 3);
    assert_eq!(drained, [4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    assert_eq!(buffer.drain_into(&mut drained), 0);
    assert!(drained.is_empty());
}

#[test]
fn vad_segments_leftover_speech_independently_after_max_segment_split() {
    let chunk = 4;
    let max_segment = 8; // 2 chunks
    let mut seg = super::VadSegmenter::new(16, chunk, max_segment);
    let mut levels = Vec::new();
    let mut segments = Vec::new();

    // Two loud chunks (utterance 1 hits max_segment) followed by a loud chunk and 6 silent chunks.
    // The leftover loud chunk is evaluated independently (not averaged with silence) and emits
    // its own segment, while the trailing silence chunks remain idle.
    let mut audio = vec![0.2; 12]; // 3 loud chunks
    audio.extend(vec![0.0; 24]); // 6 silent chunks
    seg.push_and_segment(&audio, |rms| levels.push(rms), |s| segments.push(s));

    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0], vec![0.2; 8]);
    assert_eq!(segments[1], [vec![0.2; 4], vec![0.0; 4]].concat());
    assert!(levels[0] > 0.1);
    assert!(levels[2] > 0.1);
    assert!(levels[3] < 0.001);
}

#[test]
fn vad_flushes_active_speech_tail_and_ignores_idle_silence() {
    let mut seg = super::VadSegmenter::new(16, 4, 16);
    let mut segments = Vec::new();
    seg.push_and_segment(&[0.0; 6], |_| {}, |s| segments.push(s));
    assert!(segments.is_empty());
    assert!(seg.flush_tail().is_none());

    seg.push_and_segment(&[0.3; 5], |_| {}, |s| segments.push(s));
    assert!(segments.is_empty());
    let tail = seg.flush_tail().expect("active speech tail should flush");
    assert_eq!(tail, vec![0.3; 5]);
    assert!(seg.flush_tail().is_none());
}

#[test]
fn vad_preserves_speech_following_long_silence_in_same_batch() {
    let mut seg = super::VadSegmenter::new(4, 4, 32);
    let mut segments = Vec::new();
    let mut audio = vec![0.0; 20]; // 5 silent chunks (> idle_max_samples = 12)
    audio.extend(vec![0.25; 4]); // 1 loud chunk in same batch
    audio.extend(vec![0.0; 24]); // 6 silent chunks to end utterance
    seg.push_and_segment(&audio, |_| {}, |s| segments.push(s));
    assert_eq!(segments.len(), 1);
    assert!(segments[0].iter().any(|&s| s >= 0.2));
}

#[test]
fn multichannel_downmix_averages_all_channels_and_preserves_input2() {
    // Stereo input where channel 0 (Input 1) is silent and channel 1 (Input 2) carries audio.
    let stereo = [0.0f32, 0.8, 0.0, -0.4, 0.2, 0.6];
    let mono: Vec<f32> = super::downmix_to_mono(&stereo, 2, |v| v).collect();
    assert_eq!(mono.len(), 3);
    assert!((mono[0] - 0.4).abs() < 1e-6);
    assert!((mono[1] - (-0.2)).abs() < 1e-6);
    assert!((mono[2] - 0.4).abs() < 1e-6);

    // 4-channel input averages across all 4 channels per frame.
    let quad = [0.0f32, 0.0, 0.0, 1.0, 0.2, 0.4, 0.6, 0.8];
    let mono_quad: Vec<f32> = super::downmix_to_mono(&quad, 4, |v| v).collect();
    assert_eq!(mono_quad.len(), 2);
    assert!((mono_quad[0] - 0.25).abs() < 1e-6);
    assert!((mono_quad[1] - 0.5).abs() < 1e-6);

    // i16 conversion works cleanly on channel 2.
    let stereo_i16 = [0i16, 16384];
    let mono_i16: Vec<f32> =
        super::downmix_to_mono(&stereo_i16, 2, |v| v as f32 / 32768.0).collect();
    assert!((mono_i16[0] - 0.25).abs() < 1e-6);

    // Partial trailing frame averages over the present samples instead of dividing by channel count.
    let partial = [0.4f32, 0.8, 0.6];
    let mono_partial: Vec<f32> = super::downmix_to_mono(&partial, 2, |v| v).collect();
    assert_eq!(mono_partial.len(), 2);
    assert!((mono_partial[0] - 0.6).abs() < 1e-6);
    assert!((mono_partial[1] - 0.6).abs() < 1e-6);
}

#[test]
fn utterance_queue_overflow_emits_warning_instead_of_blocking() {
    let (utterance_tx, _utterance_rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(1);
    let (event_tx, event_rx) = std::sync::mpsc::channel();
    let ctx = eframe::egui::Context::default();

    super::enqueue_utterance(&utterance_tx, vec![0.1; 4], &event_tx, &ctx);
    assert!(event_rx.try_recv().is_err());

    super::enqueue_utterance(&utterance_tx, vec![0.2; 4], &event_tx, &ctx);
    assert!(matches!(
        event_rx.try_recv().unwrap(),
        crate::events::TranscriptionEvent::Warning(msg) if msg.contains("dropped")
    ));
}

#[test]
fn vad_honors_configurable_threshold_silence_duration_and_activity_events() {
    assert_eq!(super::silence_chunks_for(16000, 1600, 600), 6);
    assert_eq!(super::silence_chunks_for(16000, 1600, 200), 2);
    assert_eq!(super::silence_chunks_for(16000, 1600, 0), 1);

    let mut seg = super::VadSegmenter::with_params(1600, 160, 16000, 0.05, 200);
    let mut activities = Vec::new();
    let mut segments = Vec::new();

    // Below threshold 0.05 -> should remain silent.
    seg.push_and_segment_with_activity(
        &[0.02; 480],
        |_| {},
        |active| activities.push(active),
        |s| segments.push(s),
    );
    assert!(activities.is_empty());
    assert!(segments.is_empty());

    // Lower threshold to 0.01 and keep 200ms (2 chunks) pause duration.
    seg.set_params(0.01, 200);
    let mut audio = vec![0.02; 160]; // 1 loud chunk -> activity true
    audio.extend(vec![0.0; 320]); // 2 silent chunks -> ends segment & activity false
    seg.push_and_segment_with_activity(
        &audio,
        |_| {},
        |active| activities.push(active),
        |s| segments.push(s),
    );
    assert_eq!(activities, [true, false]);
    assert_eq!(segments.len(), 1);
    // Includes the 480 lead-in samples retained before the threshold was lowered plus 160 + 320.
    assert_eq!(segments[0].len(), 960);
}
