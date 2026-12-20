---
status: accepted (built)
---

# Host checks: block size, sample rates, and validators in CI

Ports Open Bass Pedalboard's host compatibility checks (ADR 0069 there). `process` is now a thin wrapper over `AutoPitch::process_channels`, so `src/host_tests.rs` drives the whole of it as a host would.

## What is checked

- The output is identical at host blocks of 1, 7, 64, 100, 441, 480, 512, 1024 and 4096 frames, mono and stereo, also with hard correction and a formant shift. The pedalboard had a fault here (its commit 0483263, in its pedal chain); this plugin runs sample by sample and needed no fix.
- 44.1, 48, 88.2, 96 and 192 kHz give a finite voice.
- A `validate` job runs clap-validator 0.4.1 on the CLAP (Windows and Linux) and pluginval 1.0.4 at strictness 5 on the VST3 (Windows). It is outside the ruleset and `continue-on-error`.

## Not checked

No DAW was run by hand. The block-size tests keep parameters still: settings are read once per block, so automated values do land at block boundaries.
