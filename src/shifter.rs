//! Shifts the pitch of a voice with pitch-synchronous overlap-add (PSOLA), keeping its formants.
//!
//! The input is cut into grains two periods long, each centred one period after the last (the
//! analysis marks). The grains are laid down again one *new* period apart (the synthesis marks),
//! so the voice repeats faster or slower while each grain keeps the shape of the vocal tract
//! that made it. Raising the pitch reuses some grains, lowering it skips some. ADR 0003 explains
//! the choice.
//!
//! The formant shift stretches the inside of each grain, which moves the vocal tract's
//! resonances without changing the pitch the grains repeat at.
//!
//! The output is the input delayed by the latency, which must be at least `period × (1 +
//! formant ratio)` so that every sample a grain needs has arrived. Every buffer is allocated in
//! [`Shifter::new`], so [`Shifter::process`] is safe to call on the audio thread.

use std::f64::consts::PI;

/// How many [`Segment`]s are remembered: enough to cover the latency at 200 analyses a second.
const HISTORY: usize = 64;
/// The widest formant shift, as a ratio. The latency must cover a period times one plus this.
pub const MAX_FORMANT_RATIO: f32 = 1.4;
pub const MIN_FORMANT_RATIO: f32 = 1.0 / 1.4;

/// How to cut and play the input from `time` on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// The input time the analysis describes, in samples since the shifter started.
    pub time: f64,
    /// The input's period, in samples.
    pub period: f32,
    /// The output pitch over the input pitch.
    pub ratio: f32,
}

pub struct Shifter {
    channels: usize,
    /// The input, one ring per channel.
    input: Vec<Vec<f32>>,
    /// The output being overlap-added, one ring per channel.
    output: Vec<Vec<f32>>,
    mask: usize,
    /// The number of samples processed so far: the time of the next input sample.
    now: u64,
    latency: usize,
    /// The output time of the next grain's centre.
    next_grain: f64,
    /// The input time of the current analysis mark.
    mark: f64,
    history: [Segment; HISTORY],
    history_len: usize,
    history_head: usize,
    /// Used before any analysis.
    fallback: Segment,
}

impl Shifter {
    /// A shifter for up to `channels` channels whose latency never exceeds `max_latency`.
    pub fn new(channels: usize, max_latency: usize, unpitched_period: f32) -> Self {
        let size = (max_latency * 4 + 64).next_power_of_two();
        let fallback = Segment { time: 0.0, period: unpitched_period, ratio: 1.0 };
        let mut shifter = Self {
            channels,
            input: vec![vec![0.0; size]; channels],
            output: vec![vec![0.0; size]; channels],
            mask: size - 1,
            now: 0,
            latency: max_latency,
            next_grain: 0.0,
            mark: 0.0,
            history: [fallback; HISTORY],
            history_len: 0,
            history_head: 0,
            fallback,
        };
        shifter.set_latency(max_latency);
        shifter
    }

    pub fn latency(&self) -> usize {
        self.latency
    }

    /// Changes the latency and starts again from silence.
    pub fn set_latency(&mut self, latency: usize) {
        assert!(latency * 4 + 64 <= self.mask + 1, "latency {latency} is over the maximum");
        self.latency = latency;
        self.reset();
    }

    pub fn reset(&mut self) {
        for ring in self.input.iter_mut().chain(self.output.iter_mut()) {
            ring.fill(0.0);
        }
        self.history_len = 0;
        self.next_grain = self.now as f64;
        self.mark = self.now as f64 - self.latency as f64;
    }

    /// The time of the next input sample, for timing [`Segment`]s.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Adds an analysis. Segments must come in time order.
    pub fn push_segment(&mut self, segment: Segment) {
        self.history_head = (self.history_head + 1) % HISTORY;
        self.history[self.history_head] = segment;
        self.history_len = (self.history_len + 1).min(HISTORY);
    }

    /// The latest segment that starts at or before `time`, or the oldest one remembered.
    fn segment_at(&self, time: f64) -> Segment {
        let mut found = self.fallback;
        for i in 0..self.history_len {
            found = self.history[(self.history_head + HISTORY - i) % HISTORY];
            if found.time <= time {
                break;
            }
        }
        found
    }

    /// Reads the input of `channel` at a fractional time, interpolating linearly.
    fn read(&self, channel: usize, time: f64) -> f32 {
        // Never read a sample that hasn't arrived.
        let time = time.min(self.now as f64);
        let floor = time.floor();
        let frac = (time - floor) as f32;
        let i = floor as i64 as usize;
        let ring = &self.input[channel];
        let a = ring[i & self.mask];
        let b = ring[i.wrapping_add(1) & self.mask];
        a + (b - a) * frac
    }

    /// Takes one sample per channel and returns the shifted output and the input delayed by the
    /// latency, for the dry signal. Channels past `input.len()` are silent.
    pub fn process(&mut self, input: &[f32], formant: f32, wet: &mut [f32], dry: &mut [f32]) {
        let now = self.now as usize;
        for c in 0..self.channels {
            self.input[c][now & self.mask] = input.get(c).copied().unwrap_or(0.0);
        }
        let formant = formant.clamp(MIN_FORMANT_RATIO, MAX_FORMANT_RATIO) as f64;

        loop {
            let analysis_time = self.next_grain - self.latency as f64;
            let segment = self.segment_at(analysis_time);
            let period = segment.period.max(2.0) as f64;
            // A grain must be laid before its first sample is played.
            if self.next_grain - period > self.now as f64 {
                break;
            }

            // The analysis marks stay one period apart, at or before the grain's input time.
            let behind = analysis_time - self.mark;
            if !(0.0..=4.0 * period).contains(&behind) {
                self.mark = analysis_time;
            } else {
                while self.mark + period <= analysis_time {
                    self.mark += period;
                }
            }

            self.add_grain(self.next_grain, self.mark, period, segment.ratio as f64, formant);
            self.next_grain += period / segment.ratio.max(0.25) as f64;
        }

        let delayed = (self.now as i64 - self.latency as i64) as usize;
        for c in 0..self.channels {
            let out = &mut self.output[c][now & self.mask];
            if let Some(w) = wet.get_mut(c) {
                *w = *out;
            }
            *out = 0.0;
            if let Some(d) = dry.get_mut(c) {
                *d = self.input[c][delayed & self.mask];
            }
        }
        self.now += 1;
    }

