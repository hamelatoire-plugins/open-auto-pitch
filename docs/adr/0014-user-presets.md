---
status: accepted (built)
---

# User presets are JSON files in a per-user folder, handled by a module every plugin copies

Users can save the current settings as a preset of their own, load it later from the same menu as the factory presets ([ADR 0011](0011-factory-presets-in-the-editor.md)), and delete it. All of it is in `src/user_presets.rs`, which has nothing specific to Open Auto Pitch: the plugin passes in its name, its CLAP ID, the parameters a preset leaves alone (`presets::KEPT`) and its factory presets. Every Hamelatoire plugin copies that file unchanged, since the plugins share no crate. The module and its design are the same as [Open Lo-fi's ADR 0016](https://github.com/hamelatoire-plugins/open-lofi/blob/main/docs/adr/0016-user-presets.md).

## Where the files go

One file per preset, `<name>.json`, in:

| System  | Folder                                                    |
| ------- | --------------------------------------------------------- |
| Windows | `Documents\Hamelatoire\<plugin name>\Presets`             |
| Linux   | `~/Documents/Hamelatoire/<plugin name>/Presets` (the XDG documents folder, else `~/.local/share`) |
| macOS   | `~/Library/Audio/Presets/Hamelatoire/<plugin name>/Presets` |

The plugin name is `Plugin::NAME` ("Open Auto Pitch"). Documents is where people look for their own files and what they back up, and it's the same folder for every host, format (VST3, CLAP, AU) and plugin version. The editor's Folder button opens the folder in the file manager.

## The file

```json
{
  "format": 1,
  "plugin": "com.hamelatoire.auto-pitch",
  "name": "My Pop Vocal",
  "values": { "speed": 12.0, "amount": 0.9, "tolerance": 5.0, "detune": 0.0 }
}
```

- `values` has every parameter, by its `#[id]`, as a **plain** value: the units the knob shows, switches as 0 or 1, choices by their index. The factory presets use the same form, so a saved preset reads like one. The `KEPT` parameters (range, key, scale, custom notes, reference and mix) are saved in the file too, but loading leaves them where they are.
- The file name is the preset's name in the menu, so renaming a file renames the preset.
- `plugin` is the CLAP ID, so a file dropped in another plugin's folder is skipped.

## Compatibility

- **Unknown IDs are ignored**, and **missing IDs go back to their default**, so loading a preset always gives the same correction.
- Unknown fields are ignored. `format` goes up only for a change older versions can't read, and they skip such files.
- A file that isn't valid JSON, has a value of the wrong type, has a newer `format` or another plugin's ID is skipped, and the menu counts the skipped files. Nothing panics on a bad file.

## Behaviour

- Loading goes through the host (`GuiContext`), one gesture per parameter, like a factory preset, so it's undoable and automatable.
- The menu shows the selected user preset's name while every parameter matches it, then the factory preset that matches, then "Custom".
- The selected user preset's name is a `#[persist]` field (`user-preset`), so it survives closing the editor and reloading the project. It's only written from the GUI thread and by the host's state loading, never read by `process`.
- Save asks for a name, prefilled with the selected preset's, and asks before replacing an existing file. The file is written to a temporary file and renamed, so a failed write never leaves half a preset. Delete asks first and removes the file.
- All file access is on the GUI thread: when the editor opens, when the menu opens, and on Save, Delete and Folder. The audio thread never touches it, so ADR 0005 holds.

## Considered Options

- **The host's own preset system:** it differs per host and format, doesn't move between hosts, and CLAP needs a preset-discovery factory nice-plug doesn't provide (ADR 0011).
- **Normalized values:** a range change would silently turn every saved preset into a different correction.
- **One file with every preset:** harder to share one preset, and one bad write loses them all.
- **A shared crate:** the plugins are separate repositories; a copied file with its tests keeps each repository building on its own.

## Consequences

- Changing `Plugin::NAME` moves the presets folder; don't, or move the files.
- A fix to `user_presets.rs` has to be copied to every plugin.
- Keyboard input in the name prompt depends on the host passing keys to the plugin window, like any text field in the editor.
