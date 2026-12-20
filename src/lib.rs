use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

pub mod accessibility;
pub mod corrector;
mod editor;
#[cfg(test)]
mod host_tests;
pub mod notes;
pub mod pitch;
pub mod presets;
pub mod scale;
pub mod shifter;
pub mod tracker;
pub mod update_check;
pub mod user_presets;

use corrector::{Corrector, MAX_CHANNELS};
use scale::{Key, NoteSet, Scale};
use tracker::{Range, Settings};

/// No note, in [`Shared::target`].
pub const NO_NOTE: i32 = -1;
/// How many analyses the pitch graph keeps: about 5 seconds.
pub const GRAPH_LENGTH: usize = 1024;

/// What the audio thread hands to the editor.
pub struct Shared {
    /// The pitch heard as a fractional MIDI note, or NaN when there's none.
    pub input_midi: AtomicF32,
    /// The note being corrected to, or [`NO_NOTE`].
    pub target: AtomicI32,
    /// The correction applied, in semitones.
    pub shift: AtomicF32,
    /// The latency, in seconds. The same for every range (ADR 0017).
    pub latency_seconds: AtomicF32,
    /// The pitch heard and the pitch played for each analysis, as MIDI notes or NaN, in a ring
    /// that `graph_head` points one past the end of.
    pub graph_in: Box<[AtomicF32]>,
    pub graph_out: Box<[AtomicF32]>,
    pub graph_head: AtomicUsize,
}

impl Default for Shared {
    fn default() -> Self {
        let ring = || (0..GRAPH_LENGTH).map(|_| AtomicF32::new(f32::NAN)).collect();
        Self {
            input_midi: AtomicF32::new(f32::NAN),
            target: AtomicI32::new(NO_NOTE),
            shift: AtomicF32::new(0.0),
            latency_seconds: AtomicF32::new(0.0),
            graph_in: ring(),
            graph_out: ring(),
            graph_head: AtomicUsize::new(0),
        }
    }
}

pub struct AutoPitch {
    params: Arc<AutoPitchParams>,
    editor_state: Arc<EguiEditorState>,
    shared: Arc<Shared>,
    /// Created in `activate()`, once the sample rate is known.
    corrector: Option<Corrector>,
    sample_rate: f32,
}

/// One note of the custom scale.
#[derive(Params)]
pub struct CustomNote {
    #[id = "on"]
    pub on: BoolParam,
}

#[derive(Params)]
pub struct AutoPitchParams {
    /// The voice's range: the lowest note listened for.
    #[id = "range"]
    pub range: EnumParam<Range>,

    #[id = "key"]
    pub key: EnumParam<Key>,
    #[id = "scale"]
    pub scale: EnumParam<Scale>,
    /// The notes of [`Scale::Custom`], from C to B. Their IDs are `on_1` to `on_12`.
    #[nested(array, group = "Custom scale")]
    pub custom: [CustomNote; 12],

    /// How long the correction takes to reach a note. 0 snaps at once.
    #[id = "speed"]
    pub speed: FloatParam,
    /// How much of the correction is applied.
    #[id = "amount"]
    pub amount: FloatParam,
    /// Deviations from the note within this are left alone.
    #[id = "tolerance"]
    pub tolerance: FloatParam,
    /// Moves every target note, in cents.
    #[id = "detune"]
    pub detune: FloatParam,
    /// The frequency of A4.
    #[id = "reference"]
    pub reference: FloatParam,
    /// Moves the voice's formants, in semitones, without changing its pitch.
    #[id = "formant"]
    pub formant: FloatParam,
    /// The corrected voice over the dry one.
    #[id = "mix"]
    pub mix: FloatParam,

    /// Whether the editor shows every control (ADR 0012). Saved with the session, not a
    /// parameter, so hosts don't list it.
    #[persist = "advanced_view"]
    pub advanced_view: Arc<AtomicBool>,

    /// The name of the user preset the editor last applied, so its menu can show it while the
    /// settings still match it. Saved with the project, like `advanced_view` (ADR 0014).
    #[persist = "user-preset"]
    pub user_preset: Arc<RwLock<String>>,
}

