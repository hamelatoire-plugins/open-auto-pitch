//! The factory presets (ADR 0011).
//!
//! A preset is a list of parameter values by ID, in plain units. Any parameter it leaves out
//! goes back to its default, so applying a preset always lands on the same correction. The
//! per-song settings (range, key, scale, custom notes, reference and mix) are kept, so a
//! preset only changes how the voice is corrected, not what it's corrected to. The editor
//! applies presets through the host like any other knob move, so they're undoable and
//! automatable, and it shows a preset's name for as long as every parameter still matches it.

use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub values: &'static [(&'static str, f32)],
}

pub const PRESETS: [Preset; 10] = [
    Preset {
        name: "Natural",
        description: "Transparent correction that keeps the voice's slides and vibrato, and leaves near misses alone",
        values: &[("speed", 60.0), ("amount", 0.85), ("tolerance", 12.0)],
    },
    Preset {
        name: "Gentle Nudge",
        description: "A light hand: slow and partial, only steering notes that are clearly off",
        values: &[("speed", 150.0), ("amount", 0.6), ("tolerance", 25.0)],
    },
    Preset {
        name: "Studio Polish",
        description: "Firm but unnoticeable correction for a finished lead vocal",
        values: &[("speed", 35.0), ("amount", 1.0), ("tolerance", 5.0)],
    },
    Preset {
        name: "Slow Glide",
        description: "Very slow correction for ballads: long notes settle into tune, vibrato stays",
        values: &[("speed", 280.0), ("amount", 1.0), ("tolerance", 15.0)],
    },
    Preset {
        name: "Tight Pop",
        description: "Quick, full correction: every note sits right on pitch with a hint of polish",
        values: &[("speed", 10.0), ("amount", 1.0), ("tolerance", 0.0)],
    },
    Preset {
        name: "Hard Snap",
        description: "Instant correction: notes jump between steps for the stepped, robotic effect",
        values: &[("speed", 0.0), ("amount", 1.0), ("tolerance", 0.0)],
    },
    Preset {
        name: "Deeper Voice",
        description: "Natural correction with the formants lowered, for a bigger, darker voice",
        values: &[("speed", 45.0), ("amount", 0.9), ("tolerance", 8.0), ("formant", -2.5)],
    },
    Preset {
        name: "Brighter Voice",
        description: "Natural correction with the formants raised, for a smaller, younger voice",
        values: &[("speed", 45.0), ("amount", 0.9), ("tolerance", 8.0), ("formant", 2.0)],
    },
    Preset {
        name: "Giant Robot",
        description: "Hard snapping with the formants far down: a huge mechanical voice",
        values: &[("speed", 0.0), ("amount", 1.0), ("tolerance", 0.0), ("formant", -4.5)],
    },
    Preset {
        name: "Tiny Robot",
        description: "Hard snapping with the formants far up: a small, chirpy mechanical voice",
        values: &[("speed", 0.0), ("amount", 1.0), ("tolerance", 0.0), ("formant", 4.5)],
    },
];

/// The parameters a preset doesn't set itself: the per-song ones, which stay where the user
/// put them.
pub const KEPT: [&str; 17] = [
    "range", "key", "scale", "on_1", "on_2", "on_3", "on_4", "on_5", "on_6", "on_7", "on_8", "on_9", "on_10",
    "on_11", "on_12", "reference", "mix",
];

impl Preset {
    /// The normalized value this preset gives the parameter, or `None` for one it keeps.
    ///
    /// # Safety
    ///
    /// `param` must point into parameters that are still alive.
    pub unsafe fn target(&self, id: &str, param: ParamPtr) -> Option<f32> {
        if KEPT.contains(&id) {
            return None;
        }
        unsafe {
            Some(match self.values.iter().find(|(i, _)| *i == id) {
                Some(&(_, plain)) => param.preview_normalized(plain),
                None => param.default_normalized_value(),
            })
        }
    }

