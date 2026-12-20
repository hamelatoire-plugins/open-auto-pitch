# Open Auto Pitch

An automatic pitch correction plugin for voices (VST3 and CLAP, plus an Audio Unit on macOS) in Rust, built with nice-plug and egui. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                          # scale, tracker, shifter and corrector tests on synthetic voices
cargo xtask bundle auto_pitch --release   # target/bundled/<name>.vst3 and .clap
cargo run --release --bin auto-pitch-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the processing. Listen to changes to the shifter or tracker on a real voice too: the tests check pitch and level, not how natural it sounds.

## Where things are

- `src/pitch.rs`: the McLeod pitch detector, copied from Open Pitch to MIDI.
- `src/scale.rs`: keys, scales and the nearest target note.
- `src/tracker.rs`: turns each measured frame into a target and a smoothed correction (ADR 0006).
- `src/shifter.rs`: the PSOLA pitch shifter (ADR 0003).
- `src/corrector.rs`: runs the tracker every 5 ms and feeds the shifter (ADR 0005).
- `src/presets.rs`: the factory presets the editor applies (ADR 0011).
- `src/user_presets.rs`: saving, loading and deleting the user's own presets as JSON files (ADR 0014). Copied unchanged from Open Lo-fi (ADR 0016 there); don't edit it here.
- `src/lib.rs`: parameters, latency reporting and what the editor reads. `src/editor.rs`: the window.
- `src/update_check.rs`: the opt-in update notice (ADR 0016). `src/accessibility.rs`: keyboard steps and the contrast checks (ADR 0020). `src/host_tests.rs`: block-size and sample-rate checks (ADR 0018).
- `au/`: the Audio Unit (ADR 0010) and the AUv3 app (`build-auv3.sh`, ADR 0019), both wrapping the CLAP.
- `installer/`: the Windows wizard (`windows/`, ADR 0009), the macOS package (`macos/`, ADR 0012) and the Linux packages (`linux/build.sh`: .deb, .rpm and Arch, system-wide, ADR 0015).

## Rules the code depends on

- **Real-time safe `process`:** the detector, tracker and shifter run on the audio thread (ADR 0005). Allocate every buffer when the sample rate is set, and never lock there. `assert_process_allocs` fails debug builds that allocate in `process`, and `processing_never_allocates` makes the same check in the tests; keep it passing.
- **The latency is one frame of the lowest range, for every range:** the shifter reads up to `period × (1 + formant ratio)` behind the newest sample, which the frame must cover (ADR 0004). Widening the formant range or lowering a range's lowest note means checking that bound. The latency is reported only from `activate` and no parameter changes it (ADR 0017, CLAP 1.2); `the_latency_is_the_same_for_every_range` holds it.
- **The output doesn't depend on the host's block size:** `src/host_tests.rs` runs `process` at block sizes from 1 to 4096 frames and needs them to match exactly (ADR 0018).
- **A ratio of one passes the voice through:** `ratio_one_passes_the_input_through_after_the_latency` checks it; a change to the grain window or gain must keep it passing.
- **Saved identities are permanent:** hosts save the parameter `#[id]`s (including the custom notes' `on_1` to `on_12`), the `user-preset` and `advanced_view` persist keys, the `Range`, `Key` and `Scale` variant `#[id]`s, `CLAP_ID`, `VST3_CLASS_ID`, the AU's and AUv3's manufacturer and subtype codes and bundle identifiers in `au/CMakeLists.txt` (ADR 0010, ADR 0019), the installer's `AppId` (ADR 0009), the macOS package identifiers (ADR 0012) and the Linux package names (ADR 0015). Renaming one breaks every saved session or install, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset. Auto-merge is on, so a pull request can be set to merge once those checks pass.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0008). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