fn percent(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

impl Default for AutoPitchParams {
    fn default() -> Self {
        Self {
            range: EnumParam::new("Range", Range::Mid),
            key: EnumParam::new("Key", Key::C),
            scale: EnumParam::new("Scale", Scale::Chromatic),
            custom: std::array::from_fn(|i| CustomNote {
                on: BoolParam::new(format!("Custom {}", notes::note_letter(i as i32)), true),
            }),
            speed: FloatParam::new(
                "Speed",
                20.0,
                FloatRange::Skewed { min: 0.0, max: 400.0, factor: FloatRange::skew_factor(-1.5) },
            )
            .with_step_size(0.1)
            .with_unit(" ms"),
            amount: percent("Amount", 1.0),
            tolerance: FloatParam::new("Tolerance", 0.0, FloatRange::Linear { min: 0.0, max: 50.0 })
                .with_step_size(1.0)
                .with_unit(" cents"),
            detune: FloatParam::new("Detune", 0.0, FloatRange::Linear { min: -100.0, max: 100.0 })
                .with_step_size(1.0)
                .with_unit(" cents"),
            reference: FloatParam::new("Reference", 440.0, FloatRange::Linear { min: 415.0, max: 466.0 })
                .with_step_size(0.1)
                .with_unit(" Hz"),
            formant: FloatParam::new("Formant", 0.0, FloatRange::Linear { min: -5.0, max: 5.0 })
                .with_smoother(SmoothingStyle::Linear(50.0))
                .with_step_size(0.01)
                .with_unit(" st"),
            mix: percent("Mix", 1.0),
            advanced_view: Arc::new(AtomicBool::new(false)),
            user_preset: Arc::new(RwLock::new(String::new())),
        }
    }
}

impl AutoPitchParams {
    /// The names of the controls only the advanced view shows that are away from their
    /// defaults, so the simple view can say that something it hides is shaping the sound.
    pub fn hidden_changes(&self) -> Vec<&'static str> {
        fn changed<P: Param>(param: &P) -> bool {
            param.unmodulated_normalized_value() != param.default_normalized_value()
        }
        [
            ("Range", changed(&self.range)),
            ("Formant", changed(&self.formant)),
            ("Detune", changed(&self.detune)),
            ("Reference", changed(&self.reference)),
        ]
        .into_iter()
        .filter_map(|(name, changed)| changed.then_some(name))
        .collect()
    }

    /// The notes of the custom scale.
    pub fn custom_notes(&self) -> NoteSet {
        NoteSet(
            self.custom
                .iter()
                .enumerate()
                .fold(0, |set, (i, note)| set | (note.on.value() as u16) << i),
        )
    }

    /// The notes that are targets now.
    pub fn notes(&self) -> NoteSet {
        NoteSet::new(self.key.value(), self.scale.value(), self.custom_notes())
    }

    fn settings(&self) -> Settings {
        Settings {
            notes: self.notes(),
            amount: self.amount.value(),
            speed_ms: self.speed.value(),
            tolerance_cents: self.tolerance.value(),
            detune_cents: self.detune.value(),
            reference_hz: self.reference.value(),
        }
    }
}

impl Default for AutoPitch {
    fn default() -> Self {
        Self {
            params: Arc::new(AutoPitchParams::default()),
            editor_state: editor::default_state(),
            shared: Arc::new(Shared::default()),
            corrector: None,
            sample_rate: 48_000.0,
        }
    }
}

impl AutoPitch {
    fn publish_latency(&self, corrector: &Corrector) {
        self.shared
            .latency_seconds
            .store(corrector.latency() as f32 / self.sample_rate, Ordering::Relaxed);
    }
}

impl Plugin for AutoPitch {
    const NAME: &'static str = "Open Auto Pitch";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
    ];

    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = editor::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.editor_state.clone(), self.params.clone(), self.shared.clone())
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        let corrector = Corrector::new(self.sample_rate, self.params.range.value());
        // The only place the latency is reported (ADR 0017). It's the same for every range, so
        // no parameter changes it.
        context.set_latency_samples(corrector.latency() as u32);
        self.publish_latency(&corrector);
        self.corrector = Some(corrector);
        true
    }

    fn reset(&mut self) {
        if let Some(corrector) = self.corrector.as_mut() {
            corrector.reset();
        }
        self.shared.input_midi.store(f32::NAN, Ordering::Relaxed);
        self.shared.target.store(NO_NOTE, Ordering::Relaxed);
        self.shared.shift.store(0.0, Ordering::Relaxed);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.process_channels(buffer.as_slice());
        ProcessStatus::Normal
    }
}

