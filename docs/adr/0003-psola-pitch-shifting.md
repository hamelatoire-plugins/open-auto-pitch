---
status: accepted (built)
---

# The pitch is shifted with PSOLA, which keeps the formants

Correcting a voice means shifting it by a fraction of a semitone, many times a second, without it sounding like a chipmunk or a robot (unless asked). `src/shifter.rs` uses pitch-synchronous overlap-add (PSOLA): the input is cut into Hann-windowed grains two periods long, one period apart, and the grains are laid down again one *new* period apart. The voice repeats at the new pitch while each grain keeps the shape of the vocal tract that made it, so the formants stay where they were with no extra work. Raising the pitch reuses some grains and lowering it skips some.

The analysis marks stay exactly one period apart, so successive grains line up with the waveform. Each grain's period and ratio come from the latest analysis whose frame centre is at or before the grain's input time, so the shifter follows the pitch the frame measured rather than one from later audio.

The formant shift stretches the inside of each grain by up to ±5.8 semitones without changing how often the grains repeat, so it moves the voice's character without moving its pitch.

Shifting packs or spreads the grains `ratio` times as densely, and grains from different periods add up by power, so each grain is scaled by `1/√ratio`. At a ratio of one, the grains are Hann windows half their length apart, which sum to exactly one, and the output is the input delayed (`ratio_one_passes_the_input_through_after_the_latency`).

## Considered Options

- **A phase vocoder (FFT):** good for polyphonic material, but it smears the attacks of a solo voice, needs a separate step to keep formants, and costs more.
- **A plain delay-line pitch shifter with two crossfaded taps:** cheap and simple, but it moves the formants with the pitch and its crossfades flutter at a rate unrelated to the voice.
- **Resampling with a spectral-envelope correction:** the best quality, but far more code and CPU for corrections that are usually under a semitone.

## Consequences

- The shifter needs the voice's period, so unpitched sound (breaths, consonants) is cut into short fixed grains (6 ms) and passed through at a ratio of one.
- PSOLA assumes one voice. Chords, doubled vocals and reverb in the input come out grainy.
- `shifts_the_pitch_by_the_ratio`, `keeps_the_level` and `the_formant_shift_keeps_the_pitch` check the shifter on a synthetic voice; keep them passing.
