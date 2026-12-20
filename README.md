# Open Auto Pitch

An automatic pitch correction plugin for voices, in VST3 and CLAP formats (plus Audio Unit on
macOS), written in Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug) and egui.

<img src="docs/screenshots/plugin.png" alt="Open Auto Pitch correcting a sung melody to C major: the heard pitch wavers around the notes and the corrected pitch steps onto them" width="720">

- Pulls a voice onto the notes of a **key and scale**: chromatic, major, minor, harmonic minor,
  major and minor pentatonic, blues, or a **custom** set of notes. Click a key on the keyboard
  to add or remove a note.
- **Speed** from 0 ms, a hard snap for the stepped robotic effect, to 400 ms, a gentle pull that
  leaves vibrato alone.
- **Amount** to apply part of the correction, and **Tolerance** to leave the voice alone while
  it's within a few cents of the note.
- **Detune** to move every target note by up to a semitone, and a **Reference** for A4 from 415
  to 466 Hz.
- Keeps the voice's **formants**, so corrected notes don't sound like a different singer, and a
  **Formant** knob to move them by up to five semitones on purpose.
- **Mix** of the corrected voice with the original.
- **Factory presets**: Natural, Gentle Nudge, Studio Polish, Slow Glide, Tight Pop, Hard Snap,
  Deeper Voice, Brighter Voice, Giant Robot and Tiny Robot. They set how the voice is corrected
  (speed, amount, tolerance, detune and formant) and leave the range, key, scale, reference and
  mix where they are. The menu shows a preset's name until a knob moves.
- **User presets**: save the current settings under a name, load them from the same menu as the
  factory presets, and delete them. Each is a JSON file in `Documents\Hamelatoire\Open Auto Pitch\Presets`
  on Windows, `~/Documents/Hamelatoire/Open Auto Pitch/Presets` on Linux, or
  `~/Library/Audio/Presets/Hamelatoire/Open Auto Pitch/Presets` on macOS. Its Folder button opens the
  folder. See [ADR 0014](docs/adr/0014-user-presets.md).
- A **Range** for low, middle or high voices, which sets the lowest note the plugin listens for.
  The latency is about 40 ms for every range, so changing the range never moves the voice against
  the other tracks ([ADR 0017](docs/adr/0017-latency-only-from-activate.md)). The plugin reports it
  to the host, which keeps the voice in time with the other tracks.
- The note being corrected to, how far off the voice is before and after, and a scrolling graph
  of the last five seconds of the pitch heard and the pitch played over a piano roll of the
  scale.
- **Simple and advanced views**, picked with SIMPLE and ADVANCED at the top. The simple view
  has Speed, Amount, Tolerance and Mix, with the key, scale, note and graph. The advanced view adds
  the Range selector, Detune, Reference and Formant. A simple view that's hiding a setting away from
  its default says so in orange, and a click opens the advanced view. See
  [ADR 0013](docs/adr/0013-simple-and-advanced-views.md).
- Mono or stereo. Drag the corner to resize the window. Drag a knob up or down to turn it, hold
  Shift for fine steps, and double-click to reset it.
- **From the keyboard:** Tab to a control. The arrows turn a knob (Page Up and Down in bigger
  steps), and on the scale keyboard they move between keys, with Space or Enter to switch one.
  Screen readers can't see the plugin window yet ([ADR 0020](docs/adr/0020-accessibility.md)).
- **Updates**, off by default: turn on **Check for updates** and, at most once a day, the plugin
  asks GitHub for the latest release and says when there's a newer one. GitHub sees your IP
  address and the plugin's version. Nothing is downloaded or installed
  ([ADR 0016](docs/adr/0016-update-notice.md)).

## How it works

