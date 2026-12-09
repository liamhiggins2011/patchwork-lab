//! Polyphonic multi-engine synthesizer.
//! Engines: analog subtractive (unison, 12/24 dB filter with drive), FM, tonewheel
//! organ, tine electric piano, additive acoustic piano, formant choir and a drum kit.
//! Two parts (split / layer) feed a shared stereo chorus, ping-pong delay and reverb,
//! then a DC blocker and a soft limiter.

use std::f32::consts::{PI, TAU};

use fundsp::audionode::AudioNode;
use fundsp::audiounit::AudioUnit;
use fundsp::moog::Moog;
use fundsp::typenum::U1;

use crate::airwindows::TapeChannel;
use crate::dx7;
use crate::plaits;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum EngineKind {
    Analog,
    Fm,
    Organ,
    EPiano,
    Strings,
    Piano,
    Vocal,
    Drums,
    /// Plaits modal resonator (mallets, bars, bells)
    Modal,
    /// Plaits Karplus-Strong string (plucked strings)
    Pluck,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Patch {
    pub engine: EngineKind,
    pub saw: f32,
    pub square: f32,
    pub sub: f32,
    pub noise: f32,
    pub detune: f32, // cents
    pub unison: u8,  // 1..=4 oscillator pairs
    pub spread: f32, // stereo width 0..1
    pub drive: f32,  // 0..1 filter drive
    pub poles4: bool,
    pub cutoff: f32,
    pub reso: f32,
    pub env_amt: f32,
    pub keytrack: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub f_attack: f32,
    pub f_decay: f32,
    pub f_sustain: f32,
    pub f_release: f32,
    pub lfo_rate: f32,
    pub lfo_pitch: f32,
    pub lfo_cutoff: f32,
    pub lfo_amp: f32,
    pub fm_ratio: f32,
    pub fm_index: f32,
    pub fm_decay: f32,
    pub drawbars: [f32; 9],
    pub formant: f32, // vowel 0..1 (a e i o u)
    pub chorus: f32,
    pub delay: f32,
    pub delay_time: f32,
    pub reverb: f32,
    pub mono: bool,
    pub glide: f32,
    pub volume: f32,
    pub arp: u8,       // 0 off, 1 up, 2 up/down, 3 random
    pub arp_rate: f32, // steps per second
    pub arp_oct: u8,   // octaves spanned (1..=3)
    pub arp_gate: f32, // 0..1 of a step
    /// Modal: inharmonic (0) .. harmonic (~0.3) .. stretched/bell (1).
    /// Pluck: bridge buzz (< 0.24) .. plain (0.25) .. stiff/dispersive (> 0.26).
    pub structure: f32,
    /// Modal / Pluck ring time, 0..1
    pub damping: f32,
    /// FM voicing for the six-operator engine: 0 general, 1 electric piano
    /// (adds a fast-decaying high "tine" stack), 2 bells
    pub fm_voicing: u8,
}

impl Default for Patch {
    fn default() -> Self {
        Patch {
            engine: EngineKind::Analog,
            saw: 0.8,
            square: 0.3,
            sub: 0.0,
            noise: 0.0,
            detune: 6.0,
            unison: 1,
            spread: 0.5,
            drive: 0.2,
            poles4: true,
            cutoff: 0.6,
            reso: 0.2,
            env_amt: 0.3,
            keytrack: 0.5,
            attack: 0.005,
            decay: 0.4,
            sustain: 0.7,
            release: 0.3,
            f_attack: 0.005,
            f_decay: 0.4,
            f_sustain: 0.3,
            f_release: 0.3,
            lfo_rate: 4.0,
            lfo_pitch: 0.0,
            lfo_cutoff: 0.0,
            lfo_amp: 0.0,
            fm_ratio: 1.0,
            fm_index: 1.0,
            fm_decay: 1.0,
            drawbars: [0.8, 0.8, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            formant: 0.0,
            chorus: 0.2,
            delay: 0.0,
            delay_time: 0.35,
            reverb: 0.2,
            mono: false,
            glide: 0.0,
            volume: 0.8,
            arp: 0,
            arp_rate: 8.0,
            arp_oct: 1,
            arp_gate: 0.6,
            structure: 0.3,
            damping: 0.6,
            fm_voicing: 0,
        }
    }
}

/// Macro knobs: brightness, timbre, time, movement (0..1, 0.5 = as designed).
pub fn apply_macros(p: &Patch, m: [f32; 4]) -> Patch {
    let mut e = *p;
    let (b, t, ti, mv) = (m[0] - 0.5, m[1] - 0.5, m[2] - 0.5, m[3] - 0.5);
    e.cutoff = (p.cutoff + b * 0.7).clamp(0.0, 1.0);
    e.fm_index = (p.fm_index * (1.0 + b * 1.4 + t * 1.2)).max(0.0);
    for (i, d) in e.drawbars.iter_mut().enumerate() {
        if i >= 4 {
            *d = (*d + b * 0.8).clamp(0.0, 1.0);
        }
    }
    e.reso = (p.reso + t * 0.5).clamp(0.0, 0.97);
    e.detune = (p.detune * (1.0 + t * 1.6)).max(0.0);
    e.formant = (p.formant + t).clamp(0.0, 1.0);
    e.drive = (p.drive + t * 0.6).clamp(0.0, 1.0);
    let mix = t * 0.8;
    e.saw = (p.saw - mix).clamp(0.0, 1.0);
    e.square = (p.square + mix).clamp(0.0, 1.0);
    let tm = 6f32.powf(ti * 2.0);
    e.attack = (p.attack * tm).clamp(0.001, 8.0);
    e.release = (p.release * tm).clamp(0.01, 10.0);
    e.decay = (p.decay * tm).clamp(0.01, 10.0);
    e.f_attack = (p.f_attack * tm).clamp(0.001, 8.0);
    e.f_decay = (p.f_decay * tm).clamp(0.01, 10.0);
    e.fm_decay = (p.fm_decay * tm).clamp(0.02, 10.0);
    let mm = (1.0 + mv * 2.0).max(0.0);
    e.lfo_pitch = p.lfo_pitch * mm;
    e.lfo_cutoff = (p.lfo_cutoff * mm + (mv.max(0.0)) * 0.4).min(1.5);
    e.lfo_amp = (p.lfo_amp * mm).min(1.0);
    e.chorus = (p.chorus + mv * 0.5).clamp(0.0, 1.0);
    e.spread = (p.spread + mv * 0.4).clamp(0.0, 1.0);
    e
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
struct Env {
    stage: Stage,
    level: f32,
}

impl Env {
    fn new() -> Self {
        Env { stage: Stage::Idle, level: 0.0 }
    }
    fn trigger(&mut self) {
        self.stage = Stage::Attack;
    }
    fn release(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }
    fn next(&mut self, a: f32, d: f32, s: f32, r: f32, sr: f32) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                // analog-style curved attack: aims past 1.0 like a charging capacitor
                let c = 1.0 - (-1.2 / (a.max(0.0005) * sr)).exp();
                self.level += (1.35 - self.level) * c;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let c = 1.0 - (-4.6 / (d.max(0.002) * sr)).exp();
                self.level += (s - self.level) * c;
                if (self.level - s).abs() < 1e-4 {
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = s,
            Stage::Release => {
                let c = (-4.6 / (r.max(0.003) * sr)).exp();
                self.level *= c;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

/// Zero-delay-feedback state variable filter (one 12 dB stage).
#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}
impl Svf {
    #[inline]
    fn coefs(fc: f32, q_k: f32, sr: f32) -> (f32, f32, f32, f32) {
        let g = (PI * fc / sr).tan();
        let a1 = 1.0 / (1.0 + g * (g + q_k));
        let a2 = g * a1;
        let a3 = g * a2;
        (a1, a2, a3, q_k)
    }
    /// returns (low, band)
    #[inline]
    fn tick(&mut self, x: f32, c: (f32, f32, f32, f32)) -> (f32, f32) {
        let (a1, a2, a3, _) = c;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1)
    }
}

const MAXP: usize = 12;

/// Output trim for the six-operator FM engine (level-matched to the old one).
const FM_GAIN: f32 = 1.0;

/// DX level steps (0.75 dB each) below full for an amplitude 0..1.
fn dx_level(amp: f32) -> i32 {
    if amp <= 0.001 {
        return 0;
    }
    (99.0 + 20.0 * amp.log10() / 0.75).round().clamp(0.0, 99.0) as i32
}

/// Build a six-operator voice from Patchwork's FM parameters, using DX7
/// algorithm 5 (three two-operator stacks: 2->1, 4->3, 6->5).
fn fm_spec(p: &Patch) -> dx7::VoiceSpec {
    use dx7::{level_for_index, rate_for_time, OpSpec};
    let sus = dx_level(p.sustain);
    let carrier_env = |lvl_scale: f32| -> ([i32; 4], [i32; 4]) {
        let l2 = (sus as f32 * lvl_scale) as i32;
        let r1 = rate_for_time(p.attack, 99.0, true);
        let r2 = rate_for_time(p.decay, (99 - l2) as f32, false);
        let r4 = rate_for_time(p.release * 1.3, l2.max(40) as f32, false);
        ([r1, r2, r2, r4], [99, l2, l2, 0])
    };
    // modulators fall to -12 dB (as the old two-operator engine did) over fm_decay
    let mod_env = |decay: f32, floor: i32| -> ([i32; 4], [i32; 4]) {
        let r1 = rate_for_time(p.attack.min(0.01), 99.0, true);
        let r2 = rate_for_time(decay, (99 - floor) as f32, false);
        let r4 = rate_for_time(p.release * 1.3, floor as f32, false);
        ([r1, r2, r2, r4], [99, floor, floor, 0])
    };
    let (cr, cl) = carrier_env(1.0);
    let car = |ratio: f32, cents: f32, level: i32, vel: i32| OpSpec { ratio, cents, level, rates: cr, levels: cl, vel_sens: vel, rate_scale: 2 };
    let modop = |ratio: f32, index: f32, decay: f32, floor: i32, vel: i32| {
        let (r, l) = mod_env(decay, floor);
        OpSpec { ratio, cents: 0.0, level: level_for_index(index), rates: r, levels: l, vel_sens: vel, rate_scale: 2 }
    };
    let idx = p.fm_index.max(0.0);
    let silent = OpSpec { ratio: 1.0, level: 0, rates: [99, 99, 99, 99], levels: [0, 0, 0, 0], ..OpSpec::default() };
    let ops = match p.fm_voicing {
        // electric piano: body stack, detuned second stack, and a high
        // fast-decaying "tine" (ratio 14 modulator) for the attack chime
        1 => [
            car(1.0, 0.0, 99, 2),
            modop(p.fm_ratio, idx, p.fm_decay, 83, 6),
            car(1.0, 3.0, 90, 2),
            modop(1.0, idx * 0.6, p.fm_decay * 0.8, 80, 5),
            car(1.0, -2.0, 82, 3),
            modop(14.0, 3.5, 0.12, 0, 7),
        ],
        // bells: inharmonic modulators with long decays, slightly detuned pair
        2 => [
            car(1.0, 0.0, 99, 2),
            modop(p.fm_ratio, idx, p.fm_decay, 75, 3),
            car(1.0, 7.0, 92, 2),
            modop(p.fm_ratio * 1.002, idx * 0.8, p.fm_decay * 1.4, 70, 3),
            car(2.0, 0.0, 80, 2),
            modop(p.fm_ratio, idx * 0.5, p.fm_decay * 0.6, 60, 2),
        ],
        // general: two stacks as in the old engine (+5 cents on the second)
        _ => [
            car(1.0, 0.0, 99, 2),
            modop(p.fm_ratio, idx, p.fm_decay, 83, 3),
            car(1.0, 5.2, 89, 2),
            modop(p.fm_ratio, idx * 0.9, p.fm_decay, 83, 3),
            silent,
            silent,
        ],
    };
    dx7::VoiceSpec { algorithm: 4, feedback: 0, ops }
}

/// Wet trims for the fundsp chorus and reverb, measured to match the wet
/// level of the effects they replaced.
/// Ladder calibration: resonance range, cutoff scale and level so the
/// 24 dB mode sits at the same loudness and brightness as the 12 dB mode.
const LADDER_Q: f32 = 0.8;
const LADDER_FC: f32 = 1.0;
const LADDER_GAIN: f32 = 0.82;
const LADDER_COMP: f32 = 3.0;
const CHORUS_GAIN: f32 = 2.95;
const REVERB_GAIN: f32 = 80.0;

#[derive(Clone)]
struct Voice {
    note: u8,
    vel: f32,
    freq: f32,
    target_freq: f32,
    ph: [f32; MAXP],
    dph: [f32; MAXP],
    pl: [f32; MAXP],
    pc: [f32; MAXP],
    amp: Env,
    fenv: Env,
    mod_env: f32,
    f1: Svf,
    f1r: Svf,
    /// 24 dB ladder filters (fundsp's Moog model), left and right
    ladder: [Moog<f32, U1>; 2],
    form: [Svf; 3],
    // Plaits models
    kick: plaits::AnalogBassDrum,
    snare: plaits::AnalogSnareDrum,
    hat: plaits::HiHat,
    clap: plaits::Clap,
    cowbell: plaits::Cowbell,
    modal: plaits::ModalVoice,
    string: plaits::StringVoice,
    prng: plaits::Rng,
    dx: dx7::Dx7Voice,
    drift: f32,
    drift_ph: f32,
    pan: f32,
    age: u64,
    held: bool,
    t: f32,
}

impl Voice {
    fn new() -> Self {
        Voice { string: plaits::StringVoice::with_buffer(), ..Voice::blank() }
    }
    fn blank() -> Self {
        Voice {
            note: 0,
            vel: 0.0,
            freq: 440.0,
            target_freq: 440.0,
            ph: [0.0; MAXP],
            dph: [0.0; MAXP],
            pl: [0.0; MAXP],
            pc: [1.0; MAXP],
            amp: Env::new(),
            fenv: Env::new(),
            mod_env: 0.0,
            f1: Svf::default(),
            f1r: Svf::default(),
            ladder: [Moog::new(1000.0, 0.0), Moog::new(1000.0, 0.0)],
            form: [Svf::default(); 3],
            kick: Default::default(),
            snare: Default::default(),
            hat: Default::default(),
            clap: Default::default(),
            cowbell: Default::default(),
            modal: Default::default(),
            string: plaits::StringVoice::default(),
            prng: plaits::Rng::new(0x9e3779b9),
            dx: dx7::Dx7Voice::default(),
            drift: 0.0,
            drift_ph: 0.0,
            pan: 0.0,
            age: 0,
            held: false,
            t: 0.0,
        }
    }
    fn active(&self) -> bool {
        self.amp.stage != Stage::Idle
    }
    /// Fresh state for a new note without reallocating (safe on the audio
    /// thread): keeps the string's delay buffer and the ladders' sample rate.
    fn reset_for_note(&mut self) {
        let line = std::mem::take(&mut self.string.line);
        let mut ladder = self.ladder.clone();
        let seed = self.prng;
        *self = Voice { string: plaits::StringVoice::default(), ..Voice::blank() };
        for l in ladder.iter_mut() {
            l.reset();
        }
        self.ladder = ladder;
        self.string.line = line;
        self.prng = seed;
    }
}

#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

#[inline]
fn saw(ph: f32, dt: f32) -> f32 {
    2.0 * ph - 1.0 - poly_blep(ph, dt)
}

#[inline]
fn soft(x: f32) -> f32 {
    // smooth saturation, unity gain near zero
    x.tanh()
}

fn midi_hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

const DRAWBAR_RATIOS: [f32; 9] = [0.5, 1.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];
// formant centres (Hz) for a e i o u
const VOWELS: [[f32; 3]; 5] = [
    [800.0, 1150.0, 2900.0],
    [400.0, 1600.0, 2700.0],
    [350.0, 1900.0, 2800.0],
    [450.0, 800.0, 2830.0],
    [325.0, 700.0, 2530.0],
];

pub struct Part {
    pub base: Patch,
    pub macros: [f32; 4],
    pub eff: Patch,
    pub enabled: bool,
    pub volume: f32,
    pub lo: u8,
    pub hi: u8,
    pub transpose: i8,
    /// Library index of the preset shown for this part (for the window only).
    pub preset: usize,
    voices: Vec<Voice>,
    lfo_phase: f32,
    mono_stack: Vec<u8>,
    arp_held: Vec<(u8, f32)>,
    arp_pos: i32,
    arp_dir: i32,
    arp_timer: f32,
    arp_sounding: Option<u8>,
}

impl Part {
    fn new(enabled: bool) -> Self {
        let base = Patch::default();
        Part {
            base,
            macros: [0.5; 4],
            eff: base,
            enabled,
            volume: 0.8,
            lo: 0,
            hi: 127,
            transpose: 0,
            preset: 0,
            voices: vec![Voice::new(); 16],
            lfo_phase: 0.0,
            mono_stack: Vec::new(),
            arp_held: Vec::new(),
            arp_pos: -1,
            arp_dir: 1,
            arp_timer: 0.0,
            arp_sounding: None,
        }
    }
}

pub struct Synth {
    sr: f32,
    pub parts: [Part; 2],
    pub bend: f32,
    pub modwheel: f32,
    pub master: f32,
    clock: u64,
    noise: u32,
    /// fundsp stereo chorus (one unit per side, different seeds)
    chorus: [Box<dyn AudioUnit>; 2],
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_pos: usize,
    delay_lp: [f32; 2],
    pre: Vec<f32>,
    pre_pos: usize,
    rv_hp: f32,
    /// fundsp 32-line feedback-delay-network reverb
    verb: Box<dyn AudioUnit>,
    dc: [f32; 4],
    /// Airwindows Tape on the master bus (left, right)
    tape: [TapeChannel; 2],
    lim: f32,
    pub scope: Vec<f32>,
    pub scope_pos: usize,
    pub level: f32,
    /// Keyboard mode chosen in the window: 0 single, 1 split, 2 layer.
    pub mode: u8,
    /// Split point (first note of the upper part) for split mode.
    pub split: u8,
    /// Set once anything has configured the parts (the window or a saved state).
    pub configured: bool,
    /// Bumped by `load`, so an open window knows to re-read the state.
    pub generation: u32,
}

/// Everything needed to bring a sound back, e.g. inside a DAW project.
/// (Used by the plug-in; the standalone app keeps no saved state yet.)
#[allow(dead_code)]
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SavedState {
    pub version: u32,
    pub parts: Vec<SavedPart>,
    pub master: f32,
    pub mode: u8,
    pub split: u8,
}

#[allow(dead_code)]
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SavedPart {
    pub patch: Patch,
    pub macros: [f32; 4],
    pub enabled: bool,
    pub volume: f32,
    pub lo: u8,
    pub hi: u8,
    pub transpose: i8,
    pub preset: usize,
}

impl Default for SavedPart {
    fn default() -> Self {
        SavedPart { patch: Patch::default(), macros: [0.5; 4], enabled: false, volume: 0.8, lo: 0, hi: 127, transpose: 0, preset: 0 }
    }
}

impl Synth {
    pub fn new(sr: f32) -> Self {
        let unit = |mut u: Box<dyn AudioUnit>| {
            u.set_sample_rate(sr as f64);
            u.allocate();
            u
        };
        let mut parts = [Part::new(true), Part::new(false)];
        for v in parts.iter_mut().flat_map(|p| p.voices.iter_mut()) {
            for lad in v.ladder.iter_mut() {
                lad.set_sample_rate(sr as f64);
            }
        }
        Synth {
            sr,
            parts,
            bend: 0.0,
            modwheel: 0.0,
            master: 0.8,
            clock: 0,
            noise: 12345,
            chorus: [
                unit(Box::new(fundsp::prelude32::chorus(11, 0.006, 0.004, 0.25))),
                unit(Box::new(fundsp::prelude32::chorus(29, 0.0065, 0.004, 0.27))),
            ],
            delay_l: vec![0.0; (sr * 2.0) as usize],
            delay_r: vec![0.0; (sr * 2.0) as usize],
            delay_pos: 0,
            delay_lp: [0.0; 2],
            pre: vec![0.0; (sr * 0.025) as usize + 1],
            pre_pos: 0,
            rv_hp: 0.0,
            verb: unit(Box::new(fundsp::prelude32::reverb_stereo(18.0, 1.0, 0.55))),
            dc: [0.0; 4],
            tape: [TapeChannel::new(sr), TapeChannel::new(sr)],
            lim: 1.0,
            scope: vec![0.0; 1024],
            scope_pos: 0,
            level: 0.0,
            mode: 0,
            split: 60,
            configured: false,
            generation: 0,
        }
    }

    #[allow(dead_code)]
    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    #[allow(dead_code)]
    pub fn save(&self) -> SavedState {
        SavedState {
            version: 1,
            parts: self
                .parts
                .iter()
                .map(|p| SavedPart { patch: p.base, macros: p.macros, enabled: p.enabled, volume: p.volume, lo: p.lo, hi: p.hi, transpose: p.transpose, preset: p.preset })
                .collect(),
            master: self.master,
            mode: self.mode,
            split: self.split,
        }
    }

    /// Restore a saved sound. Stops any playing notes.
    #[allow(dead_code)]
    pub fn load(&mut self, st: &SavedState) {
        self.all_notes_off();
        for (i, sp) in st.parts.iter().take(2).enumerate() {
            self.set_patch(i, sp.patch);
            self.set_macros(i, sp.macros);
            let pt = &mut self.parts[i];
            pt.enabled = sp.enabled;
            pt.volume = sp.volume.clamp(0.0, 2.0);
            pt.lo = sp.lo.min(127);
            pt.hi = sp.hi.min(127);
            pt.transpose = sp.transpose.clamp(-48, 48);
            pt.preset = sp.preset;
        }
        self.master = st.master.clamp(0.0, 2.0);
        self.mode = st.mode.min(2);
        self.split = st.split.clamp(1, 127);
        self.configured = true;
        self.generation = self.generation.wrapping_add(1);
    }

    /// A fresh engine at another sample rate with the same sound.
    #[allow(dead_code)]
    pub fn at_sample_rate(&self, sr: f32) -> Synth {
        let mut s = Synth::new(sr);
        s.load(&self.save());
        s.configured = self.configured;
        s.generation = self.generation;
        s
    }

    pub fn set_patch(&mut self, part: usize, p: Patch) {
        let pt = &mut self.parts[part];
        pt.base = p;
        pt.eff = apply_macros(&p, pt.macros);
    }
    pub fn set_macros(&mut self, part: usize, m: [f32; 4]) {
        let pt = &mut self.parts[part];
        pt.macros = m;
        pt.eff = apply_macros(&pt.base, m);
    }

    pub fn all_notes_off(&mut self) {
        for pt in self.parts.iter_mut() {
            pt.mono_stack.clear();
            pt.arp_held.clear();
            pt.arp_sounding = None;
            for v in pt.voices.iter_mut() {
                v.held = false;
                v.amp.release();
                v.dx.key_up();
                v.fenv.release();
            }
        }
    }

    fn rand(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        (self.noise as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Per-note setup that depends on the engine (piano partials, drum voices).
    fn prepare(v: &mut Voice, p: &Patch, sr: f32, rnd: [f32; 3]) {
        v.drift = rnd[0] * 3.0; // cents
        v.drift_ph = rnd[1].abs();
        v.pan = rnd[2] * p.spread * 0.6;
        v.t = 0.0;
        v.prng = plaits::Rng::new(((rnd[0].abs() * 1.0e9) as u32) ^ ((v.note as u32) << 24) ^ 0x2545f491);
        let f0 = v.target_freq / sr;
        match p.engine {
            EngineKind::Fm => {
                let spec = fm_spec(p);
                let midi = (69.0 + 12.0 * (v.target_freq / 440.0).log2()).round() as i32;
                v.dx.init(&spec, midi, (v.vel * 127.0) as i32, sr);
            }
            EngineKind::Modal => {
                v.modal.trigger(v.vel, f0.min(0.24), p.structure, p.cutoff, p.damping);
            }
            EngineKind::Pluck => {
                v.string.trigger(sr, v.vel, f0.min(0.24), p.cutoff, p.damping, p.structure);
            }
            EngineKind::Drums => {
                // Plaits analog models for kick, snare, toms and hats; the
                // rest of the kit keeps the original synthesis in drum().
                let ds = (p.decay / 0.3).clamp(0.3, 3.0);
                let dk = (0.5 + 0.18 * ds.ln()).clamp(0.1, 0.95);
                let oct = (v.note as f32 / 12.0 - 4.0) * 0.08;
                let acc = v.vel;
                match v.note % 12 {
                    0 => v.kick.trigger(sr, acc, 46.0 * (1.0 + oct) / sr, 0.32, dk, 0.55, 0.25),
                    2 => v.snare.trigger(sr, acc, 195.0 * (1.0 + oct) / sr, 0.55, dk, 0.62),
                    4 | 5 | 7 => {
                        let base = match v.note % 12 { 4 => 92.0, 5 => 128.0, _ => 172.0 };
                        v.kick.trigger(sr, acc, base * (1.0 + oct) / sr, 0.55, (dk + 0.1).min(0.95), 0.35, 0.1);
                    }
                    6 => v.hat.trigger(sr, acc, 165.0 / sr, 0.85, 0.22 * dk.sqrt(), 0.25, false),
                    // open hat: the ring-modulated model with its two-stage decay
                    10 => v.hat.trigger(sr, acc, 165.0 / sr, 0.8, (0.6 + 0.2 * dk).min(0.9), 0.3, true),
                    // rimshot: the snare's tuned shell, high and short, no noise
                    1 => v.snare.trigger(sr, acc, 850.0 / sr, 0.0, 0.05, 0.0),
                    3 => v.clap.trigger(sr, ds),
                    8 => v.cowbell.trigger(sr, ds),
                    // cymbals: the ring-modulated metal model, lower and longer
                    9 => v.hat.trigger(sr, acc, 90.0 / sr, 0.92, (0.88 + 0.08 * dk).min(0.97), 0.5, true),
                    11 => v.hat.trigger(sr, acc, 140.0 / sr, 0.75, (0.8 + 0.1 * dk).min(0.95), 0.2, true),
                    _ => {}
                }
            }
            EngineKind::Piano => {
                // inharmonic partials with per-partial decay; brighter when played harder
                let f = v.target_freq;
                let b = 0.00035 * (f / 261.6).powf(0.5);
                let bright = 0.6 + 0.9 * v.vel;
                for k in 0..MAXP {
                    let n = (k + 1) as f32;
                    let pf = f * n * (1.0 + b * n * n).sqrt();
                    v.dph[k] = pf;
                    let a = if pf < sr * 0.45 { 1.0 / n.powf(1.6 - bright * 0.5) } else { 0.0 };
                    v.pl[k] = a;
                    let base_t = (6.0 * (261.6 / f).powf(0.55)).clamp(0.8, 14.0) * p.decay / 3.0;
                    let tk = base_t / (1.0 + 0.35 * n * n * (f / 1000.0).max(0.2));
                    v.pc[k] = (-1.0 / (tk.max(0.02) * sr)).exp();
                    v.ph[k] = rnd[0].abs() * n % 1.0;
                }
            }
            _ => {}
        }
    }

    pub fn note_on(&mut self, note: u8, vel: f32) {
        for pi in 0..2 {
            let pt = &self.parts[pi];
            if !pt.enabled || note < pt.lo || note > pt.hi {
                continue;
            }
            if pt.eff.arp > 0 {
                let pt = &mut self.parts[pi];
                if pt.arp_held.is_empty() {
                    pt.arp_timer = 0.0; // start right away
                    pt.arp_pos = -1;
                    pt.arp_dir = 1;
                }
                pt.arp_held.retain(|x| x.0 != note);
                pt.arp_held.push((note, vel));
                pt.arp_held.sort_by_key(|x| x.0);
                continue;
            }
            self.trigger(pi, note, vel);
        }
    }

    pub fn note_off(&mut self, note: u8) {
        for pi in 0..2 {
            if self.parts[pi].eff.arp > 0 {
                self.parts[pi].arp_held.retain(|x| x.0 != note);
                if self.parts[pi].arp_held.is_empty() {
                    if let Some(n) = self.parts[pi].arp_sounding.take() {
                        self.release(pi, n);
                    }
                }
                continue;
            }
            self.release(pi, note);
        }
    }

    fn arp_tick(&mut self, pi: usize) {
        let pt = &mut self.parts[pi];
        let p = pt.eff;
        if p.arp == 0 || pt.arp_held.is_empty() {
            return;
        }
        let step = 1.0 / p.arp_rate.max(0.5);
        pt.arp_timer -= 1.0 / self.sr;
        let gate_at = step * (1.0 - p.arp_gate.clamp(0.05, 1.0));
        if pt.arp_timer <= gate_at {
            if let Some(n) = pt.arp_sounding.take() {
                self.release(pi, n);
            }
        }
        let pt = &mut self.parts[pi];
        if pt.arp_timer > 0.0 {
            return;
        }
        pt.arp_timer += step;
        // build the note sequence across octaves
        let octs = p.arp_oct.clamp(1, 3) as i32;
        let mut seq: Vec<(u8, f32)> = Vec::new();
        for o in 0..octs {
            for &(n, v) in pt.arp_held.iter() {
                let nn = n as i32 + o * 12;
                if nn <= 127 {
                    seq.push((nn as u8, v));
                }
            }
        }
        let len = seq.len() as i32;
        let idx = match p.arp {
            1 => (pt.arp_pos + 1).rem_euclid(len),
            2 => {
                if len == 1 {
                    0
                } else {
                    let mut n = pt.arp_pos + pt.arp_dir;
                    if n >= len { pt.arp_dir = -1; n = len - 2; }
                    if n < 0 { pt.arp_dir = 1; n = 1.min(len - 1); }
                    n
                }
            }
            _ => {
                let r = (self.noise >> 8) as i32;
                r.rem_euclid(len)
            }
        };
        let pt = &mut self.parts[pi];
        pt.arp_pos = idx;
        let (n, v) = seq[idx as usize];
        if let Some(old) = pt.arp_sounding.take() {
            self.release(pi, old);
        }
        self.trigger(pi, n, v);
        self.parts[pi].arp_sounding = Some(n);
    }

    fn trigger(&mut self, pi: usize, note: u8, vel: f32) {
        self.clock += 1;
        let clock = self.clock;
        let sr = self.sr;
        let rnd = [self.rand(), self.rand(), self.rand()];
        let pt = &mut self.parts[pi];
        let n = (note as i32 + pt.transpose as i32 * 12).clamp(0, 127) as f32;
        let f = midi_hz(n);
        let p = pt.eff;
        if p.mono && p.engine != EngineKind::Drums {
            pt.mono_stack.retain(|&x| x != note);
            pt.mono_stack.push(note);
            let v = &mut pt.voices[0];
            let legato = v.active() && v.held;
            v.note = note;
            v.vel = vel;
            v.target_freq = f;
            if !v.active() || p.glide <= 0.0 {
                v.freq = f;
            }
            if !legato {
                v.amp.trigger();
                v.fenv.trigger();
                v.mod_env = 1.0;
                Self::prepare(v, &p, sr, rnd);
            }
            v.held = true;
            v.age = clock;
            return;
        }
        let idx = pt
            .voices
            .iter()
            .position(|v| !v.active())
            .or_else(|| pt.voices.iter().enumerate().filter(|(_, v)| !v.held).min_by_key(|(_, v)| v.age).map(|(i, _)| i))
            .unwrap_or_else(|| pt.voices.iter().enumerate().min_by_key(|(_, v)| v.age).map(|(i, _)| i).unwrap());
        let v = &mut pt.voices[idx];
        v.reset_for_note();
        v.note = note;
        v.vel = vel;
        v.freq = f;
        v.target_freq = f;
        v.held = true;
        v.age = clock;
        v.mod_env = 1.0;
        v.amp.trigger();
        v.fenv.trigger();
        Self::prepare(v, &p, sr, rnd);
    }

    fn release(&mut self, pi: usize, note: u8) {
        let pt = &mut self.parts[pi];
        if pt.eff.mono && pt.eff.engine != EngineKind::Drums {
            pt.mono_stack.retain(|&x| x != note);
            let v = &mut pt.voices[0];
            if let Some(&last) = pt.mono_stack.last() {
                if v.note == note {
                    let n = (last as i32 + pt.transpose as i32 * 12).clamp(0, 127) as f32;
                    v.note = last;
                    v.target_freq = midi_hz(n);
                    if pt.eff.glide <= 0.0 {
                        v.freq = v.target_freq;
                    }
                }
            } else if v.note == note {
                v.held = false;
                v.amp.release();
                v.dx.key_up();
                v.fenv.release();
            }
            return;
        }
        for v in pt.voices.iter_mut() {
            if v.held && v.note == note {
                v.held = false;
                if pt.eff.engine != EngineKind::Drums {
                    v.amp.release();
                v.dx.key_up();
                    v.fenv.release();
                }
            }
        }
    }

    pub fn active_voices(&self) -> usize {
        self.parts.iter().map(|p| p.voices.iter().filter(|v| v.active()).count()).sum()
    }

    /// Render interleaved audio (stereo in the first two channels).
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let sr = self.sr;
        let bend = 2f32.powf(self.bend * 2.0 / 12.0);
        let mw = self.modwheel;
        let mut peak = 0.0f32;
        for frame in out.chunks_mut(channels.max(1)) {
            let mut dry = [0.0f32; 2];
            let mut ch_send = [0.0f32; 2];
            let mut dl_send = 0.0;
            let mut rv_send = 0.0;
            let mut dtime = 0.35;
            let noise = self.rand();
            let noise2 = self.rand();
            self.arp_tick(0);
            self.arp_tick(1);
            for pi in 0..2 {
                if !self.parts[pi].enabled && self.parts[pi].voices.iter().all(|v| !v.active()) {
                    continue;
                }
                let pt = &mut self.parts[pi];
                let p = pt.eff;
                pt.lfo_phase = (pt.lfo_phase + p.lfo_rate / sr) % 1.0;
                let lfo = (pt.lfo_phase * TAU).sin();
                let vib = 2f32.powf((lfo * (p.lfo_pitch + mw * 0.5)) / 12.0);
                let mut sum = [0.0f32; 2];
                for v in pt.voices.iter_mut() {
                    if !v.active() {
                        continue;
                    }
                    v.t += 1.0 / sr;
                    if p.glide > 0.0 {
                        let c = 1.0 - (-1.0 / (p.glide * sr)).exp();
                        v.freq += (v.target_freq - v.freq) * c;
                    } else {
                        v.freq = v.target_freq;
                    }
                    // slow analog drift
                    v.drift_ph = (v.drift_ph + 0.13 / sr) % 1.0;
                    let drift = 2f32.powf((v.drift + (v.drift_ph * TAU).sin() * 1.5) / 1200.0);
                    let f = v.freq * bend * vib * drift;
                    let a = if p.engine == EngineKind::Fm {
                        // the FM operators carry their own envelopes; the amp
                        // envelope only gates the note and ends the voice
                        v.amp.next(0.0005, 0.01, 1.0, p.release * 1.2, sr)
                    } else {
                        v.amp.next(p.attack, p.decay, p.sustain, p.release, sr)
                    };
                    let fe = v.fenv.next(p.f_attack, p.f_decay, p.f_sustain, p.f_release, sr);
                    v.mod_env *= (-1.0 / (p.fm_decay.max(0.02) * sr)).exp();
                    let mut l;
                    let mut r;
                    let mut filt = true;
                    match p.engine {
                        EngineKind::Analog | EngineKind::Strings => {
                            let uni = p.unison.clamp(1, 4) as usize;
                            l = 0.0;
                            r = 0.0;
                            for u in 0..uni {
                                // spread detune symmetrically across unison pairs
                                let spread = if uni == 1 { 1.0 } else { 0.4 + 0.6 * (u as f32 + 1.0) / uni as f32 };
                                let det = 2f32.powf(p.detune * spread / 1200.0);
                                let f1 = f * det;
                                let f2 = f / det;
                                let dt1 = (f1 / sr).min(0.45);
                                let dt2 = (f2 / sr).min(0.45);
                                let i1 = u * 2;
                                let i2 = u * 2 + 1;
                                v.ph[i1] = (v.ph[i1] + dt1) % 1.0;
                                v.ph[i2] = (v.ph[i2] + dt2) % 1.0;
                                let s1 = saw(v.ph[i1], dt1);
                                let mut sq = if v.ph[i2] < 0.5 { 1.0 } else { -1.0 };
                                sq += poly_blep(v.ph[i2], dt2);
                                sq -= poly_blep((v.ph[i2] + 0.5) % 1.0, dt2);
                                let s2 = saw(v.ph[i2], dt2);
                                let a_osc = p.saw * s1 * 0.5 + p.square * sq * 0.25;
                                let b_osc = p.saw * s2 * 0.5 * (1.0 - p.square * 0.5) + p.square * sq * 0.25;
                                let w = p.spread * (u as f32 + 1.0) / uni as f32;
                                l += a_osc * (1.0 + w) * 0.5 + b_osc * (1.0 - w) * 0.5;
                                r += a_osc * (1.0 - w) * 0.5 + b_osc * (1.0 + w) * 0.5;
                            }
                            let norm = 1.0 / (uni as f32).sqrt();
                            l *= norm;
                            r *= norm;
                            v.ph[8] = (v.ph[8] + f * 0.5 / sr) % 1.0;
                            let sub = (v.ph[8] * TAU).sin() * 0.7 + if v.ph[8] < 0.5 { 0.3 } else { -0.3 };
                            let common = p.sub * sub * 0.45 + p.noise * noise * 0.4;
                            l += common;
                            r += common;
                            if p.engine == EngineKind::Strings {
                                // octave-up divide-down layer for string-machine shimmer
                                v.ph[9] = (v.ph[9] + f * 2.002 / sr) % 1.0;
                                let o = saw(v.ph[9], (2.0 * f / sr).min(0.45)) * 0.22;
                                l += o;
                                r -= o * 0.3;
                            }
                        }
                        EngineKind::Fm => {
                            // six-operator FM (ported from msfa)
                            let s = v.dx.next(f, sr) * FM_GAIN * [0.58, 0.5, 1.0][(p.fm_voicing as usize).min(2)];
                            l = s * (1.0 + v.pan * 0.5);
                            r = s * (1.0 - v.pan * 0.5);
                            filt = p.cutoff < 0.98;
                        }
                        EngineKind::EPiano => {
                            v.ph[0] = (v.ph[0] + f / sr) % 1.0;
                            v.ph[1] = (v.ph[1] + f * p.fm_ratio / sr) % 1.0;
                            v.ph[2] = (v.ph[2] + f * 14.0 / sr) % 1.0;
                            v.ph[3] = (v.ph[3] + f * 1.0015 / sr) % 1.0;
                            let idx = p.fm_index * v.mod_env * (0.25 + 1.0 * v.vel * v.vel);
                            let m = (v.ph[1] * TAU).sin() * idx;
                            let tine = if f * 14.0 < sr * 0.45 { (v.ph[2] * TAU).sin() * v.mod_env.powi(4) * 0.3 * v.vel } else { 0.0 };
                            // velocity "bark": asymmetric saturation when played hard
                            let body = (v.ph[0] * TAU + m).sin() * 0.6 + (v.ph[3] * TAU + m * 0.5).sin() * 0.4;
                            let s = (body * (1.0 + v.vel * 1.5)).tanh() / (1.0 + v.vel * 0.6) + tine;
                            // stereo autopan tremolo
                            let pan = lfo * p.lfo_amp * 0.8;
                            l = s * (1.0 - pan) * 0.8;
                            r = s * (1.0 + pan) * 0.8;
                            filt = false;
                        }
                        EngineKind::Piano => {
                            let mut s = 0.0;
                            for k in 0..MAXP {
                                if v.pl[k] > 1e-5 {
                                    v.ph[k] = (v.ph[k] + v.dph[k] * bend / sr) % 1.0;
                                    s += (v.ph[k] * TAU).sin() * v.pl[k];
                                    v.pl[k] *= v.pc[k];
                                }
                            }
                            // hammer thump: short filtered noise burst
                            let thump = noise * (-v.t * 120.0).exp() * 0.15 * v.vel;
                            s = s * 0.45 + thump;
                            // wider stereo image across the keyboard
                            let kp = ((v.note as f32 - 64.0) / 40.0).clamp(-1.0, 1.0) * 0.5 * (0.4 + p.spread);
                            l = s * (1.0 - kp);
                            r = s * (1.0 + kp);
                            filt = p.cutoff < 0.98;
                        }
                        EngineKind::Organ => {
                            let mut s = 0.0;
                            for (i, rr) in DRAWBAR_RATIOS.iter().enumerate() {
                                if p.drawbars[i] > 0.001 && f * rr < sr * 0.45 {
                                    v.dph[i] = (v.dph[i] + f * rr / sr) % 1.0;
                                    let ph = v.dph[i] * TAU;
                                    // slightly impure tonewheel sine
                                    s += (ph.sin() + (ph * 3.0).sin() * 0.02) * p.drawbars[i];
                                }
                            }
                            s *= 0.2;
                            let click = noise * (-v.t * 900.0).exp() * 0.12;
                            s = (s * 1.3 + click).tanh();
                            // rotary-ish: amplitude + doppler-flavoured panning
                            let rot = lfo * (0.3 + p.lfo_amp);
                            l = s * (1.0 - rot * 0.5);
                            r = s * (1.0 + rot * 0.5);
                            filt = false;
                        }
                        EngineKind::Vocal => {
                            // breathy pulse/saw source through three formant band-passes
                            let mut src = 0.0;
                            for u in 0..3 {
                                let det = 2f32.powf((u as f32 - 1.0) * p.detune / 1200.0);
                                let dt = (f * det / sr).min(0.45);
                                v.ph[u] = (v.ph[u] + dt) % 1.0;
                                src += saw(v.ph[u], dt);
                            }
                            src = src / 3.0 + noise * 0.08;
                            let vw = (p.formant + lfo * p.lfo_cutoff * 0.15).clamp(0.0, 0.999) * 4.0;
                            let i0 = vw as usize;
                            let fr = vw - i0 as f32;
                            let mut s = 0.0;
                            for k in 0..3 {
                                let fc = VOWELS[i0][k] * (1.0 - fr) + VOWELS[(i0 + 1).min(4)][k] * fr;
                                let c = Svf::coefs(fc.min(sr * 0.45), 0.12 + k as f32 * 0.04, sr);
                                let (_, bp) = v.form[k].tick(src, c);
                                s += bp * [1.0, 0.6, 0.3][k];
                            }
                            l = s * 0.9 * (1.0 + v.pan);
                            r = s * 0.9 * (1.0 - v.pan);
                            filt = p.cutoff < 0.98;
                        }
                        EngineKind::Modal => {
                            let s = v.modal.next() * 2.2;
                            l = s * (1.0 + v.pan * 0.5);
                            r = s * (1.0 - v.pan * 0.5);
                            filt = false;
                        }
                        EngineKind::Pluck => {
                            let s = v.string.next(&mut v.prng) * 0.9;
                            // slight per-note placement across the keyboard
                            let kp = ((v.note as f32 - 64.0) / 48.0).clamp(-1.0, 1.0) * 0.4 * (0.3 + p.spread);
                            l = s * (1.0 - kp);
                            r = s * (1.0 + kp);
                            filt = false;
                        }
                        EngineKind::Drums => {
                            let (s, done) = drum(v, noise, noise2, sr, p.decay);
                            let pan = [0.0, 0.1, -0.15, 0.3, 0.3, -0.25, 0.2, -0.1, 0.15, -0.3, 0.35, -0.2][(v.note % 12) as usize];
                            l = s * (1.0 - pan);
                            r = s * (1.0 + pan);
                            if done {
                                v.amp.stage = Stage::Idle;
                            }
                            filt = p.cutoff < 0.98;
                        }
                    }
                    if filt {
                        let oct = p.cutoff * 9.5
                            + p.env_amt * fe * 6.0 * (0.6 + 0.4 * v.vel)
                            + lfo * (p.lfo_cutoff + mw * 0.5) * 1.5
                            + p.keytrack * (v.target_freq.log2() - 261.6f32.log2());
                        let fc = (30.0 * 2f32.powf(oct)).clamp(20.0, sr * 0.45);
                        let k = 2.0 - 1.95 * p.reso;
                        let c = Svf::coefs(fc, k, sr);
                        let gain = 1.0 + p.drive * 3.0;
                        let in_l = soft(l * gain) / gain.sqrt();
                        let in_r = soft(r * gain) / gain.sqrt();
                        let (lo_l, lo_r, comp);
                        if p.poles4 {
                            // 4-pole transistor-ladder model from fundsp
                            let q = p.reso.powf(1.4) * LADDER_Q;
                            for lad in v.ladder.iter_mut() {
                                lad.set_cutoff_q((fc * LADDER_FC).min(sr * 0.42), q);
                            }
                            lo_l = v.ladder[0].tick(&[in_l].into())[0];
                            lo_r = v.ladder[1].tick(&[in_r].into())[0];
                            // a ladder loses passband level as resonance rises; compensate
                            // and passband level when wide open (measured against the 12 dB filter)
                            comp = LADDER_GAIN * (1.0 + q * LADDER_COMP) * (1.0 + 0.95 * (p.cutoff - 0.6).max(0.0));
                        } else {
                            lo_l = v.f1.tick(in_l, c).0;
                            lo_r = v.f1r.tick(in_r, c).0;
                            // resonance loses a little body like real filters; compensate
                            comp = 1.0 + p.reso * 0.5;
                        }
                        l = soft(lo_l * comp);
                        r = soft(lo_r * comp);
                    }
                    let trem = if p.engine == EngineKind::EPiano || p.engine == EngineKind::Organ { 1.0 } else { 1.0 - p.lfo_amp * 0.5 * (1.0 + lfo) };
                    let g = a * trem * (0.35 + 0.65 * v.vel);
                    let pl = 1.0 + v.pan;
                    let pr = 1.0 - v.pan;
                    sum[0] += l * g * pl;
                    sum[1] += r * g * pr;
                }
                let gain = 0.28 * p.volume * pt.volume;
                for c in 0..2 {
                    let o = sum[c] * gain;
                    dry[c] += o;
                    ch_send[c] += o * p.chorus;
                    dl_send += o * p.delay * 0.5;
                    rv_send += o * p.reverb * 0.5;
                }
                if p.delay > 0.01 {
                    dtime = p.delay_time;
                }
            }
            // stereo chorus: fundsp's multi-tap chorus; its output includes the
            // dry input at 0.2, which is removed so this stays a wet send
            let mut cho = [0.0f32; 2];
            for c in 0..2 {
                let mut o = [0.0f32];
                self.chorus[c].tick(&[ch_send[c]], &mut o);
                cho[c] = (o[0] - ch_send[c] * 0.2) * CHORUS_GAIN;
            }
            let (chl, chr) = (cho[0] * 0.8 + cho[1] * 0.2, cho[1] * 0.8 + cho[0] * 0.2);
            // ping-pong delay with darkening repeats
            let dn = self.delay_l.len();
            let dsamp = ((dtime * sr) as usize).clamp(1, dn - 1);
            let rp = (self.delay_pos + dn - dsamp) % dn;
            let dlo = self.delay_l[rp];
            let dro = self.delay_r[rp];
            self.delay_lp[0] += (dro - self.delay_lp[0]) * 0.35;
            self.delay_lp[1] += (dlo - self.delay_lp[1]) * 0.35;
            self.delay_l[self.delay_pos] = dl_send + self.delay_lp[0] * 0.45;
            self.delay_r[self.delay_pos] = self.delay_lp[1] * 0.45;
            self.delay_pos = (self.delay_pos + 1) % dn;
            // reverb: pre-delay, high-passed input, 8 damped combs + 4 allpasses per side
            let pn = self.pre.len();
            let pre_out = self.pre[self.pre_pos];
            self.pre[self.pre_pos] = rv_send;
            self.pre_pos = (self.pre_pos + 1) % pn;
            self.rv_hp += (pre_out - self.rv_hp) * 0.02;
            let rin = (pre_out - self.rv_hp) * 0.2;
            let mut rv = [0.0f32; 2];
            self.verb.tick(&[rin, rin], &mut rv);
            let (rl, rr) = (rv[0] * REVERB_GAIN, rv[1] * REVERB_GAIN);
            let mut l = (dry[0] + chl * 0.9 + dlo * 0.7 + rl * 0.45) * self.master;
            let mut r = (dry[1] + chr * 0.9 + dro * 0.7 + rr * 0.45) * self.master;
            // DC blocker
            let yl = l - self.dc[0] + 0.995 * self.dc[1];
            self.dc[0] = l;
            self.dc[1] = yl;
            let yr = r - self.dc[2] + 0.995 * self.dc[3];
            self.dc[2] = r;
            self.dc[3] = yr;
            l = yl;
            r = yr;
            // tape warmth (Airwindows Tape at its default settings)
            l = self.tape[0].process(l);
            r = self.tape[1].process(r);
            // soft limiter: fast attack, slow release, then gentle saturation
            let pk = l.abs().max(r.abs());
            let want = if pk * self.lim > 0.85 { 0.85 / pk } else { 1.0 };
            if want < self.lim {
                self.lim += (want - self.lim) * 0.5;
            } else {
                self.lim += (want - self.lim) * 0.0002;
            }
            l = (l * self.lim * 1.05).tanh();
            r = (r * self.lim * 1.05).tanh();
            peak = peak.max(l.abs()).max(r.abs());
            self.scope[self.scope_pos] = (l + r) * 0.5;
            self.scope_pos = (self.scope_pos + 1) % self.scope.len();
            frame[0] = l;
            if frame.len() > 1 {
                frame[1] = r;
                for x in frame.iter_mut().skip(2) {
                    *x = 0.0;
                }
            }
        }
        self.level = self.level * 0.8 + peak * 0.2;
    }
}

// Output trims for the Plaits drum models, matched by level against the
// rest of the kit.
const KICK_GAIN: f32 = 4.0;
const SNARE_GAIN: f32 = 1.8;
const TOM_GAIN: f32 = 2.4;
const HAT_GAIN: f32 = 0.85;
const OPEN_HAT_GAIN: f32 = 0.30;
// level-matched to the previous kit at the default decay
const RIM_GAIN: f32 = 0.61;
const CLAP_GAIN: f32 = 1.97;
const COWBELL_GAIN: f32 = 0.41;
const CRASH_GAIN: f32 = 1.0;
const RIDE_GAIN: f32 = 0.17;

/// Synthesised drum kit mapped by pitch class: C kick, C# rim, D snare, D# clap,
/// E low tom, F mid tom, F# closed hat, G high tom, G# cowbell, A crash, A# open hat, B ride.
fn drum(v: &mut Voice, _noise: f32, _noise2: f32, _sr: f32, decay_scale: f32) -> (f32, bool) {
    let t = v.t;
    let _ = decay_scale;
    let pc = v.note % 12;
    let s = match pc {
        0 => (v.kick.next() * KICK_GAIN).tanh(),
        1 => v.snare.next(&mut v.prng) * RIM_GAIN,
        2 => v.snare.next(&mut v.prng) * SNARE_GAIN,
        3 => v.clap.next(&mut v.prng) * CLAP_GAIN,
        4 | 5 | 7 => (v.kick.next() * TOM_GAIN).tanh(),
        6 => v.hat.next(&mut v.prng) * HAT_GAIN,
        10 => v.hat.next(&mut v.prng) * OPEN_HAT_GAIN,
        8 => v.cowbell.next() * COWBELL_GAIN,
        9 => v.hat.next(&mut v.prng) * CRASH_GAIN,
        11 => v.hat.next(&mut v.prng) * RIDE_GAIN,
        _ => 0.0,
    };
    (s * (0.4 + 0.6 * v.vel), t > 4.0)
}

#[cfg(test)]
mod level_probe {
    use super::*;
    /// Per-drum peak and RMS (first 0.4 s), for level matching.
    #[test]
    #[ignore]
    fn drum_levels() {
        for (name, n) in [("kick", 36u8), ("snare", 38), ("lowtom", 40), ("midtom", 41), ("chat", 42), ("hitom", 43), ("ohat", 46), ("clap", 39), ("crash", 45), ("rim", 37), ("cowbell", 44), ("ride", 47)] {
            for decay in [0.15f32, 0.3, 0.6] {
                let mut s = Synth::new(48000.0);
                let p = Patch { engine: EngineKind::Drums, decay, chorus: 0.0, reverb: 0.0, delay: 0.0, cutoff: 1.0, ..Patch::default() };
                s.set_patch(0, p);
                s.note_on(n, 0.85);
                let mut buf = vec![0.0f32; 19200 * 2];
                s.render(&mut buf, 2);
                let peak = buf.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
                let rms = (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
                println!("LVL {name:6} decay {decay:.2}: peak {peak:.3} rms {rms:.4}");
            }
        }
    }
}

#[cfg(test)]
mod fx_probe {
    use super::*;
    fn rms_of(p: Patch, note: u8, secs: f32) -> f32 {
        let mut s = Synth::new(48000.0);
        s.set_patch(0, p);
        s.note_on(note, 0.8);
        let n = (48000.0 * secs) as usize;
        let mut buf = vec![0.0f32; n * 2];
        s.render(&mut buf, 2);
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
    }
    #[test]
    #[ignore]
    fn fx_levels() {
        let dry = Patch { chorus: 0.0, reverb: 0.0, delay: 0.0, sustain: 1.0, unison: 1, drive: 0.0, ..Patch::default() };
        for (cut, res) in [(0.3f32, 0.0f32), (0.6, 0.0), (0.6, 0.5), (0.6, 0.85), (0.9, 0.2)] {
            let p = Patch { cutoff: cut, reso: res, env_amt: 0.0, poles4: true, ..dry };
            println!("FX ladder cut {cut} res {res}: rms {:.4}", rms_of(p, 48, 1.0));
        }
        let p = Patch { engine: EngineKind::Vocal, cutoff: 0.7, ..dry };
        println!("FX vocal dry: rms {:.4}", rms_of(p, 60, 1.0));
        // reverb / chorus wet level: same tone with send 1, minus dry contribution
        let base = Patch { cutoff: 0.6, env_amt: 0.0, ..dry };
        let d = rms_of(base, 60, 2.0);
        let r = rms_of(Patch { reverb: 1.0, ..base }, 60, 2.0);
        let c = rms_of(Patch { chorus: 1.0, ..base }, 60, 2.0);
        println!("FX dry {d:.4}  +reverb {r:.4}  +chorus {c:.4}");
    }
}

#[cfg(test)]
mod wet_probe {
    use super::*;
    fn render(p: Patch) -> Vec<f32> {
        let mut s = Synth::new(48000.0);
        s.set_patch(0, p);
        s.note_on(60, 0.8);
        let mut buf = vec![0.0f32; 48000 * 2 * 2];
        s.render(&mut buf[..48000 * 2], 2);
        s.note_off(60);
        s.render(&mut buf[48000 * 2..], 2);
        buf
    }
    #[test]
    #[ignore]
    fn wet_levels() {
        let base = Patch { chorus: 0.0, reverb: 0.0, delay: 0.0, sustain: 1.0, release: 0.05, cutoff: 0.6, env_amt: 0.0, ..Patch::default() };
        let d = render(base);
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        for (name, p) in [("reverb", Patch { reverb: 1.0, ..base }), ("chorus", Patch { chorus: 1.0, ..base })] {
            let w = render(p);
            let diff: Vec<f32> = w.iter().zip(&d).map(|(a, b)| a - b).collect();
            println!("WET {name}: dry {:.4} wet {:.4} tail(after release) {:.4}", rms(&d), rms(&diff), rms(&diff[48000 * 2 + 9600..]));
        }
    }
}

#[cfg(test)]
mod fm_tests {
    use super::*;

    fn render_note(p: Patch, note: u8, secs: f32) -> Vec<f32> {
        let mut s = Synth::new(48000.0);
        s.set_patch(0, p);
        s.note_on(note, 0.9);
        let mut buf = vec![0.0f32; (48000.0 * secs) as usize * 2];
        s.render(&mut buf, 2);
        buf.chunks(2).map(|c| c[0] + c[1]).collect()
    }

    /// With no modulation the six-operator engine is a sine at the note pitch.
    #[test]
    fn fm_without_modulation_is_in_tune() {
        let p = Patch { engine: EngineKind::Fm, fm_index: 0.0, cutoff: 1.0, chorus: 0.0, reverb: 0.0, delay: 0.0, sustain: 1.0, ..Patch::default() };
        let x = render_note(p, 69, 1.0);
        let tail = &x[24000..];
        let crossings = tail.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let hz = crossings as f32 / (tail.len() as f32 / 48000.0);
        assert!((hz - 440.0).abs() < 3.0, "measured {hz} Hz");
    }

    /// The electric-piano voicing has a bright attack (the high "tine"
    /// stack) that fades: high-frequency share early vs later.
    #[test]
    fn fm_ep_tine_decays() {
        let p = Patch { engine: EngineKind::Fm, fm_voicing: 1, fm_index: 1.8, fm_decay: 1.0, decay: 3.0, sustain: 0.1, cutoff: 1.0, chorus: 0.0, reverb: 0.0, delay: 0.0, ..Patch::default() };
        let x = render_note(p, 60, 1.2);
        // crude high-pass: first difference
        let hf = |a: &[f32]| a.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / a.iter().map(|v| v * v).sum::<f32>().max(1e-12);
        let early = hf(&x[480..4800]);
        let late = hf(&x[40000..52000]);
        println!("EP high-frequency share early {early:.4} late {late:.4}");
        assert!(early > late * 2.0);
    }
}

#[cfg(test)]
mod open_filter_probe {
    use super::*;
    #[test]
    #[ignore]
    fn open_filter_levels() {
        for (name, eng, cut) in [("vocal", EngineKind::Vocal, 0.7f32), ("vocal", EngineKind::Vocal, 0.9), ("piano", EngineKind::Piano, 0.9), ("piano", EngineKind::Piano, 0.95), ("analog", EngineKind::Analog, 0.95)] {
            let mut s = Synth::new(48000.0);
            let p = Patch { engine: eng, cutoff: cut, reso: 0.1, env_amt: 0.0, chorus: 0.0, reverb: 0.0, delay: 0.0, sustain: 1.0, decay: 3.0, poles4: true, ..Patch::default() };
            s.set_patch(0, p);
            for n in [60u8, 64, 67] { s.note_on(n, 0.8); }
            let mut buf = vec![0.0f32; 48000 * 2];
            s.render(&mut buf, 2);
            let rms = (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
            println!("OPEN {name} cutoff {cut}: rms {rms:.4}");
        }
    }
}

#[cfg(test)]
mod kit_tests {
    use super::*;

    /// Every one of the twelve kit sounds is audible, finite, and lets go of its voice.
    #[test]
    fn every_drum_sounds_and_ends() {
        let names = ["kick", "rim", "snare", "clap", "low tom", "mid tom", "closed hat", "high tom", "cowbell", "crash", "open hat", "ride"];
        for pc in 0..12u8 {
            let mut s = Synth::new(48000.0);
            s.set_patch(0, Patch { engine: EngineKind::Drums, chorus: 0.0, delay: 0.0, reverb: 0.0, cutoff: 1.0, ..Patch::default() });
            s.note_on(36 + pc, 0.9);
            let mut hit = vec![0.0f32; 48000 / 2 * 2];
            s.render(&mut hit, 2);
            s.note_off(36 + pc);
            let mut tail = vec![0.0f32; 48000 * 6 * 2];
            s.render(&mut tail, 2);
            let n = names[pc as usize];
            assert!(hit.iter().chain(&tail).all(|x| x.is_finite()), "{n}: non-finite");
            let peak = hit.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.01 && peak < 1.0, "{n}: peak {peak}");
            let end = tail[tail.len() - 4800..].iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(end < 1e-3, "{n}: still sounding after 6 s ({end})");
        }
    }
}

#[cfg(test)]
mod state_tests {
    use super::*;

    fn play(s: &mut Synth) -> Vec<f32> {
        for n in [48u8, 60, 64, 67, 72] {
            s.note_on(n, 0.8);
        }
        let mut buf = vec![0.0f32; 48000 * 2];
        s.render(&mut buf, 2);
        buf
    }

    /// A sound saved as JSON (as a DAW project stores it) comes back identical.
    #[test]
    fn saved_state_round_trips() {
        let mut a = Synth::new(48000.0);
        let p0 = Patch { engine: EngineKind::Fm, fm_voicing: 1, cutoff: 0.33, reverb: 0.4, ..Patch::default() };
        let p1 = Patch { engine: EngineKind::Pluck, structure: 0.7, ..Patch::default() };
        a.set_patch(0, p0);
        a.set_patch(1, p1);
        a.set_macros(0, [0.2, 0.9, 0.4, 0.6]);
        a.parts[1].enabled = true;
        a.parts[1].hi = 59;
        a.parts[0].lo = 60;
        a.parts[1].transpose = -12;
        a.parts[0].volume = 0.6;
        a.master = 0.7;
        a.mode = 1;
        a.split = 60;
        let json = serde_json::to_string(&a.save()).unwrap();

        let mut b = Synth::new(48000.0);
        b.load(&serde_json::from_str(&json).unwrap());
        assert!(b.configured);
        assert_eq!(serde_json::to_string(&b.save()).unwrap(), json);

        let mut a2 = Synth::new(48000.0);
        a2.load(&a.save());
        assert_eq!(play(&mut a2), play(&mut b), "restored sound differs");
    }

    /// Unknown or missing fields (an older or newer save) still load.
    #[test]
    fn partial_state_loads() {
        let st: SavedState = serde_json::from_str(r#"{"parts":[{"patch":{"cutoff":0.2,"futureField":1}}],"extra":true}"#).unwrap();
        let mut s = Synth::new(44100.0);
        s.load(&st);
        assert!((s.parts[0].base.cutoff - 0.2).abs() < 1e-6);
        let out = play(&mut s);
        assert!(out.iter().all(|x| x.is_finite()));
    }

    /// Changing sample rate keeps the sound's settings.
    #[test]
    fn sample_rate_change_keeps_sound() {
        let mut a = Synth::new(44100.0);
        a.set_patch(0, Patch { engine: EngineKind::Modal, structure: 0.5, ..Patch::default() });
        a.configured = true;
        let b = a.at_sample_rate(96000.0);
        assert_eq!(b.sample_rate(), 96000.0);
        assert_eq!(serde_json::to_string(&a.save()).unwrap(), serde_json::to_string(&b.save()).unwrap());
    }
}
