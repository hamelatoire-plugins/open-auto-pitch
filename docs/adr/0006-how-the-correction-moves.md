---
status: accepted (built)
---

# How the correction moves: target, tolerance, amount and speed

Each analysis turns the pitch heard into a correction in semitones (`src/tracker.rs`):

1. **Target:** the nearest note of the scale, after the Detune offset and against the Reference frequency. The note being corrected to is kept until another one is 0.15 semitones nearer, so a voice halfway between two notes doesn't flip between them.
2. **Tolerance:** only the part of the deviation beyond the tolerance is corrected, so a voice inside it moves freely and keeps its expression.
3. **Amount:** that correction is scaled from 0 to 100%.
4. **Speed:** the correction glides toward the result with a one-pole smoother whose time constant is the Speed. At 0 ms it jumps at once, which is the stepped, robotic effect. Because the *correction* is smoothed rather than the output pitch, a slow speed lets fast vibrato through while still pulling the average onto the note.

Short unpitched gaps (up to 40 ms) keep the last pitch, so a dip in clarity mid-note doesn't release the correction. Longer ones let the correction go, no faster than 30 ms, so the next consonant isn't shifted.

The scale is a key and one of seven built-in scales, or a custom set of notes stored as twelve parameters. Clicking a key on the editor's keyboard copies the current scale into the custom notes and switches to Custom, so any scale is one click away from being edited.

## Considered Options

- **Smoothing the output pitch instead of the correction:** it flattens vibrato even at slow speeds, which is the opposite of what a slow speed is for.
- **A Scale parameter only, with no custom notes:** simpler, but songs that borrow notes, or melodies that should avoid some, need a way to pick notes one by one.

## Consequences

- The custom notes' parameter IDs are `on_1` (C) to `on_12` (B), from nice-plug's nested arrays. Like every parameter ID, they're permanent.
- Corrections are limited to ±7 semitones; anything further is a wrong reading, not a wrong note.
