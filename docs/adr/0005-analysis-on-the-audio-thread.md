---
status: accepted (built)
---

# The pitch is measured on the audio thread, 200 times a second

The correction has to follow the voice sample by sample, so the analysis runs inside `process`: every 5 ms, `src/corrector.rs` copies the latest frame out of a ring of the mono input, measures it and hands the shifter a new segment. 5 ms is well under the time a voice takes to change note, and the shifter only needs the pitch near each grain, not at every sample. Each measurement is one FFT of up to about 7,700 samples (Low voice at 192 kHz).

It stays real-time safe because the corrector allocates everything when the sample rate is set. nice-plug's `assert_process_allocs` fails debug builds that allocate during `process`, and the test `processing_never_allocates` runs a voice through every range under the same check.

The editor gets the latest reading and a ring of the last 1,024 readings (about 5 seconds) through atomics, so drawing never blocks the audio thread.

## Consequences

- Nothing added to the corrector's, tracker's or shifter's per-sample path may allocate, lock or block.
- If the analysis grows, measuring less often is the first lever, at the price of a coarser pitch track.
