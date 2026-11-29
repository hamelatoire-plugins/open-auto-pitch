//! Keys, scales and the note a pitch is corrected to.

use nice_plug::prelude::Enum;

/// The key's root note.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    #[id = "c"]
    #[name = "C"]
    C,
    #[id = "c-sharp"]
    #[name = "C#"]
    CSharp,
    #[id = "d"]
    #[name = "D"]
    D,
    #[id = "d-sharp"]
    #[name = "D#"]
    DSharp,
    #[id = "e"]
    #[name = "E"]
    E,
    #[id = "f"]
    #[name = "F"]
    F,
    #[id = "f-sharp"]
    #[name = "F#"]
    FSharp,
    #[id = "g"]
    #[name = "G"]
    G,
    #[id = "g-sharp"]
    #[name = "G#"]
    GSharp,
    #[id = "a"]
    #[name = "A"]
    A,
    #[id = "a-sharp"]
    #[name = "A#"]
    ASharp,
    #[id = "b"]
    #[name = "B"]
    B,
}

impl Key {
    /// The root's pitch class, from 0 (C) to 11 (B).
    pub fn pitch_class(self) -> u32 {
        self.to_index() as u32
    }
}

/// Which notes of the key are targets.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    #[id = "chromatic"]
    #[name = "Chromatic"]
    Chromatic,
    #[id = "major"]
    #[name = "Major"]
    Major,
    #[id = "minor"]
    #[name = "Minor"]
    Minor,
    #[id = "harmonic-minor"]
    #[name = "Harmonic minor"]
    HarmonicMinor,
    #[id = "major-pentatonic"]
    #[name = "Major pentatonic"]
    MajorPentatonic,
    #[id = "minor-pentatonic"]
    #[name = "Minor pentatonic"]
    MinorPentatonic,
    #[id = "blues"]
    #[name = "Blues"]
    Blues,
    /// The notes ticked one by one, ignoring the key.
    #[id = "custom"]
    #[name = "Custom"]
    Custom,
}

impl Scale {
    /// The steps above the root, or `None` for [`Scale::Custom`].
    fn steps(self) -> Option<&'static [u32]> {
        Some(match self {
            Scale::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Scale::Major => &[0, 2, 4, 5, 7, 9, 11],
            Scale::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Scale::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Scale::MajorPentatonic => &[0, 2, 4, 7, 9],
            Scale::MinorPentatonic => &[0, 3, 5, 7, 10],
            Scale::Blues => &[0, 3, 5, 6, 7, 10],
            Scale::Custom => return None,
        })
    }
}

/// A set of pitch classes: bit 0 is C, bit 11 is B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoteSet(pub u16);

impl NoteSet {
    pub const ALL: NoteSet = NoteSet(0xfff);

    /// The scale's notes in the key, or `custom` for [`Scale::Custom`].
    pub fn new(key: Key, scale: Scale, custom: NoteSet) -> Self {
        match scale.steps() {
            Some(steps) => NoteSet(
                steps
                    .iter()
                    .fold(0, |set, step| set | 1 << ((key.pitch_class() + step) % 12)),
            ),
            None => custom,
        }
    }

    pub fn contains(self, midi: i32) -> bool {
        self.0 >> midi.rem_euclid(12) & 1 == 1
    }

    pub fn is_empty(self) -> bool {
        self.0 & 0xfff == 0
    }

    /// The set with one pitch class switched on or off.
    pub fn toggled(self, pitch_class: usize) -> Self {
        NoteSet(self.0 ^ 1 << (pitch_class % 12))
    }

    /// The allowed note nearest to `midi`, a fractional MIDI note.
    ///
    /// The note being corrected to, `current`, is kept until another one is `hysteresis` semitones
    /// nearer, so a voice that sits halfway between two notes doesn't flip between them.
    pub fn nearest(self, midi: f32, current: Option<i32>, hysteresis: f32) -> Option<i32> {
        if self.is_empty() {
            return None;
        }
        let centre = midi.round() as i32;
        let best = (centre - 12..=centre + 12)
            .filter(|&n| self.contains(n))
            .min_by(|&a, &b| (a as f32 - midi).abs().total_cmp(&(b as f32 - midi).abs()))?;
        match current.filter(|&c| self.contains(c)) {
            Some(c) if (c as f32 - midi).abs() < (best as f32 - midi).abs() + hysteresis => Some(c),
            _ => Some(best),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_major_is_the_white_keys() {
        let set = NoteSet::new(Key::C, Scale::Major, NoteSet::default());
        let white = [0, 2, 4, 5, 7, 9, 11];
        for pc in 0..12 {
            assert_eq!(set.contains(60 + pc), white.contains(&pc), "pitch class {pc}");
        }
    }

    #[test]
    fn a_minor_has_the_same_notes_as_c_major() {
        assert_eq!(
            NoteSet::new(Key::A, Scale::Minor, NoteSet::default()),
            NoteSet::new(Key::C, Scale::Major, NoteSet::default())
        );
    }

    #[test]
    fn custom_uses_the_ticked_notes() {
        let custom = NoteSet(0b1001);
        assert_eq!(NoteSet::new(Key::G, Scale::Custom, custom), custom);
    }

    #[test]
    fn snaps_to_the_nearest_note_in_the_scale() {
        let c_major = NoteSet::new(Key::C, Scale::Major, NoteSet::default());
        // C#4 isn't in C major: a slightly sharp C# goes to D, a flat one to C.
        assert_eq!(c_major.nearest(61.1, None, 0.0), Some(62));
        assert_eq!(c_major.nearest(60.9, None, 0.0), Some(60));
        assert_eq!(c_major.nearest(64.4, None, 0.0), Some(64));
        assert_eq!(NoteSet::ALL.nearest(61.4, None, 0.0), Some(61));
        assert_eq!(NoteSet::default().nearest(61.4, None, 0.0), None);
    }

    #[test]
    fn keeps_the_current_note_near_the_midpoint() {
        let all = NoteSet::ALL;
        assert_eq!(all.nearest(60.55, Some(60), 0.2), Some(60));
        assert_eq!(all.nearest(60.75, Some(60), 0.2), Some(61));
        // A note that left the scale isn't kept.
        let without_c = all.toggled(0);
        assert_eq!(without_c.nearest(60.1, Some(60), 0.2), Some(61));
    }
}