impl AutoPitch {
    /// The whole of `process`, on the host's channels. The latency is never reported from here,
    /// only from `activate` (ADR 0017), and the output doesn't depend on how the host cuts its
    /// blocks (`host_tests`, ADR 0018).
    fn process_channels(&mut self, channels: &mut [&mut [f32]]) {
        let Some(mut corrector) = self.corrector.take() else {
            return;
        };
        let params = &*self.params;
        let range = params.range.value();
        if corrector.range() != range {
            corrector.set_range(range);
        }
        let settings = params.settings();
        let shared = &*self.shared;

        let frames = channels.iter().map(|c| c.len()).min().unwrap_or(0);
        let count = channels.len().min(MAX_CHANNELS);
        let mut input = [0.0; MAX_CHANNELS];
        let (mut wet, mut dry) = ([0.0; MAX_CHANNELS], [0.0; MAX_CHANNELS]);
        for i in 0..frames {
            for (c, x) in input[..count].iter_mut().enumerate() {
                *x = channels[c][i];
            }
            let formant = 2f32.powf(params.formant.smoothed.next() / 12.0);
            let mix = params.mix.smoothed.next();
            corrector.process(&input[..count], &settings, formant, &mut wet, &mut dry);
            for c in 0..count {
                channels[c][i] = dry[c] + (wet[c] - dry[c]) * mix;
            }

            if let Some(reading) = corrector.take_reading() {
                let heard = reading.input_midi.unwrap_or(f32::NAN);
                shared.input_midi.store(heard, Ordering::Relaxed);
                shared.target.store(reading.target.unwrap_or(NO_NOTE), Ordering::Relaxed);
                shared.shift.store(reading.shift, Ordering::Relaxed);
                let head = shared.graph_head.load(Ordering::Relaxed);
                shared.graph_in[head].store(heard, Ordering::Relaxed);
                shared.graph_out[head].store(heard + reading.shift, Ordering::Relaxed);
                shared.graph_head.store((head + 1) % GRAPH_LENGTH, Ordering::Relaxed);
            }
        }

        self.corrector = Some(corrector);
    }
}

impl ClapPlugin for AutoPitch {
    const CLAP_ID: &'static str = "com.hamelatoire.auto-pitch";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Corrects the pitch of a voice to the notes of a scale, from gentle to robotic");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::PitchCorrection,
        ClapFeature::Mono,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for AutoPitch {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireAPtch";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::PitchShift];
}

nice_export_clap!(AutoPitch);
nice_export_vst3!(AutoPitch);

#[cfg(test)]
mod tests {
    use super::*;

    /// Sets a parameter the way a host does.
    fn set_plain<P: Param>(param: &P, value: P::Plain) {
        // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
        unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(value)) };
    }

    #[test]
    fn simple_view_flags_hidden_controls_that_shape_the_sound() {
        let params = AutoPitchParams::default();
        assert!(params.hidden_changes().is_empty());
        // Controls the simple view shows don't count.
        set_plain(&params.tolerance, 10.0);
        set_plain(&params.speed, 60.0);
        assert!(params.hidden_changes().is_empty());
        set_plain(&params.formant, 2.0);
        set_plain(&params.reference, 442.0);
        assert_eq!(params.hidden_changes(), ["Formant", "Reference"]);
        set_plain(&params.range, Range::High);
        assert_eq!(params.hidden_changes(), ["Range", "Formant", "Reference"]);
    }

    #[test]
    fn the_view_is_saved_with_the_session() {
        let params = AutoPitchParams::default();
        params.advanced_view.store(true, Ordering::Relaxed);
        let saved = params.serialize_fields();
        let loaded = AutoPitchParams::default();
        assert!(!loaded.advanced_view.load(Ordering::Relaxed));
        loaded.deserialize_fields(&saved);
        assert!(loaded.advanced_view.load(Ordering::Relaxed));
    }
}
