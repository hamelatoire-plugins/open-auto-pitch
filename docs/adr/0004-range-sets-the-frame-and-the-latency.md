---
status: accepted (built)
---

# The voice range sets the frame, and so the latency

> Since ADR 0017 the range still sets the frame, but every range reports the lowest range's latency, about 40 ms, and switching range no longer restarts the shifter.

The pitch detector needs a frame of about 2.5 periods of the lowest note it can find, and the shifter needs every sample of a grain (a period on each side, stretched by the formant shift) to have arrived before it plays the grain. Both are set by the lowest note, so the plugin's latency is one detection frame of the chosen range:

| Range        | Lowest note | Latency at any sample rate |
| ------------ | ----------- | -------------------------- |
| Low voice    | C2, 65 Hz   | about 40 ms                |
| Middle voice | G2, 98 Hz   | about 27 ms                |
| High voice   | E3, 165 Hz  | about 16 ms                |

The plugin reports the latency to the host, which delays the other tracks to match, so the corrected voice stays in time. Every range's detector is allocated when the sample rate is set, so switching range never allocates; it does restart the shifter from silence, because the latency changes.

## Considered Options

- **One frame for every voice:** simpler, but a soprano would pay a bass's latency for nothing.
- **A shorter frame, detecting from fewer periods:** less latency, but octave errors on low voices, which are far worse than a little delay.

## Consequences

- Notes below the chosen range are read an octave high or not at all, and come out wrong.
- The editor shows the chosen range's latency, so the trade-off is visible.
- Switching range while playing causes a short gap. It's a setup choice, not something to automate.
- The standalone can't report latency, so its output is late by that much.
