---
status: accepted (built)
---

# Factory presets are applied by the editor through the host

The editor has a preset menu with ten factory presets, from transparent to robotic: Natural, Gentle Nudge, Studio Polish, Slow Glide, Tight Pop, Hard Snap, Deeper Voice, Brighter Voice, Giant Robot and Tiny Robot. A preset is a list of parameter IDs and plain values in `src/presets.rs`; any parameter it leaves out goes back to its default, so applying a preset always gives the same correction.

The range, key, scale, custom notes, reference and mix are left where they are. They belong to the song and the singer, not to the sound of the correction, so a preset can be tried on a vocal without undoing its setup. A preset only sets the speed, amount, tolerance, detune and formant.

Applying a preset sets each parameter through the host like a knob move, so it's undoable and recorded by automation. There's no preset parameter and nothing extra saved with the session: the menu shows a preset's name for as long as every parameter matches it, and "Custom" once something moves.

This follows Open Lo-Fi's presets, so the plugins in the family work the same way.

## Considered Options

- **A preset parameter the host can automate:** switching it would have to set every other parameter from the audio thread, which hosts don't expect, and its saved value could disagree with the knobs.
- **The host's own preset system:** it differs per format and host, and CLAP presets need a preset-discovery factory nice-plug doesn't provide.
- **Presets that also set the key and scale:** a preset chosen for its sound would then retune the vocal to the wrong key.

## Consequences

- Adding a preset is a new entry in `PRESETS`. Tests check that every value names a real parameter that isn't kept and fits its range, that an applied preset is recognised, and that every preset corrects a voice without NaNs.
- The presets only use generic names. Don't name them after products or brands.
