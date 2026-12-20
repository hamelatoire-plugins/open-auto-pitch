//! Host compatibility checks (ADR 0018). Test-only: nothing here is built into the plugin.
//!
//! Each run drives `AutoPitch::process_channels`, the whole of `process`, the way a host does:
//! the input cut into blocks of a given size. The output must not depend on that size, since
//! offline bounces and real-time playback use different ones, and every sample rate a host
//! offers must give a finite, corrected voice.

use crate::corrector::Corrector;
use crate::tracker::Range;
use crate::AutoPitch;
use nice_plug::prelude::*;
use std::f32::consts::TAU;

const SR: f32 = 48_000.0;

/// Exact: the plugin runs sample by sample, so nothing should change with the block size.
const TOLERANCE: f32 = 0.0;

/// A voice-like tone sliding slowly from A3 to C4, with vibrato, the right channel a little
/// different so the stereo paths are not identical. It crosses notes, so the target changes.
fn voice(sample_rate: f32, frames: usize) -> [Vec<f32>; 2] {
    let (mut phase, mut left, mut right) = (0.0f32, Vec::with_capacity(frames), Vec::with_capacity(frames));
    for n in 0..frames {
        let t = n as f32 / sample_rate;
        let midi = 57.0 + 3.0 * t / 2.0 + 0.3 * (TAU * 5.5 * t).sin();
        let freq = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
        phase = (phase + freq / sample_rate).fract();
        let tone: f32 = (1..=6).map(|h| 0.3 / h as f32 * (TAU * phase * h as f32).sin()).sum();
        left.push(tone);
        right.push(0.8 * tone + 0.05 * (TAU * phase * 2.0 + 0.3).sin());
    }
    [left, right]
}

/// A plugin as `activate` leaves it, with the smoothers at their values as the wrapper sets them.
fn activated(sample_rate: f32) -> AutoPitch {
    let mut plugin = AutoPitch::default();
    for (_, param, _) in plugin.params.param_map() {
        // SAFETY: the parameters outlive the call, and nothing else reads them meanwhile.
        unsafe { param._internal_update_smoother(sample_rate, true) };
    }
    plugin.sample_rate = sample_rate;
    plugin.corrector = Some(Corrector::new(sample_rate, plugin.params.range.value()));
    plugin
}

/// Runs `input` through the plugin, `block` frames per host call, on `channels` channels.
fn run_as_host(plugin: &mut AutoPitch, input: &[Vec<f32>; 2], channels: usize, block: usize) -> [Vec<f32>; 2] {
    let mut out = input.clone();
    let frames = out[0].len();
    let mut start = 0;
    while start < frames {
        let end = (start + block).min(frames);
        let [left, right] = &mut out;
        let mut slices: [&mut [f32]; 2] = [&mut left[start..end], &mut right[start..end]];
        plugin.process_channels(&mut slices[..channels]);
        start = end;
    }
    out
}

fn max_diff(a: &[Vec<f32>; 2], b: &[Vec<f32>; 2], channels: usize) -> f32 {
    (0..channels)
        .flat_map(|c| a[c].iter().zip(&b[c]).map(|(x, y)| (x - y).abs()))
        .fold(0.0, f32::max)
}

#[test]
fn block_size_does_not_change_the_output() {
    let input = voice(SR, 2 * SR as usize);
    for channels in [2, 1] {
        let reference = run_as_host(&mut activated(SR), &input, channels, input[0].len());
        for block in [1usize, 7, 64, 100, 441, 480, 512, 1024, 4096] {
            let out = run_as_host(&mut activated(SR), &input, channels, block);
            let d = max_diff(&reference, &out, channels);
            assert!(d <= TOLERANCE, "{channels} channels, host block {block}: max |diff| {d:e}");
        }
    }
}

#[test]
fn block_size_does_not_change_the_output_with_the_correction_hard() {
    let input = voice(SR, SR as usize);
    let prepare = || {
        let plugin = activated(SR);
        let set = |param: &FloatParam, value: f32| {
            // SAFETY: as above.
            unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(value)) };
        };
        set(&plugin.params.speed, 0.0);
        set(&plugin.params.formant, 2.0);
        for (_, param, _) in plugin.params.param_map() {
            // SAFETY: as above.
            unsafe { param._internal_update_smoother(SR, true) };
        }
        plugin
    };
    let reference = run_as_host(&mut prepare(), &input, 2, input[0].len());
    for block in [1usize, 7, 480, 512] {
        let out = run_as_host(&mut prepare(), &input, 2, block);
        let d = max_diff(&reference, &out, 2);
        assert!(d <= TOLERANCE, "host block {block}: max |diff| {d:e}");
    }
}

#[test]
fn every_common_sample_rate_gives_a_finite_voice() {
    for sample_rate in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let input = voice(sample_rate, sample_rate as usize);
        let mut plugin = activated(sample_rate);
        let out = run_as_host(&mut plugin, &input, 2, 512);
        let latency = plugin.corrector.as_ref().unwrap().latency();
        let tail = &out[0][latency + sample_rate as usize / 4..];
        assert!(out.iter().flatten().all(|x| x.is_finite()), "{sample_rate} Hz: not finite");
        let rms = (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt();
        assert!(rms > 0.05, "{sample_rate} Hz: rms {rms}");
    }
}

/// The latency is reported once, in `activate`, so no range may change it (ADR 0017): CLAP 1.2
/// allows a latency change only inside `activate`.
#[test]
fn the_latency_is_the_same_for_every_range() {
    for sample_rate in [44_100.0, 48_000.0, 96_000.0] {
        let latencies = Range::ALL.map(|range| Corrector::new(sample_rate, range).latency());
        assert!(latencies.iter().all(|&l| l == latencies[0]), "{sample_rate} Hz: {latencies:?}");
        let mut corrector = Corrector::new(sample_rate, Range::High);
        for range in Range::ALL {
            corrector.set_range(range);
            assert_eq!(corrector.latency(), latencies[0]);
        }
    }
}

/// Switching the range while the voice plays keeps it going: no restart from silence.
#[test]
fn a_range_change_keeps_the_voice_going() {
    let input = voice(SR, SR as usize);
    let mut plugin = activated(SR);
    let half = input[0].len() / 2;
    let first: [Vec<f32>; 2] = [input[0][..half].to_vec(), input[1][..half].to_vec()];
    let second: [Vec<f32>; 2] = [input[0][half..].to_vec(), input[1][half..].to_vec()];
    run_as_host(&mut plugin, &first, 2, 512);
    // SAFETY: as above.
    unsafe {
        let range = &plugin.params.range;
        range.as_ptr()._internal_set_normalized_value(range.preview_normalized(Range::Low));
    }
    let out = run_as_host(&mut plugin, &second, 2, 512);
    // Right after the switch, the output carries on at the voice's level.
    let window = &out[0][..2_000];
    let rms = (window.iter().map(|x| x * x).sum::<f32>() / window.len() as f32).sqrt();
    assert!(rms > 0.1, "rms {rms} after the switch");
}
