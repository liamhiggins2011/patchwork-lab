//! Patchwork Lab as a plug-in instrument.
//!
//! The same engine, presets and window as the standalone app (the app's
//! source files are compiled in unchanged). The host sends MIDI and pulls
//! stereo audio; the whole sound is saved inside the DAW project.
//!
//! Built as CLAP only. nih-plug's own VST3 export is left out because it
//! depends on the GPL-3 `vst3-sys` crate; VST3 and AU are produced from this
//! CLAP by clap-wrapper (MIT) against the MIT-licensed VST3 SDK.

pub use nih_plug_egui::egui;

#[path = "../../src/airwindows.rs"]
mod airwindows;
#[path = "../../src/app.rs"]
#[allow(dead_code)]
mod app;
#[path = "../../src/dx7.rs"]
mod dx7;
#[path = "../../src/plaits.rs"]
mod plaits;
#[path = "../../src/presets.rs"]
#[allow(dead_code)]
mod presets;
#[path = "../../src/synth.rs"]
#[allow(dead_code)]
mod synth;

use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, EguiState};
use std::sync::{Arc, Mutex};
use synth::{SavedState, Synth};

/// The window's design size (the standalone app opens at this size too).
const WIDTH: u32 = 1320;
const HEIGHT: u32 = 820;

/// The sound, saved and restored by the host straight from the engine, so
/// there is no second copy to keep in step.
struct SoundState(Arc<Mutex<Synth>>);

impl<'a> PersistentField<'a, SavedState> for SoundState {
    fn set(&self, new_value: SavedState) {
        if let Ok(mut s) = self.0.lock() {
            s.load(&new_value);
        }
    }
    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&SavedState) -> R,
    {
        let st = self.0.lock().map(|s| s.save()).unwrap_or_default();
        f(&st)
    }
}

#[derive(Params)]
struct LabParams {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
    #[persist = "sound"]
    sound: SoundState,
}

struct PatchworkLab {
    params: Arc<LabParams>,
    synth: Arc<Mutex<Synth>>,
    /// Interleaved stereo scratch, sized in `initialize`.
    buf: Vec<f32>,
}

/// A new instance starts on the same sounds as the standalone app.
fn default_synth() -> Synth {
    let mut s = Synth::new(48000.0);
    let lib = presets::build_library();
    let first = lib.iter().position(|p| p.kind == "Pad").unwrap_or(0);
    let second = lib.iter().position(|p| p.kind == "Bass").unwrap_or(0);
    let mut st = s.save();
    for (i, idx) in [first, second].into_iter().enumerate() {
        st.parts[i].patch = lib[idx].patch;
        st.parts[i].preset = idx;
        st.parts[i].macros = [0.5; 4];
        st.parts[i].volume = 0.8;
        st.parts[i].lo = 0;
        st.parts[i].hi = 127;
        st.parts[i].enabled = i == 0;
    }
    st.master = 0.8;
    st.mode = 0;
    st.split = 60;
    s.load(&st);
    s
}

impl Default for PatchworkLab {
    fn default() -> Self {
        let synth = Arc::new(Mutex::new(default_synth()));
        PatchworkLab {
            params: Arc::new(LabParams { editor_state: EguiState::from_size(WIDTH, HEIGHT), sound: SoundState(synth.clone()) }),
            synth,
            buf: Vec::new(),
        }
    }
}

impl Plugin for PatchworkLab {
    const NAME: &'static str = "Patchwork Lab";
    const VENDOR: &'static str = "Patchwork Lab";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] =
        &[AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let synth = self.synth.clone();
        create_egui_editor(
            self.params.editor_state.clone(),
            None::<app::App>,
            |ctx, _| app::App::style(ctx),
            move |ctx, _setter, state| {
                // built on first draw: it adopts whatever sound the engine holds
                let app = state.get_or_insert_with(|| app::App::new(synth.clone(), "Plug-in · audio from your DAW".into(), false, None));
                app.draw(ctx);
            },
        )
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _ctx: &mut impl InitContext<Self>) -> bool {
        let mut s = self.synth.lock().unwrap();
        if (s.sample_rate() - config.sample_rate).abs() > 0.5 {
            *s = s.at_sample_rate(config.sample_rate);
        }
        self.buf = vec![0.0; config.max_buffer_size as usize * 2];
        true
    }

    fn reset(&mut self) {
        if let Ok(mut s) = self.synth.lock() {
            s.all_notes_off();
        }
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let frames = buffer.samples();
        if self.buf.len() < frames * 2 {
            // hosts should not exceed max_buffer_size; stay safe if one does
            self.buf.resize(frames * 2, 0.0);
        }
        let Ok(mut s) = self.synth.lock() else {
            for ch in buffer.as_slice() {
                ch.fill(0.0);
            }
            return ProcessStatus::Normal;
        };
        let mut pos = 0usize;
        let mut next = context.next_event();
        while pos < frames {
            // render up to the next event, then apply every event due at that sample
            let until = match &next {
                Some(e) => (e.timing() as usize).clamp(pos, frames),
                None => frames,
            };
            if until > pos {
                s.render(&mut self.buf[pos * 2..until * 2], 2);
                pos = until;
            }
            while let Some(e) = next.as_ref().filter(|e| (e.timing() as usize) <= pos) {
                match *e {
                    NoteEvent::NoteOn { note, velocity, .. } => {
                        if velocity > 0.0 {
                            s.note_on(note, velocity);
                        } else {
                            s.note_off(note);
                        }
                    }
                    NoteEvent::NoteOff { note, .. } => s.note_off(note),
                    NoteEvent::MidiPitchBend { value, .. } => s.bend = (value * 2.0 - 1.0).clamp(-1.0, 1.0),
                    NoteEvent::MidiCC { cc: 1, value, .. } => s.modwheel = value.clamp(0.0, 1.0),
                    NoteEvent::MidiCC { cc: 120 | 123, .. } => s.all_notes_off(),
                    _ => {}
                }
                next = context.next_event();
            }
            if next.is_none() && pos < frames {
                s.render(&mut self.buf[pos * 2..frames * 2], 2);
                pos = frames;
            }
        }
        drop(s);
        let out = buffer.as_slice();
        for i in 0..frames {
            out[0][i] = self.buf[i * 2];
            out[1][i] = self.buf[i * 2 + 1];
        }
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for PatchworkLab {
    const CLAP_ID: &'static str = "com.hirephaze.patchwork-lab";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Multi-engine synth with 420 presets: analog, FM, physical models, organ, piano, drums");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

nih_export_clap!(PatchworkLab);
