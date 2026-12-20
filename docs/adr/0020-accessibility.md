---
status: accepted (built)
---

# Accessibility: keyboard, contrast and colour vision

Ports the built part of Open Bass Pedalboard's accessibility work (ADR 0068 there) to this editor.

## What is built

- **Keyboard.** A focused knob steps 1% on an arrow key, 10% on Page Up or Down, a tenth as far with Shift. The scale keyboard takes focus too: the arrows move a cursor over the keys, Space or Enter switches the note. Both claim the arrow keys (`set_focus_lock_filter`), or egui would use them to move focus. Both draw a white focus outline. Buttons already work with Tab, Space and Enter.
- **Contrast.** DIM went from grey 80 (about 2:1) to 136, the smallest grey at 4.5:1 where it is drawn. LABEL is a little lighter. The keys' letters pass 4.5:1.
- **Colour vision.** Lit and unlit keys differ by 3:1 or more in lightness. The amber and blue of the heard and corrected pitch stay apart under simulated protanopia, deuteranopia and tritanopia, and each also has a text label. The palette is otherwise unchanged.
- **Labels.** Knobs and the keyboard give egui a `WidgetInfo`.
- `src/accessibility.rs` holds the key steps and the arithmetic, and the editor's tests check the real constants.

## Not built

**Screen readers hear nothing.** egui's AccessKit is off and egui-baseview has no bridge to the host's window, so the labels wait for one. The note display and the pitch graph are painted only, and have no text alternative.