    /// Adds a Hann-windowed grain of the input around `mark`, centred at output time `centre`.
    fn add_grain(&mut self, centre: f64, mark: f64, period: f64, ratio: f64, formant: f64) {
        // Hann windows half their length apart sum to one. Shifting packs them `ratio` times as
        // densely, and grains from different periods add up by power rather than amplitude, so
        // the level changes by the square root.
        let gain = (1.0 / ratio.sqrt()) as f32;
        let first = ((centre - period).ceil() as i64).max(self.now as i64);
        let last = (centre + period).floor() as i64;
        for j in first..=last {
            let offset = j as f64 - centre;
            let window = (0.5 * (1.0 + (PI * offset / period).cos())) as f32 * gain;
            let source = mark + offset * formant;
            for c in 0..self.channels {
                let sample = self.read(c, source);
                self.output[c][j as usize & self.mask] += window * sample;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::PitchDetector;
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;
    const LATENCY: usize = 1_400;

    /// A voice-like tone: a fundamental and decaying harmonics.
    fn voice(freq: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| {
                let t = i as f32 / SR;
                (1..=8).map(|h| 0.3 / h as f32 * (TAU * freq * h as f32 * t).sin()).sum()
            })
            .collect()
    }

    /// Runs `input` through a shifter told the input's period and the ratio.
    fn shift(input: &[f32], period: f32, ratio: f32, formant: f32) -> Vec<f32> {
        let mut shifter = Shifter::new(1, LATENCY, 288.0);
        shifter.push_segment(Segment { time: -1e9, period, ratio });
        let mut out = Vec::with_capacity(input.len());
        let (mut wet, mut dry) = ([0.0], [0.0]);
        for &x in input {
            shifter.process(&[x], formant, &mut wet, &mut dry);
            out.push(wet[0]);
        }
        out
    }

    fn pitch_of(signal: &[f32]) -> f32 {
        let mut detector = PitchDetector::new(SR, 60.0);
        let size = detector.size();
        detector.detect(&signal[signal.len() - size..]).expect("a pitch").freq
    }

    fn rms(signal: &[f32]) -> f32 {
        (signal.iter().map(|x| x * x).sum::<f32>() / signal.len() as f32).sqrt()
    }

    #[test]
    fn ratio_one_passes_the_input_through_after_the_latency() {
        let input = voice(220.0, 20_000);
        let period = SR / 220.0;
        let out = shift(&input, period, 1.0, 1.0);
        // The grain's mark may sit up to a period behind, so find the best alignment.
        let tail = 10_000..19_000;
        let best = (LATENCY..LATENCY + period as usize + 2)
            .map(|delay| {
                tail.clone().map(|i| (out[i] - input[i - delay]).powi(2)).sum::<f32>()
            })
            .fold(f32::INFINITY, f32::min);
        let energy: f32 = tail.clone().map(|i| out[i] * out[i]).sum();
        assert!(best / energy < 1e-3, "error {} of {}", best, energy);
    }

    #[test]
    fn shifts_the_pitch_by_the_ratio() {
        for (freq, semitones) in [(220.0, 1.0), (220.0, -1.0), (150.0, 3.0), (300.0, -4.0), (440.0, 0.5)] {
            let ratio = 2f32.powf(semitones / 12.0);
            let input = voice(freq, 24_000);
            let out = shift(&input, SR / freq, ratio, 1.0);
            let got = pitch_of(&out);
            let cents = 1200.0 * (got / (freq * ratio)).log2();
            assert!(cents.abs() < 5.0, "{freq} Hz by {semitones}: got {got} Hz ({cents} cents)");
        }
    }

    #[test]
    fn keeps_the_level() {
        for semitones in [-5.0f32, -2.0, 0.0, 2.0, 5.0] {
            let input = voice(200.0, 24_000);
            let out = shift(&input, SR / 200.0, 2f32.powf(semitones / 12.0), 1.0);
            let db = 20.0 * (rms(&out[8_000..]) / rms(&input[8_000..])).log10();
            assert!(db.abs() < 2.0, "{semitones} semitones: {db} dB");
        }
    }

    #[test]
    fn the_formant_shift_keeps_the_pitch() {
        let input = voice(200.0, 24_000);
        for formant in [0.8, 1.25] {
            let out = shift(&input, SR / 200.0, 1.0, formant);
            let cents = 1200.0 * (pitch_of(&out) / 200.0).log2();
            assert!(cents.abs() < 5.0, "formant {formant}: {cents} cents");
        }
    }

    #[test]
    fn the_dry_output_is_the_input_delayed() {
        let mut shifter = Shifter::new(2, LATENCY, 288.0);
        let (mut wet, mut dry) = ([0.0; 2], [0.0; 2]);
        let input: Vec<f32> = (0..5_000).map(|i| (i as f32 * 0.01).sin()).collect();
        for (i, &x) in input.iter().enumerate() {
            shifter.process(&[x, -x], 1.0, &mut wet, &mut dry);
            if i >= LATENCY {
                assert_eq!(dry, [input[i - LATENCY], -input[i - LATENCY]]);
            }
        }
    }
}
