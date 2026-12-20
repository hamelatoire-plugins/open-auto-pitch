//! Measures the voice's pitch and decides how far to shift it.
//!
//! Called once per hop with the latest frame. Each call gives a [`Reading`]: the period the
//! shifter cuts grains at, and the pitch ratio to play them back at.

use crate::pitch::PitchDetector;
use crate::scale::NoteSet;
use nice_plug::prelude::Enum;
use nice_plug::util;

/// Readings below this clarity count as unpitched, such as breaths and consonants.
const MIN_CLARITY: f32 = 0.85;
/// Frames quieter than this count as unpitched.
const GATE_DB: f32 = -55.0;
/// How long a note survives unpitched readings, so a short dip in clarity mid-note doesn't
/// release the correction.
const HOLD_SECONDS: f32 = 0.04;
/// How fast the correction lets go once the voice stops, at the slowest.
const RELEASE_MIN_SECONDS: f32 = 0.03;
/// The note being corrected to is kept until another one is this much nearer, in semitones.
const HYSTERESIS: f32 = 0.15;
/// The largest correction, in semitones.
const MAX_SHIFT: f32 = 7.0;
/// The grain length when there's no pitch, in seconds. Short enough to keep consonants crisp.
pub const UNPITCHED_PERIOD_SECONDS: f32 = 0.006;

/// The voice's range. Its lowest note sets the frame the pitch is measured on. The lowest
/// range's frame sets the latency for all of them (ADR 0004, ADR 0017).
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    #[id = "low"]
    #[name = "Low voice"]
    Low,
    #[id = "mid"]
    #[name = "Middle voice"]
    Mid,
    #[id = "high"]
    #[name = "High voice"]
    High,
}

impl Range {
    pub const ALL: [Range; 3] = [Range::Low, Range::Mid, Range::High];

    /// A little below the range's lowest note: C2 (65.4 Hz) for bass and baritone, G2 (98 Hz)
    /// for tenor and alto, and E3 (164.8 Hz) for mezzo and soprano.
    pub fn min_freq(self) -> f32 {
        match self {
            Range::Low => 62.0,
            Range::Mid => 92.0,
            Range::High => 155.0,
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Range::Low => "Bass and baritone, from C2",
            Range::Mid => "Tenor and alto, from G2",
            Range::High => "Mezzo and soprano, from E3",
        }
    }
}

/// How the correction behaves, read from the parameters once per block.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub notes: NoteSet,
    /// How much of the correction is applied, from 0 to 1.
    pub amount: f32,
    /// How long the correction takes to reach a new note, in milliseconds. 0 snaps at once.
    pub speed_ms: f32,
    /// Deviations from the note smaller than this are left alone, in cents.
    pub tolerance_cents: f32,
    /// Moves every target note, in cents.
    pub detune_cents: f32,
    /// The frequency of A4, in hertz.
    pub reference_hz: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notes: NoteSet::ALL,
            amount: 1.0,
            speed_ms: 20.0,
            tolerance_cents: 0.0,
            detune_cents: 0.0,
            reference_hz: 440.0,
        }
    }
}

/// What one analysis decided.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// The period of the voice in samples, or the unpitched grain length.
    pub period: f32,
    /// The playback pitch over the input pitch.
    pub ratio: f32,
    /// The pitch heard, as a fractional MIDI note.
    pub input_midi: Option<f32>,
    /// The note being corrected to.
    pub target: Option<i32>,
    /// The correction applied, in semitones.
    pub shift: f32,
}

pub struct Tracker {
    sample_rate: f32,
    /// One detector per [`Range`], so switching never allocates.
    detectors: [PitchDetector; 3],
    target: Option<i32>,
    /// The correction in semitones, smoothed by the speed.
    shift: f32,
    /// The last pitched reading, kept through short unpitched gaps.
    last_pitched: Option<(f32, f32)>,
    unpitched_seconds: f32,
}