`src/corrector.rs` measures the pitch 200 times a second with the McLeod Pitch Method
(`src/pitch.rs`, from Open Pitch to MIDI). `src/tracker.rs` picks the nearest note of the
scale and glides the correction toward it at the Speed. `src/shifter.rs` shifts the voice with
pitch-synchronous overlap-add (PSOLA): it cuts the voice into grains two periods long and lays
them down again at the new period, which changes the pitch without moving the formants.
Everything is allocated before playback starts, so the audio thread never allocates.

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle auto_pitch --release
```

This writes `target/bundled/AutoPitch.vst3` and `AutoPitch.clap`. On Windows, copy them to
`C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS (universal:
Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are attached to each run
as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`,
`.claude/`, `.github/workflows/pages.yml` or any `.md` file) skips the build steps, so its
required checks pass at once.

The macOS build also has `AutoPitch.component`, an Audio Unit for Logic, GarageBand and other
hosts that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal auto_pitch --release`. CI checks it with Apple's `auval`.

For hosts that load only AUv3, `./au/build-auv3.sh` (it needs Xcode) builds `AutoPitch AUv3.app`,
which carries the extension. Put it in `/Applications` and open it once so macOS lists it. See
[ADR 0019](docs/adr/0019-auv3-through-clap-wrapper.md).

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag with
`xattr -dr com.apple.quarantine` on each bundle.

There's also a standalone app:

```sh
cargo run --release --bin auto-pitch-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to correct it. If
WASAPI complains about the buffer size, pass `--sample-rate` and `--period-size` to match the
interface, such as `--sample-rate 44100 --period-size 1024`. The standalone can't report its
latency, so its output is about 40 ms late.

### Installing on Windows with the wizard

Download `open-auto-pitch-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-auto-pitch/releases/latest) and run
it. It asks for administrator rights, then has a checkbox for each format: VST3 goes to
`C:\Program Files\Common Files\VST3` and CLAP to `C:\Program Files\Common Files\CLAP`. Run it
again to update. The installer isn't signed, so SmartScreen may warn about it. Choose
"More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6,
bundle the plugin, then run `installer/windows/build.ps1`:

```powershell
cargo xtask bundle auto_pitch --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-auto-pitch-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-auto-pitch/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` and `.../Components` (the Audio Unit), and the AUv3 app to
`/Applications` (open it once so macOS lists its extension),
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-auto-pitch
sudo pkgutil --forget com.hamelatoire.open-auto-pitch.vst3   # and .clap, .au, .auv3
```

To build the package yourself on a Mac, bundle the plugin and the Audio Units as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0012](docs/adr/0012-macos-installer-with-pkgbuild.md).

### Installing on Linux with a package

Each release has a package for each distribution family, from the
[latest release](https://github.com/hamelatoire-plugins/open-auto-pitch/releases/latest):

- Debian and Ubuntu: `open-auto-pitch-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-auto-pitch-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-auto-pitch-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The plugins go to `/usr/lib/vst3/AutoPitch.vst3` and `/usr/lib/clap/AutoPitch.clap`, where hosts
look by default. Installing needs root. Remove the plugin with the same package manager:
`sudo apt remove open-auto-pitch`, `sudo dnf remove open-auto-pitch` or
`sudo pacman -R open-auto-pitch`.

Without root, copy the bundles into `~/.vst3` and `~/.clap` from the zip instead. Then your host
may list the plugin twice if the package is installed too.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds whichever of `dpkg-deb`, `rpmbuild` and `makepkg` is installed, and writes to
`target/installer/`. Run `makepkg` as a normal user. See
[ADR 0015](docs/adr/0015-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests run synthetic voices through the plugin's parts. They check that scales pick the
right notes, that the correction reaches the note at the Speed and respects Amount, Tolerance,
Detune and Reference, that the shifter moves the pitch to within 5 cents and keeps the level
within 2 dB and the formant shift keeps the pitch, that a flat voice comes out in tune and a
slide comes out as steps, that every preset names real parameters in range, is recognised once
applied and corrects a voice without NaNs, that processing never allocates, and that the simple
view names the hidden settings that are away from their defaults and the view is saved with the session.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-auto-pitch/releases), add a
label to the pull request before merging it:

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Unit in the macOS zip, the Windows and macOS
installers, `latest.json` for the update notice, and the Linux packages (.deb, .rpm and Arch). To publish a specific version, push a tag such as `v0.2.0`. See
[ADR 0008](docs/adr/0008-release-label-on-the-pull-request.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains,
then opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