    /// Whether every parameter matches this preset.
    pub fn matches(&self, params: &dyn Params) -> bool {
        params.param_map().into_iter().all(|(id, ptr, _)| unsafe {
            self.target(&id, ptr).is_none_or(|t| (ptr.unmodulated_normalized_value() - t).abs() < 1e-4)
        })
    }

    /// Sets every parameter through the host, as one gesture per parameter.
    pub fn apply(&self, params: &dyn Params, gui: &GuiContext) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = self.target(&id, ptr) {
                    gui.raw_begin_set_parameter(ptr);
                    gui.raw_set_parameter_normalized(ptr, t);
                    gui.raw_end_set_parameter(ptr);
                }
            }
        }
    }
}

/// The preset the parameters match, if any.
pub fn current(params: &dyn Params) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.matches(params))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corrector::Corrector;
    use crate::AutoPitchParams;
    use std::f32::consts::TAU;

    fn load(params: &AutoPitchParams, preset: &Preset) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = preset.target(&id, ptr) {
                    ptr._internal_set_normalized_value(t);
                }
            }
        }
    }

    fn set_plain(param: &FloatParam, plain: f32) {
        unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(plain)) };
    }

    #[test]
    fn presets_name_real_parameters_in_range() {
        let params = AutoPitchParams::default();
        let map = params.param_map();
        for kept in KEPT {
            assert!(map.iter().any(|(id, _, _)| id == kept), "no parameter {kept} to keep");
        }
        for preset in &PRESETS {
            for &(id, plain) in preset.values {
                assert!(!KEPT.contains(&id), "{}: sets the kept {id}", preset.name);
                let (_, ptr, _) = map
                    .iter()
                    .find(|(i, _, _)| i == id)
                    .unwrap_or_else(|| panic!("{}: no parameter {id}", preset.name));
                let back = unsafe { ptr.preview_plain(ptr.preview_normalized(plain)) };
                assert!(
                    (back - plain).abs() <= plain.abs() * 1e-3 + 1e-3,
                    "{}: {id} = {plain} comes back as {back}",
                    preset.name
                );
            }
        }
    }

    #[test]
    fn an_applied_preset_is_recognised_until_a_knob_moves() {
        let params = AutoPitchParams::default();
        assert!(current(&params).is_none());
        let mut names = std::collections::BTreeSet::new();
        for preset in &PRESETS {
            assert!(names.insert(preset.name), "{} twice", preset.name);
            load(&params, preset);
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
            // The per-song settings don't count.
            set_plain(&params.reference, 442.0);
            set_plain(&params.mix, 0.5);
            unsafe {
                params.custom[1].on.as_ptr()._internal_set_normalized_value(0.0);
            }
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
        }
        set_plain(&params.speed, 123.0);
        assert!(current(&params).is_none());
    }

    #[test]
    fn every_preset_corrects_without_nans() {
        const SR: f32 = 48_000.0;
        for preset in &PRESETS {
            let params = AutoPitchParams::default();
            load(&params, preset);
            let settings = params.settings();
            let formant = 2f32.powf(params.formant.value() / 12.0);
            let mut corrector = Corrector::new(SR, params.range.value());
            let (mut wet, mut dry) = ([0.0; 2], [0.0; 2]);
            let mut phase = 0.0f32;
            let mut energy = 0.0;
            for i in 0..48_000 {
                // A slightly flat A3 with vibrato.
                let midi = 56.7 + 0.3 * (i as f32 / SR * 5.0 * TAU).sin();
                phase = (phase + 440.0 * 2f32.powf((midi - 69.0) / 12.0) / SR).fract();
                let x: f32 = (1..=6).map(|h| 0.3 / h as f32 * (TAU * phase * h as f32).sin()).sum();
                corrector.process(&[x, x], &settings, formant, &mut wet, &mut dry);
                assert!(wet.iter().all(|v| v.is_finite()), "{}: {wet:?} at {i}", preset.name);
                energy += wet[0] * wet[0];
            }
            assert!(energy > 1.0, "{}: silent", preset.name);
        }
    }
}
