//! The whole correction: measures the pitch every hop and drives the shifter with it.

use crate::shifter::{Segment, Shifter};
use crate::tracker::{Range, Reading, Settings, Tracker};

/// How often the pitch is measured.
const ANALYSES_PER_SECOND: f32 = 200.0;
pub const MAX_CHANNELS: usize = 2;

pub struct Corrector {
    tracker: Tracker,
    shifter: Shifter,
    /// The mono mix of the input, for the pitch detector.
    mono: Vec<f32>,
    mono_mask: usize,
    /// The latest frame, copied out of `mono` in order.
    frame: Vec<f32>,
    hop: usize,
    countdown: usize,
    range: Range,
    reading: Option<Reading>,
}

impl Corrector {
    pub fn new(sample_rate: f32, range: Range) -> Self {
        let tracker = Tracker::new(sample_rate);
        let max_frame = Self::max_frame(&tracker);
        // The latency is the longest range's frame whatever the range, so a range change never
        // changes the latency the host was told in `activate` (ADR 0017).
        let shifter = Shifter::new(MAX_CHANNELS, max_frame, tracker.unpitched_period());
        let mono_size = max_frame.next_power_of_two();
        let mut corrector = Self {
            shifter,
            mono: vec![0.0; mono_size],
            mono_mask: mono_size - 1,
            frame: vec![0.0; max_frame],
            hop: (sample_rate / ANALYSES_PER_SECOND).round().max(1.0) as usize,
            countdown: 0,
            range,
            reading: None,
            tracker,
        };
        corrector.reset();
        corrector
    }

    fn max_frame(tracker: &Tracker) -> usize {
        Range::ALL.map(|r| tracker.frame_size(r)).into_iter().max().unwrap_or(0)
    }

    /// The latency in samples: one frame of the lowest range, which covers the longest grain of
    /// every range (ADR 0004). It's the same for every range (ADR 0017).
    pub fn latency(&self) -> usize {
        self.shifter.latency()
    }

    pub fn range(&self) -> Range {
        self.range
    }

    /// Switches the voice range: the frame the pitch is measured on. The latency stays as it is
    /// (ADR 0017), so the voice carries on without a gap.
    pub fn set_range(&mut self, range: Range) {
        self.range = range;
    }

    pub fn reset(&mut self) {
        self.shifter.reset();
        self.tracker.reset();
        self.mono.fill(0.0);
        self.countdown = 0;
        self.reading = None;
    }

    /// The latest analysis, taken by the caller.
    pub fn take_reading(&mut self) -> Option<Reading> {
        self.reading.take()
    }

    /// Takes one sample per channel and writes the corrected and the dry (delayed) signals.
    pub fn process(
        &mut self,
        input: &[f32],
        settings: &Settings,
        formant: f32,
        wet: &mut [f32],
        dry: &mut [f32],
    ) {
        let now = self.shifter.now() as usize;
        let mono = input.iter().sum::<f32>() / input.len().max(1) as f32;
        self.mono[now & self.mono_mask] = mono;

        if self.countdown == 0 {
            self.countdown = self.hop;
            let size = self.tracker.frame_size(self.range);
            // The frame ends with this sample.
            let start = now.wrapping_sub(size - 1);
            for (i, x) in self.frame[..size].iter_mut().enumerate() {
                *x = self.mono[start.wrapping_add(i) & self.mono_mask];
            }
            let reading = self.tracker.analyse(&self.frame[..size], self.hop, self.range, settings);
            // The analysis describes the middle of the frame.
            self.shifter.push_segment(Segment {
                time: now as f64 - size as f64 / 2.0,
                period: reading.period,
                ratio: reading.ratio,
            });
            self.reading = Some(reading);
        }
        self.countdown -= 1;

        self.shifter.process(input, formant, wet, dry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::PitchDetector;
    use crate::scale::{Key, NoteSet, Scale};
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;

    fn midi_to_hz(midi: f32) -> f32 {
        440.0 * 2f32.powf((midi - 69.0) / 12.0)
    }

    /// A voice-like tone that follows `midi(t)`.
    fn sing(len: usize, midi: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut phase = 0.0f32;
        (0..len)
            .map(|i| {
                let freq = midi_to_hz(midi(i as f32 / SR));
                phase = (phase + freq / SR).fract();
                (1..=6).map(|h| 0.3 / h as f32 * (TAU * phase * h as f32).sin()).sum()
            })
            .collect()
    }

    fn run(corrector: &mut Corrector, input: &[f32], settings: &Settings) -> Vec<f32> {
        let (mut wet, mut dry) = ([0.0; 2], [0.0; 2]);
        input
            .iter()
            .map(|&x| {
                corrector.process(&[x], settings, 1.0, &mut wet, &mut dry);
                wet[0]
            })
            .collect()
    }

    fn midi_at(signal: &[f32], end: usize) -> f32 {
        let mut detector = PitchDetector::new(SR, 90.0);
        let size = detector.size();
        let freq = detector.detect(&signal[end - size..end]).expect("a pitch").freq;
        69.0 + 12.0 * (freq / 440.0).log2()
    }

    #[test]
    fn pulls_a_flat_voice_into_tune() {
        let mut corrector = Corrector::new(SR, Range::Mid);
        // G3 sung 35 cents flat.
        let input = sing(48_000, |_| 55.0 - 0.35);
        let out = run(&mut corrector, &input, &Settings::default());
        let got = midi_at(&out, 40_000);
        assert!((got - 55.0).abs() < 0.05, "got {got}");
    }

    #[test]
    fn snaps_a_slide_to_the_scale() {
        let mut corrector = Corrector::new(SR, Range::Mid);
        // A slow slide from C4 to E4, corrected hard to C major: the output steps through
        // C, D and E and never lands between them.
        let input = sing(96_000, |t| 60.0 + 4.0 * (t / 2.0));
        let notes = NoteSet::new(Key::C, Scale::Major, NoteSet::default());
        let settings = Settings { notes, speed_ms: 0.0, ..Settings::default() };
        let out = run(&mut corrector, &input, &settings);
        let mut checked = 0;
        for end in (12_000..96_000).step_by(2_000) {
            // The note sung in the middle of the output frame, which is a latency behind.
            let sung_at = end as f32 - corrector.latency() as f32 - 700.0;
            let sung = 60.0 + 4.0 * (sung_at / SR / 2.0);
            // Around a switch between notes the frame holds both, so only check away from them.
            if (sung - 61.0).abs() < 0.35 || (sung - 63.0).abs() < 0.35 {
                continue;
            }
            let got = midi_at(&out, end);
            let nearest = got.round();
            assert!([60.0, 62.0, 64.0].contains(&nearest), "{end}: {got}");
            assert!((got - nearest).abs() < 0.12, "{end}: {got}");
            checked += 1;
        }
        assert!(checked > 20);
    }

    #[test]
    fn processing_never_allocates() {
        let mut corrector = Corrector::new(SR, Range::Low);
        let input = sing(24_000, |t| 50.0 + 5.0 * (t * 3.0).sin());
        let settings = Settings::default();
        let (mut wet, mut dry) = ([0.0; 2], [0.0; 2]);
        nice_assert_no_alloc::assert_no_alloc(|| {
            for range in Range::ALL {
                corrector.set_range(range);
                for &x in &input {
                    corrector.process(&[x, x], &settings, 1.1, &mut wet, &mut dry);
                }
            }
        });
    }
}