impl Tracker {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            detectors: Range::ALL.map(|r| PitchDetector::new(sample_rate, r.min_freq())),
            target: None,
            shift: 0.0,
            last_pitched: None,
            unpitched_seconds: f32::INFINITY,
        }
    }

    /// The frame size of a range, in samples.
    pub fn frame_size(&self, range: Range) -> usize {
        self.detectors[range.to_index()].size()
    }

    pub fn unpitched_period(&self) -> f32 {
        (UNPITCHED_PERIOD_SECONDS * self.sample_rate).round()
    }

    pub fn reset(&mut self) {
        self.target = None;
        self.shift = 0.0;
        self.last_pitched = None;
        self.unpitched_seconds = f32::INFINITY;
    }

    /// Analyses `frame`, which holds [`frame_size(range)`][Self::frame_size()] samples, `hop`
    /// samples after the last call.
    pub fn analyse(&mut self, frame: &[f32], hop: usize, range: Range, s: &Settings) -> Reading {
        let hop_seconds = hop as f32 / self.sample_rate;
        let rms = (frame.iter().map(|x| x * x).sum::<f32>() / frame.len() as f32).sqrt();
        let pitch = if util::gain_to_db(rms) < GATE_DB {
            None
        } else {
            self.detectors[range.to_index()]
                .detect(frame)
                .filter(|p| p.clarity >= MIN_CLARITY && p.freq >= range.min_freq())
        };

        // The pitch as a MIDI note, and the period it was measured at.
        let heard = match pitch {
            Some(p) => {
                let midi = 69.0 + 12.0 * (p.freq / s.reference_hz).log2();
                let heard = (midi, self.sample_rate / p.freq);
                self.last_pitched = Some(heard);
                self.unpitched_seconds = 0.0;
                Some(heard)
            }
            None => {
                self.unpitched_seconds += hop_seconds;
                self.last_pitched.filter(|_| self.unpitched_seconds <= HOLD_SECONDS)
            }
        };

        let speed_seconds = s.speed_ms.max(0.0) / 1000.0;
        let (period, desired, input_midi) = match heard {
            Some((midi, period)) => {
                let detune = s.detune_cents / 100.0;
                self.target = s.notes.nearest(midi - detune, self.target, HYSTERESIS);
                let desired = match self.target {
                    Some(note) => {
                        let off = note as f32 + detune - midi;
                        // Leave deviations within the tolerance alone: only the part beyond it
                        // is corrected, so the voice moves freely near the note.
                        let tolerance = s.tolerance_cents.max(0.0) / 100.0;
                        (off - off.clamp(-tolerance, tolerance)) * s.amount.clamp(0.0, 1.0)
                    }
                    None => 0.0,
                };
                (period, desired, Some(midi))
            }
            None => {
                self.target = None;
                (self.unpitched_period(), 0.0, None)
            }
        };

        // The voice stopping lets go at least this gently, so the next consonant isn't shifted.
        let seconds = if heard.is_some() { speed_seconds } else { speed_seconds.max(RELEASE_MIN_SECONDS) };
        let follow = if seconds <= 0.0 { 1.0 } else { 1.0 - (-hop_seconds / seconds).exp() };
        self.shift += (desired - self.shift) * follow;
        self.shift = self.shift.clamp(-MAX_SHIFT, MAX_SHIFT);

        Reading {
            period,
            ratio: 2f32.powf(self.shift / 12.0),
            input_midi,
            target: self.target,
            shift: self.shift,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::{Key, Scale};
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;
    const HOP: usize = 240;

    fn sine(freq: f32, size: usize) -> Vec<f32> {
        (0..size).map(|i| 0.3 * (TAU * freq * i as f32 / SR).sin()).collect()
    }

    fn midi_to_hz(midi: f32) -> f32 {
        440.0 * 2f32.powf((midi - 69.0) / 12.0)
    }

    /// Feeds the same frame `count` times and returns the last reading.
    fn settle(tracker: &mut Tracker, frame: &[f32], s: &Settings, count: usize) -> Reading {
        let mut reading = None;
        for _ in 0..count {
            reading = Some(tracker.analyse(frame, HOP, Range::Mid, s));
        }
        reading.unwrap()
    }

    #[test]
    fn corrects_a_flat_note_to_the_scale() {
        let mut tracker = Tracker::new(SR);
        let size = tracker.frame_size(Range::Mid);
        // A4 sung 30 cents flat.
        let frame = sine(midi_to_hz(68.7), size);
        let s = Settings::default();
        let r = settle(&mut tracker, &frame, &s, 100);
        assert_eq!(r.target, Some(69));
        assert!((r.shift - 0.3).abs() < 0.02, "shift {}", r.shift);
        assert!((r.period - SR / midi_to_hz(68.7)).abs() < 0.5);
    }

    #[test]
    fn speed_zero_snaps_at_once() {
        let mut tracker = Tracker::new(SR);
        let size = tracker.frame_size(Range::Mid);
        let frame = sine(midi_to_hz(64.4), size);
        let s = Settings { speed_ms: 0.0, ..Settings::default() };
        let r = tracker.analyse(&frame, HOP, Range::Mid, &s);
        assert_eq!(r.target, Some(64));
        assert!((r.shift + 0.4).abs() < 0.02, "shift {}", r.shift);
    }

    #[test]
    fn a_slow_speed_glides() {
        let mut tracker = Tracker::new(SR);
        let size = tracker.frame_size(Range::Mid);
        let frame = sine(midi_to_hz(64.4), size);
        let s = Settings { speed_ms: 200.0, ..Settings::default() };
        let first = tracker.analyse(&frame, HOP, Range::Mid, &s);
        assert!(first.shift.abs() < 0.05, "shift {}", first.shift);
        let later = settle(&mut tracker, &frame, &s, 400);
        assert!((later.shift + 0.4).abs() < 0.02, "shift {}", later.shift);
    }

    #[test]
    fn the_scale_picks_the_target() {
        let mut tracker = Tracker::new(SR);
        let size = tracker.frame_size(Range::Mid);
        // C#4, slightly sharp, isn't in C major: it goes up to D4.
        let frame = sine(midi_to_hz(61.2), size);
        let notes = NoteSet::new(Key::C, Scale::Major, NoteSet::default());
        let s = Settings { notes, speed_ms: 0.0, ..Settings::default() };
        let r = tracker.analyse(&frame, HOP, Range::Mid, &s);
        assert_eq!(r.target, Some(62));
        assert!((r.shift - 0.8).abs() < 0.02);
    }

    #[test]
    fn tolerance_amount_and_detune() {
        let size = Tracker::new(SR).frame_size(Range::Mid);
        let frame = sine(midi_to_hz(68.7), size);
        let check = |s: Settings, expected: f32| {
            let mut tracker = Tracker::new(SR);
            let r = tracker.analyse(&frame, HOP, Range::Mid, &Settings { speed_ms: 0.0, ..s });
            assert!((r.shift - expected).abs() < 0.02, "{s:?}: shift {}", r.shift);
        };
        check(Settings { tolerance_cents: 10.0, ..Settings::default() }, 0.2);
        check(Settings { tolerance_cents: 40.0, ..Settings::default() }, 0.0);
        check(Settings { amount: 0.5, ..Settings::default() }, 0.15);
        // Not 20 cents: that puts the voice exactly halfway between G# and A, a tie that
        // rounding breaks differently on each platform.
        check(Settings { detune_cents: 10.0, ..Settings::default() }, 0.4);
        // Against A = 432 Hz, this note is 32 cents higher than against 440 Hz: 2 cents sharp.
        let raise = 12.0 * (440.0f32 / 432.0).log2();
        check(Settings { reference_hz: 432.0, ..Settings::default() }, 0.3 - raise);
    }

    #[test]
    fn silence_lets_go() {
        let mut tracker = Tracker::new(SR);
        let size = tracker.frame_size(Range::Mid);
        let s = Settings::default();
        settle(&mut tracker, &sine(midi_to_hz(68.7), size), &s, 100);
        let r = settle(&mut tracker, &vec![0.0; size], &s, 100);
        assert_eq!(r.input_midi, None);
        assert_eq!(r.target, None);
        assert!(r.shift.abs() < 0.01);
        assert_eq!(r.period, tracker.unpitched_period());
    }
}
