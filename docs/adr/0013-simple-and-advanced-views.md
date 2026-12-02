---
status: accepted (built)
---

# Simple and advanced views

The window has two views, picked with SIMPLE and ADVANCED at the top:

- **Simple** (the default) shows the key and scale, the note display, the pitch graph and four knobs: Speed, Amount, Tolerance and Mix. The factory preset menu is at the top in both views.
- **Advanced** adds the Range selector (low, middle or high voice) to the top bar, and three knobs: Detune, Reference and Formant. Its knobs run Speed, Amount, Tolerance, Detune, Reference, Formant and Mix.

The key and scale, the note display, the pitch graph, the latency and the preset menu are in both views. The view only changes what's drawn. Every parameter stays the same in both views: hidden ones keep their values, keep shaping the sound, and stay automatable. Switching views never changes the audio.

Tolerance is in the simple view because most factory presets set it and it's the main lever for a natural sound. Formant is in the advanced view, since it changes the character of the voice rather than how it's corrected. Reference and Detune are tuning settings for the whole song, and Range sets the latency, so none of them is something a first correction needs.

When a control the simple view hides is away from its default, the simple view says so in orange in the top bar ("Also set in Advanced: Formant, Reference"). Clicking that line opens the advanced view. `AutoPitchParams::hidden_changes` decides what counts. A preset that sets the formant, such as Deeper Voice, will show "Formant" in the simple view, for that reason.

The view is saved with the session in a `#[persist = "advanced_view"]` field, not a parameter, so hosts don't list it among the automatable parameters.

## Considered Options

- **Hide the advanced controls behind a collapsible panel that grows the window:** hosts handle a plugin resizing itself unevenly, and the window size is the user's choice.
- **Reset the hidden controls when switching to simple:** switching views would change the sound, and switching back would lose settings.
- **A parameter for the view:** it would show up in the host's automation list, and automating a view makes no sense.
- **Keep the Range selector in both views:** the top bar has no room for it beside the view switch, the preset menu and the latency. Range is a per-song setting that a first correction doesn't need, so it's hidden in the simple view, and the warning covers a Range that has been changed.
- **Open sessions saved before this change in the advanced view:** sessions don't record which view they were made in, so they can't be told apart from new instances. The hidden-settings warning covers them instead: a session that uses a non-default Formant, Reference, Detune or Range opens in the simple view with those named.

## Consequences

- `advanced_view` is a saved identity like the parameter IDs: renaming it resets every saved session to the simple view.
- A new control has to be put in one view or the other. If it goes in the advanced view only, add it to `hidden_changes`.
- `simple_view_flags_hidden_controls_that_shape_the_sound` and `the_view_is_saved_with_the_session` cover the warning and the saving. How the views look still needs checking in a host or the standalone.
- The window stays resizable and keeps its size between views. The other plugins in the family can follow the same pattern: a persisted view flag and a warning for hidden settings that are changed.
