//! Original sound library. The way it's organised (types with subtypes, styles,
//! genres, characteristics, instruments grouped by family) follows the installed
//! program's database; every name and sound here is our own.

use crate::synth::{EngineKind, Patch};

pub struct Instrument {
    pub name: &'static str,
    pub family: &'static str,
    pub engine: EngineKind,
    pub hue: f32,
    pub blurb: &'static str,
    pub types: &'static [&'static str],
}

pub const FAMILIES: &[&str] = &["Analog Synths", "Digital Synths", "Pianos & EPs", "Organs", "String Machines", "Vocal", "Drum Machines"];

pub const INSTRUMENTS: &[Instrument] = &[
    Instrument { name: "Mono Ladder", family: "Analog Synths", engine: EngineKind::Analog, hue: 0.07, blurb: "Monophonic synth with a warm 24 dB ladder-style filter. Fat basses and singing leads.", types: &["Bass", "Lead", "Sound Effects", "Sequence"] },
    Instrument { name: "Poly Eight", family: "Analog Synths", engine: EngineKind::Analog, hue: 0.58, blurb: "Eight-voice analog polysynth with lush detuned oscillators and a smooth filter.", types: &["Pad", "Brass & Winds", "Keys", "Strings"] },
    Instrument { name: "Orbit Poly", family: "Analog Synths", engine: EngineKind::Analog, hue: 0.78, blurb: "Big dual-layer polysynth built for cinematic pads, brass and expressive leads.", types: &["Pad", "Brass & Winds", "Lead", "Strings"] },
    Instrument { name: "Twin Filter", family: "Analog Synths", engine: EngineKind::Analog, hue: 0.16, blurb: "Two-oscillator voice with a gentle 12 dB multimode filter. Round, vocal and funky.", types: &["Bass", "Pad", "Keys", "Lead"] },
    Instrument { name: "Modular One", family: "Analog Synths", engine: EngineKind::Analog, hue: 0.92, blurb: "Patchable modular voice for wild sequences, effects and aggressive leads.", types: &["Sequence", "Sound Effects", "Lead", "Bass"] },
    Instrument { name: "Crystal FM", family: "Digital Synths", engine: EngineKind::Fm, hue: 0.50, blurb: "Frequency-modulation synth for glassy bells, punchy basses and digital keys.", types: &["Keys", "Bass", "Electric Piano", "Pad"] },
    Instrument { name: "Phase Wave", family: "Digital Synths", engine: EngineKind::Fm, hue: 0.45, blurb: "Digital phase synth for bright leads, metallic sequences and strange textures.", types: &["Lead", "Sequence", "Sound Effects", "Pad"] },
    Instrument { name: "Concert Grand", family: "Pianos & EPs", engine: EngineKind::Piano, hue: 0.10, blurb: "Modelled grand piano: stretched, inharmonic strings that ring longer in the bass.", types: &["Piano"] },
    Instrument { name: "Parlour Upright", family: "Pianos & EPs", engine: EngineKind::Piano, hue: 0.06, blurb: "Darker, shorter upright piano for lo-fi and vintage moods.", types: &["Piano"] },
    Instrument { name: "Tine Piano", family: "Pianos & EPs", engine: EngineKind::EPiano, hue: 0.03, blurb: "Electric piano with bell-like tines, velocity bark and stereo tremolo.", types: &["Electric Piano", "Keys"] },
    Instrument { name: "Reed Piano", family: "Pianos & EPs", engine: EngineKind::EPiano, hue: 0.12, blurb: "Reedy electric piano that growls when played hard.", types: &["Electric Piano"] },
    Instrument { name: "Wheel Organ", family: "Organs", engine: EngineKind::Organ, hue: 0.10, blurb: "Tonewheel organ with nine drawbars, key click and a swirling rotary effect.", types: &["Organ"] },
    Instrument { name: "Combo Organ", family: "Organs", engine: EngineKind::Organ, hue: 0.98, blurb: "Bright transistor combo organ from 60s garage bands.", types: &["Organ"] },
    Instrument { name: "Ensemble Strings", family: "String Machines", engine: EngineKind::Strings, hue: 0.33, blurb: "Divide-down string machine with thick ensemble chorus.", types: &["Strings", "Pad"] },
    Instrument { name: "Vox Choir", family: "Vocal", engine: EngineKind::Vocal, hue: 0.70, blurb: "Formant voice synth: morph between vowels for choirs and robotic vocals.", types: &["Vocal", "Pad"] },
    Instrument { name: "Beat Box", family: "Drum Machines", engine: EngineKind::Drums, hue: 0.62, blurb: "Analog-style drum machine. Each note is a different drum: C kick, D snare, F# hats, A crash.", types: &["Drums"] },
];

pub const TYPES: &[(&str, &[&str])] = &[
    ("Bass", &["Bass Line", "Hard Bass", "Plucked Bass", "Soft Bass", "Sub Bass", "Digital Bass"]),
    ("Brass & Winds", &["Brass Synth", "Winds Synth", "Brass Hybrid"]),
    ("Drums", &["Drum Kit", "Percussion", "Creative Drums"]),
    ("Electric Piano", &["Classic EP", "Creative EP", "Digital Piano"]),
    ("Keys", &["Bells", "Classic Synth Keys", "Evolving Keys", "Lofi Keys", "Mallets", "Plucked Keys"]),
    ("Lead", &["Big Lead", "Dirty Lead", "Hard Lead", "Plucked Lead", "Poly Lead", "Soft Lead", "Solo Lead"]),
    ("Organ", &["Tonewheel Organ", "Combo Organ", "Synth Organ"]),
    ("Pad", &["Atmosphere", "Bright Pad", "Choir", "Classic Synth Pad", "Evolving Pad", "Strings Pad"]),
    ("Piano", &["Acoustic Grand", "Acoustic Upright", "Hybrid"]),
    ("Sequence", &["Arpeggio", "Melodic Sequence", "Rhythmic Sequence", "Noise Sequence"]),
    ("Sound Effects", &["Ambient SFX", "Machines", "Noise", "Soundtrack", "Hit", "Sweeps", "Drone"]),
    ("Strings", &["String Ensemble", "Bowed Strings", "Plucked Strings"]),
    ("Vocal", &["Real Choir", "Synth Choir", "Vocoder"]),
];

pub const STYLES: &[&str] = &["Acid", "Airy", "Atmospheric", "Bizarre", "Bright", "Classic", "Clean", "Complex", "Dark", "Deep", "Dirty", "Funky", "Hard", "Harsh", "Huge", "Mellow", "Melodic", "Punchy", "Sad", "Sharp", "Simple", "Soft", "Soundscape", "Thin", "Warm"];
pub const GENRES: &[&str] = &["70s", "80s", "90s", "Ambient", "Cinematic", "Disco", "Downtempo", "Drum & Bass", "Dubstep", "Electro", "Experimental", "Funk", "Hip Hop/Trap", "House", "Jazz/Blues", "Lofi", "Pop", "Rock", "Soul/R&B", "Soundtrack", "Synthwave", "Techno", "Trance", "World"];
pub const CHARACTERISTICS: &[&str] = &["Acoustic", "Analog", "Arpeggiated", "Chord", "Delay", "Digital", "Distorted", "Dry", "Ensemble", "Evolving", "FM", "Filtered", "Glide", "Layered", "Long", "Noise", "Reverb", "Short", "Slow Attack", "Stab", "Synth", "Vibrato", "Wah"];

pub struct Preset {
    pub name: String,
    pub kind: &'static str,
    pub subtype: &'static str,
    pub instrument: usize,
    pub designer: &'static str,
    pub styles: Vec<&'static str>,
    pub genres: Vec<&'static str>,
    pub chars: Vec<&'static str>,
    pub patch: Patch,
    pub description: String,
    pub user: bool,
}

impl Preset {
    pub fn has_tag(&self, t: &str) -> bool {
        self.styles.contains(&t) || self.genres.contains(&t) || self.chars.contains(&t)
    }
}

pub fn subtypes(kind: &str) -> &'static [&'static str] {
    TYPES.iter().find(|t| t.0 == kind).map(|t| t.1).unwrap_or(&[])
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn f(&mut self) -> f32 {
        (self.next() % 10000) as f32 / 10000.0
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[(self.next() as usize) % v.len()]
    }
    fn vary(&mut self, x: f32, amt: f32) -> f32 {
        x * (1.0 + (self.f() - 0.5) * 2.0 * amt)
    }
}

fn template(kind: &str, sub: &str, inst: usize, engine: EngineKind) -> Patch {
    let mut p = Patch { engine, ..Patch::default() };
    let iname = INSTRUMENTS[inst].name;
    match engine {
        EngineKind::Organ => {
            p.drawbars = [0.8, 0.8, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            p.attack = 0.004;
            p.decay = 0.1;
            p.sustain = 1.0;
            p.release = 0.06;
            p.chorus = 0.35;
            p.lfo_rate = 6.2;
            p.lfo_amp = 0.25;
            p.reverb = 0.25;
            if iname == "Combo Organ" {
                p.drawbars = [0.0, 0.0, 0.9, 0.9, 0.0, 0.7, 0.0, 0.0, 0.6];
                p.lfo_amp = 0.1;
                p.chorus = 0.1;
            }
            if sub == "Synth Organ" {
                p.drawbars = [0.6, 0.0, 0.9, 0.5, 0.3, 0.6, 0.2, 0.2, 0.5];
                p.chorus = 0.6;
                p.delay = 0.2;
            }
            return p;
        }
        EngineKind::EPiano => {
            p.fm_ratio = 1.0;
            p.fm_index = 1.6;
            p.fm_decay = 1.1;
            p.attack = 0.002;
            p.decay = 3.5;
            p.sustain = 0.12;
            p.release = 0.5;
            p.lfo_rate = 4.5;
            p.lfo_amp = 0.35;
            p.chorus = 0.25;
            p.reverb = 0.25;
            if iname == "Reed Piano" {
                p.fm_ratio = 3.0;
                p.fm_index = 0.9;
                p.fm_decay = 0.6;
                p.lfo_amp = 0.2;
                p.decay = 2.5;
            }
            if sub == "Creative EP" {
                p.delay = 0.35;
                p.chorus = 0.6;
                p.lfo_rate = 3.0;
            }
            if sub == "Digital Piano" {
                p.fm_ratio = 2.0;
                p.fm_index = 2.4;
                p.lfo_amp = 0.0;
                p.chorus = 0.45;
            }
            return p;
        }
        EngineKind::Piano => {
            p.cutoff = if iname == "Parlour Upright" { 0.62 } else { 1.0 };
            p.attack = 0.001;
            p.decay = if iname == "Parlour Upright" { 2.0 } else { 3.0 };
            p.sustain = 1.0;
            p.release = 0.35;
            p.chorus = 0.0;
            p.reverb = 0.3;
            p.spread = 0.6;
            if sub == "Hybrid" {
                p.chorus = 0.4;
                p.delay = 0.2;
                p.reverb = 0.5;
            }
            return p;
        }
        EngineKind::Vocal => {
            p.cutoff = 1.0;
            p.detune = 12.0;
            p.formant = 0.0;
            p.attack = 0.25;
            p.decay = 1.0;
            p.sustain = 0.9;
            p.release = 1.2;
            p.lfo_rate = 5.0;
            p.lfo_pitch = 0.12;
            p.lfo_cutoff = 0.3;
            p.chorus = 0.6;
            p.reverb = 0.55;
            p.spread = 0.8;
            match sub {
                "Synth Choir" => { p.formant = 0.3; p.chorus = 0.8; }
                "Vocoder" => { p.formant = 0.55; p.lfo_pitch = 0.0; p.attack = 0.02; p.lfo_cutoff = 1.0; p.lfo_rate = 1.5; }
                _ => {}
            }
            return p;
        }
        EngineKind::Drums => {
            p.cutoff = 1.0;
            p.attack = 0.0005;
            p.decay = 0.3;
            p.sustain = 1.0;
            p.release = 0.05;
            p.chorus = 0.0;
            p.reverb = 0.12;
            match sub {
                "Creative Drums" => { p.delay = 0.3; p.delay_time = 0.1875; p.reverb = 0.35; p.cutoff = 0.7; p.reso = 0.5; }
                "Percussion" => { p.decay = 0.15; p.reverb = 0.25; }
                _ => {}
            }
            return p;
        }
        EngineKind::Fm => {
            p.cutoff = 1.0;
            p.fm_ratio = 3.5;
            p.fm_index = 3.5;
            p.fm_decay = 1.5;
            p.attack = 0.001;
            p.decay = 2.5;
            p.sustain = 0.0;
            p.release = 1.8;
            p.reverb = 0.4;
            p.chorus = 0.25;
        }
        _ => {}
    }
    match kind {
        "Bass" => {
            p.saw = 0.8; p.square = 0.3; p.sub = 0.6; p.cutoff = 0.32; p.reso = 0.35; p.env_amt = 0.45;
            p.f_attack = 0.001; p.f_decay = 0.25; p.f_sustain = 0.1; p.f_release = 0.15;
            p.attack = 0.002; p.decay = 0.3; p.sustain = 0.8; p.release = 0.12;
            p.chorus = 0.0; p.reverb = 0.04; p.detune = 4.0; p.mono = engine == EngineKind::Analog; p.glide = 0.02;
            p.spread = 0.15; p.drive = 0.35;
            match sub {
                "Sub Bass" => { p.saw = 0.2; p.square = 0.0; p.sub = 1.0; p.cutoff = 0.22; p.reso = 0.1; p.env_amt = 0.15; }
                "Hard Bass" => { p.drive = 0.85; p.reso = 0.55; p.env_amt = 0.6; p.unison = 2; }
                "Plucked Bass" => { p.f_decay = 0.12; p.decay = 0.35; p.sustain = 0.25; p.env_amt = 0.65; }
                "Soft Bass" => { p.cutoff = 0.24; p.attack = 0.015; p.env_amt = 0.2; p.drive = 0.1; }
                _ => {}
            }
            if engine == EngineKind::Fm { p.fm_ratio = 1.0; p.fm_index = 2.5; p.fm_decay = 0.3; p.sustain = 0.6; p.decay = 0.5; p.release = 0.15; p.reverb = 0.05; p.cutoff = 0.45; }
        }
        "Lead" => {
            p.saw = 0.7; p.square = 0.5; p.detune = 9.0; p.cutoff = 0.55; p.reso = 0.3; p.env_amt = 0.3;
            p.attack = 0.01; p.sustain = 0.9; p.release = 0.25; p.mono = true; p.glide = 0.06;
            p.delay = 0.3; p.delay_time = 0.375; p.reverb = 0.25; p.lfo_rate = 5.5; p.drive = 0.3;
            match sub {
                "Big Lead" => { p.unison = 3; p.detune = 16.0; p.spread = 0.9; p.mono = false; }
                "Dirty Lead" | "Hard Lead" => { p.drive = 0.9; p.reso = 0.5; }
                "Plucked Lead" => { p.f_decay = 0.2; p.f_sustain = 0.1; p.env_amt = 0.6; p.decay = 0.6; p.sustain = 0.4; p.mono = false; }
                "Poly Lead" => { p.mono = false; p.unison = 2; }
                "Soft Lead" => { p.cutoff = 0.4; p.attack = 0.06; p.saw = 0.3; p.square = 0.6; p.drive = 0.1; }
                "Solo Lead" => { p.lfo_pitch = 0.15; p.glide = 0.09; }
                _ => {}
            }
            if engine == EngineKind::Fm { p.fm_ratio = 2.0; p.fm_index = 2.8; p.fm_decay = 3.0; p.sustain = 0.8; p.cutoff = 0.7; }
        }
        "Pad" => {
            p.saw = 0.7; p.square = 0.3; p.detune = 14.0; p.cutoff = 0.45; p.reso = 0.15; p.env_amt = 0.25;
            p.f_attack = 1.2; p.f_decay = 2.0; p.f_sustain = 0.6; p.f_release = 2.0;
            p.attack = 0.8; p.decay = 1.0; p.sustain = 0.85; p.release = 2.2;
            p.lfo_cutoff = 0.3; p.lfo_rate = 0.3; p.chorus = 0.5; p.reverb = 0.6; p.unison = 3; p.spread = 0.9;
            match sub {
                "Bright Pad" => { p.cutoff = 0.65; p.attack = 0.3; }
                "Evolving Pad" => { p.lfo_cutoff = 0.7; p.lfo_rate = 0.12; p.f_attack = 3.0; }
                "Atmosphere" => { p.delay = 0.35; p.delay_time = 0.5; p.reverb = 0.85; p.attack = 1.6; p.release = 4.0; p.noise = 0.15; }
                "Strings Pad" => { p.square = 0.0; p.detune = 18.0; p.lfo_pitch = 0.05; p.lfo_rate = 5.0; }
                "Choir" => { p.saw = 0.5; p.square = 0.5; p.cutoff = 0.38; p.reso = 0.35; }
                _ => {}
            }
            if engine == EngineKind::Fm { p.fm_ratio = 1.0; p.fm_index = 1.2; p.fm_decay = 4.0; p.sustain = 0.9; p.attack = 0.6; p.decay = 2.0; }
        }
        "Brass & Winds" => {
            p.saw = 1.0; p.square = 0.0; p.detune = 7.0; p.cutoff = 0.36; p.reso = 0.1; p.env_amt = 0.5;
            p.f_attack = 0.08; p.f_decay = 0.5; p.f_sustain = 0.4; p.attack = 0.04; p.sustain = 0.85; p.release = 0.3; p.reverb = 0.3;
            p.unison = 2; p.spread = 0.6;
            match sub {
                "Winds Synth" => { p.saw = 0.2; p.square = 0.8; p.unison = 1; p.noise = 0.12; p.lfo_pitch = 0.08; p.lfo_rate = 5.0; p.attack = 0.07; }
                "Brass Hybrid" => { p.drive = 0.5; p.unison = 3; }
                _ => {}
            }
        }
        "Keys" => {
            p.saw = 0.4; p.square = 0.6; p.cutoff = 0.5; p.env_amt = 0.4; p.f_decay = 0.4; p.f_sustain = 0.2;
            p.attack = 0.003; p.decay = 1.2; p.sustain = 0.3; p.release = 0.4; p.reverb = 0.25;
            match sub {
                "Bells" => { p.decay = 3.0; p.sustain = 0.0; p.release = 2.5; p.reverb = 0.5; }
                "Mallets" => { p.decay = 0.8; p.sustain = 0.0; p.release = 0.5; }
                "Plucked Keys" => { p.decay = 0.6; p.sustain = 0.05; p.f_decay = 0.22; p.delay = 0.25; p.volume = 1.3; p.cutoff = 0.58; }
                "Evolving Keys" => { p.lfo_cutoff = 0.5; p.lfo_rate = 0.4; p.chorus = 0.5; }
                "Lofi Keys" => { p.cutoff = 0.35; p.lfo_pitch = 0.08; p.lfo_rate = 0.8; p.noise = 0.05; p.chorus = 0.4; }
                _ => {}
            }
            if engine == EngineKind::Fm {
                p.fm_ratio = match sub { "Bells" => 3.5, "Mallets" => 4.0, _ => 1.0 };
                p.fm_index = 2.2;
                p.fm_decay = 0.8;
            }
        }
        "Electric Piano" => {
            p.fm_ratio = 1.0; p.fm_index = 1.8; p.fm_decay = 1.0; p.decay = 3.0; p.sustain = 0.1; p.release = 0.5; p.chorus = 0.35;
        }
        "Strings" => {
            p.saw = 1.0; p.square = 0.0; p.detune = 18.0; p.cutoff = 0.58; p.env_amt = 0.1; p.reso = 0.05;
            p.attack = 0.4; p.sustain = 0.9; p.release = 1.2; p.chorus = 0.75; p.reverb = 0.5; p.lfo_pitch = 0.05; p.lfo_rate = 5.0;
            p.unison = 2; p.spread = 0.9;
            match sub {
                "Bowed Strings" => { p.attack = 0.25; p.lfo_pitch = 0.1; p.cutoff = 0.5; }
                "Plucked Strings" => { p.attack = 0.002; p.decay = 0.7; p.sustain = 0.0; p.release = 0.6; p.env_amt = 0.5; p.f_decay = 0.3; p.chorus = 0.3; }
                _ => {}
            }
        }
        "Sound Effects" => {
            p.noise = 0.5; p.saw = 0.5; p.reso = 0.75; p.cutoff = 0.4; p.lfo_cutoff = 1.0; p.lfo_rate = 6.0; p.env_amt = 0.7;
            p.attack = 0.5; p.release = 2.0; p.f_attack = 1.5; p.delay = 0.5; p.reverb = 0.5; p.spread = 1.0;
            match sub {
                "Hit" => { p.attack = 0.001; p.decay = 1.2; p.sustain = 0.0; p.f_attack = 0.001; p.f_decay = 0.6; p.drive = 0.7; p.reverb = 0.7; }
                "Sweeps" => { p.lfo_rate = 0.15; p.lfo_cutoff = 1.4; }
                "Drone" => { p.noise = 0.1; p.unison = 4; p.detune = 25.0; p.attack = 2.0; p.release = 5.0; p.lfo_rate = 0.07; }
                "Noise" => { p.noise = 1.0; p.saw = 0.0; }
                "Machines" => { p.lfo_rate = 14.0; p.drive = 0.8; }
                _ => {}
            }
            if engine == EngineKind::Fm { p.fm_ratio = 1.41; p.fm_index = 6.0; p.fm_decay = 3.0; p.sustain = 0.5; p.cutoff = 0.8; }
        }
        "Sequence" => {
            p.saw = 0.6; p.square = 0.6; p.cutoff = 0.3; p.reso = 0.55; p.env_amt = 0.6; p.f_decay = 0.18; p.f_sustain = 0.0;
            p.attack = 0.001; p.decay = 0.25; p.sustain = 0.0; p.release = 0.2; p.delay = 0.4; p.delay_time = 0.375;
            p.arp = 1; p.arp_rate = 8.0; p.arp_oct = 2; p.arp_gate = 0.5; p.drive = 0.4; p.volume = 1.5; p.cutoff = 0.38; p.decay = 0.35; p.sustain = 0.2;
            match sub {
                "Arpeggio" => { p.arp = 2; p.arp_oct = 3; p.arp_rate = 10.0; }
                "Rhythmic Sequence" => { p.arp_gate = 0.25; p.arp_oct = 1; p.reso = 0.7; }
                "Noise Sequence" => { p.noise = 0.7; p.arp = 3; p.arp_gate = 0.2; }
                _ => {}
            }
            if engine == EngineKind::Fm { p.fm_ratio = 2.0; p.fm_index = 3.0; p.fm_decay = 0.15; p.cutoff = 0.8; }
        }
        _ => {}
    }
    if iname == "Twin Filter" {
        p.poles4 = false;
        p.reso = (p.reso + 0.15).min(0.9);
    }
    if iname == "Orbit Poly" {
        p.detune *= 1.5;
        p.chorus = (p.chorus + 0.2).min(1.0);
        p.unison = p.unison.max(2);
    }
    if iname == "Modular One" {
        p.lfo_cutoff += 0.3;
        p.drive = (p.drive + 0.2).min(1.0);
    }
    // Six-operator FM voicings (engine ported from msfa)
    if engine == EngineKind::Fm {
        p.fm_voicing = match (kind, sub) {
            ("Electric Piano", _) => 1,
            (_, "Bells") => 2,
            _ => 0,
        };
    }
    // Physical models (ported from Mutable Instruments Plaits) for struck and
    // plucked sounds; FM instruments keep FM bells.
    match sub {
        "Mallets" => {
            p.engine = EngineKind::Modal;
            p.structure = 0.27; // near-harmonic bar
            p.cutoff = 0.45; // softer mallet
            p.damping = 0.55;
            p.attack = 0.001; p.decay = 2.0; p.sustain = 1.0; p.release = 0.6;
        }
        "Bells" if engine != EngineKind::Fm => {
            p.engine = EngineKind::Modal;
            p.structure = 0.78; // stretched, bell-like partials
            p.cutoff = 0.62;
            p.damping = 0.8;
            p.attack = 0.001; p.decay = 4.0; p.sustain = 1.0; p.release = 2.5;
        }
        "Plucked Strings" => {
            p.engine = EngineKind::Pluck;
            p.structure = 0.25; // plain string (Plaits: <0.24 buzz, >0.26 stiff)
            p.cutoff = 0.55;
            p.damping = 0.7;
            p.attack = 0.001; p.decay = 2.0; p.sustain = 1.0; p.release = 0.5;
            p.unison = 1;
        }
        _ => {}
    }
    p
}

const ADJ: &[&str] = &["Velvet", "Neon", "Midnight", "Golden", "Frozen", "Solar", "Dusty", "Liquid", "Hollow", "Electric", "Silver", "Distant", "Crimson", "Lunar", "Glass", "Rusty", "Cloud", "Iron", "Paper", "Ocean", "Amber", "Gentle", "Wild", "Hazy", "Deep", "Cobalt", "Static", "Tidal", "Ember", "Quiet", "Restless", "Copper", "Polar", "Faded", "Bright", "Broken", "Endless", "Warm", "Night", "Sunday"];
fn nouns(kind: &str) -> &'static [&'static str] {
    match kind {
        "Bass" => &["Bass", "Sub", "Low End", "Growl", "Pulse", "Thump", "Rubber", "Bottom"],
        "Lead" => &["Lead", "Solo", "Whistle", "Scream", "Line", "Voice", "Saw"],
        "Pad" => &["Pad", "Horizon", "Haze", "Bloom", "Drift", "Atmosphere", "Veil", "Field"],
        "Brass & Winds" => &["Brass", "Fanfare", "Horns", "Stab", "Section", "Flute", "Reeds"],
        "Keys" => &["Keys", "Chords", "Plucks", "Comp", "Bells", "Mallets"],
        "Electric Piano" => &["E-Piano", "Tines", "Suitcase", "Stage Keys", "Ballad EP", "Reeds"],
        "Strings" => &["Strings", "Ensemble", "Orchestra", "Bows", "Section", "Harp"],
        "Sound Effects" => &["Sweep", "Riser", "Wind", "Signal", "Static", "Swarm", "Impact", "Drone"],
        "Sequence" => &["Arp", "Sequence", "Pattern", "Ticker", "Motor", "Steps"],
        "Piano" => &["Grand", "Piano", "Ballad", "Hall", "Upright", "Keys"],
        "Organ" => &["Organ", "Drawbars", "Gospel", "Church", "Combo", "Rotary"],
        "Vocal" => &["Choir", "Voices", "Chant", "Aahs", "Robot", "Hymn"],
        "Drums" => &["Kit", "Beats", "Drums", "Machine", "Groove", "Percussion"],
        _ => &["Sound"],
    }
}

fn type_chars(kind: &str, engine: EngineKind) -> Vec<&'static str> {
    let mut c = vec![match engine {
        EngineKind::Fm => "FM",
        EngineKind::Piano => "Acoustic",
        EngineKind::Drums | EngineKind::Vocal => "Synth",
        _ => "Analog",
    }];
    match kind {
        "Sequence" => c.push("Arpeggiated"),
        "Pad" | "Strings" => c.push("Slow Attack"),
        "Lead" => c.push("Glide"),
        "Sound Effects" => c.push("Evolving"),
        _ => {}
    }
    c
}

/// Style tags read off the patch itself, so filtering by style finds sounds
/// that actually have that character.
fn derive_styles(kind: &str, sub: &str, engine: EngineKind, p: &Patch) -> Vec<&'static str> {
    let filtered = matches!(engine, EngineKind::Analog | EngineKind::Fm | EngineKind::Strings | EngineKind::Vocal | EngineKind::Modal | EngineKind::Pluck);
    let mut s: Vec<&'static str> = Vec::new();
    fn add(s: &mut Vec<&'static str>, t: &'static str) { if !s.contains(&t) && s.len() < 3 { s.push(t) } }
    if p.drive > 0.75 && p.cutoff > 0.6 { add(&mut s, "Harsh"); } else if p.drive > 0.5 { add(&mut s, "Dirty"); }
    if p.reso > 0.6 && matches!(kind, "Bass" | "Sequence") && engine == EngineKind::Analog { add(&mut s, "Acid"); }
    if p.unison >= 3 || (p.unison > 1 && p.detune > 15.0) { add(&mut s, "Huge"); }
    if kind == "Bass" && p.sub > 0.4 { add(&mut s, "Deep"); }
    if filtered {
        if p.cutoff > 0.72 { add(&mut s, "Bright"); } else if p.cutoff < 0.3 { add(&mut s, "Dark"); } else if p.cutoff < 0.55 && p.drive < 0.4 { add(&mut s, "Warm"); }
        if p.reso > 0.5 && p.cutoff > 0.6 { add(&mut s, "Sharp"); }
    }
    if p.attack > 0.15 { add(&mut s, "Soft"); } else if p.attack < 0.01 && p.sustain < 0.5 && p.decay < 0.6 { add(&mut s, "Punchy"); }
    if p.reverb > 0.5 { add(&mut s, if matches!(kind, "Pad" | "Sound Effects") { "Atmospheric" } else { "Airy" }); }
    if p.drive < 0.1 && p.reverb < 0.25 && p.chorus < 0.2 { add(&mut s, "Clean"); }
    if matches!(sub, "Drone" | "Ambient SFX" | "Atmosphere") { add(&mut s, "Soundscape"); }
    if matches!(engine, EngineKind::Piano | EngineKind::Organ | EngineKind::EPiano) { add(&mut s, "Classic"); }
    if s.is_empty() {
        add(&mut s, match kind {
            "Drums" => "Punchy",
            "Lead" | "Keys" | "Sequence" | "Brass & Winds" if p.cutoff >= 0.55 => "Melodic",
            _ => "Mellow",
        });
    }
    s
}

/// One or two genres from a short list that suits the sound type.
fn pick_genres(kind: &str, sub: &str, inst: &str, rng: &mut Rng) -> Vec<&'static str> {
    let pool: &[&'static str] = match (kind, sub) {
        (_, "Bells" | "Mallets") => &["Ambient", "Cinematic", "Pop", "Downtempo"],
        (_, "Lofi Keys") => &["Lofi", "Hip Hop/Trap", "Downtempo"],
        ("Piano", _) if inst == "Parlour Upright" => &["Lofi", "Jazz/Blues", "Soundtrack"],
        ("Bass", _) => &["Techno", "House", "Synthwave", "Hip Hop/Trap", "Funk", "Drum & Bass", "Electro"],
        ("Brass & Winds", _) => &["80s", "Cinematic", "Synthwave", "Pop"],
        ("Drums", _) => &["Hip Hop/Trap", "House", "Techno", "Electro", "80s"],
        ("Electric Piano", _) => &["Soul/R&B", "Jazz/Blues", "70s", "Lofi"],
        ("Keys", _) => &["Pop", "Synthwave", "80s", "House"],
        ("Lead", _) => &["Synthwave", "Trance", "80s", "Electro", "Pop", "Funk"],
        ("Organ", _) => &["Rock", "Jazz/Blues", "Soul/R&B", "70s"],
        ("Pad", _) => &["Ambient", "Cinematic", "Downtempo", "Synthwave", "Trance"],
        ("Piano", _) => &["Pop", "Jazz/Blues", "Soundtrack", "Cinematic"],
        ("Sequence", _) => &["Techno", "Trance", "Synthwave", "Electro", "Experimental"],
        ("Sound Effects", _) => &["Cinematic", "Soundtrack", "Experimental", "Ambient"],
        ("Strings", _) => &["Cinematic", "Disco", "70s", "Soundtrack", "80s"],
        ("Vocal", _) => &["Ambient", "Cinematic", "Electro", "80s"],
        _ => &["Experimental"],
    };
    let mut g = vec![*rng.pick(pool)];
    if pool.len() > 1 && rng.next() % 2 == 0 {
        let second = *rng.pick(pool);
        if !g.contains(&second) { g.push(second); }
    }
    g
}

/// A short description built from what the patch actually does.
fn describe(sub: &str, inst: &str, engine: EngineKind, styles: &[&str], p: &Patch) -> String {
    let sub_l = sub.to_lowercase();
    let styles: Vec<&str> = styles.iter().copied().filter(|t| !sub_l.split(' ').any(|w| w == t.to_lowercase())).take(2).collect();
    let lead = match styles.as_slice() {
        [a, b, ..] => format!("{a}, {} {}", b.to_lowercase(), sub.to_lowercase()),
        [a] => format!("{a} {}", sub.to_lowercase()),
        [] => sub.to_string(),
    };
    let mut bits: Vec<String> = Vec::new();
    if engine != EngineKind::Drums {
        bits.push(if p.attack > 0.3 { "slow swell" } else if p.attack > 0.05 { "soft attack" } else { "fast attack" }.into());
        if p.release > 1.2 { bits.push("long release".into()); } else if p.release < 0.15 { bits.push("short release".into()); }
    }
    if matches!(engine, EngineKind::Analog | EngineKind::Fm | EngineKind::Strings | EngineKind::Vocal) {
        if p.cutoff < 0.3 { bits.push("filter mostly closed".into()); } else if p.cutoff > 0.75 { bits.push("filter wide open".into()); }
        if p.reso > 0.55 { bits.push("resonant peak".into()); }
    }
    match engine {
        EngineKind::Modal => bits.insert(0, "physically modelled resonator".into()),
        EngineKind::Pluck => bits.insert(0, "physically modelled string".into()),
        _ => {}
    }
    if p.unison > 1 && !matches!(engine, EngineKind::Modal | EngineKind::Pluck) { bits.push(format!("{}-voice unison", p.unison)); }
    if p.drive > 0.5 { bits.push("driven".into()); }
    if p.arp != 0 { bits.push("built-in arpeggio".into()); }
    if p.lfo_pitch > 0.07 { bits.push("vibrato".into()); }
    if p.chorus > 0.5 { bits.push("chorus".into()); }
    if p.delay > 0.25 { bits.push("echo delay".into()); }
    if p.reverb > 0.5 { bits.push("big reverb".into()); }
    let mut out = format!("{lead} on the {inst}.");
    if !bits.is_empty() {
        let mut t = bits.join(", ");
        t[..1].make_ascii_uppercase();
        out.push(' ');
        out.push_str(&t);
        out.push('.');
    }
    out
}

const ORGAN_BARS: &[[f32; 9]] = &[
    [0.8, 0.8, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8],
    [0.8, 0.6, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.6],
    [0.0, 0.0, 0.8, 0.8, 0.8, 0.0, 0.0, 0.0, 0.0],
    [0.8, 0.8, 0.6, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.6, 0.8, 0.8, 0.6, 0.0, 0.4, 0.0, 0.4, 0.6],
];

pub fn build_library() -> Vec<Preset> {
    let mut rng = Rng(0x5eed_a11a);
    let mut out = Vec::new();
    let mut used = std::collections::HashSet::new();
    for (ii, inst) in INSTRUMENTS.iter().enumerate() {
        for kind in inst.types {
            let subs = subtypes(kind);
            // only subtypes that make sense for this instrument
            let subs: Vec<&'static str> = subs
                .iter()
                .copied()
                .filter(|s| match inst.engine {
                    EngineKind::Piano => (*s == "Acoustic Upright") == (inst.name == "Parlour Upright") || *s == "Hybrid",
                    EngineKind::Organ => (*s == "Combo Organ") == (inst.name == "Combo Organ") || *s == "Synth Organ",
                    EngineKind::Fm => *s != "Sub Bass",
                    EngineKind::Analog => *s != "Digital Bass" && *s != "Digital Piano",
                    _ => true,
                })
                .collect();
            let count = (subs.len() * 2).clamp(8, 14);
            for k in 0..count {
                let sub = subs[k % subs.len()];
                let mut name;
                loop {
                    name = format!("{} {}", rng.pick(ADJ), rng.pick(nouns(kind)));
                    if used.insert(name.clone()) {
                        break;
                    }
                }
                let mut p = template(kind, sub, ii, inst.engine);
                p.cutoff = rng.vary(p.cutoff, 0.18).clamp(0.05, 1.0);
                p.reso = rng.vary(p.reso, 0.3).clamp(0.0, 0.9);
                p.detune = rng.vary(p.detune, 0.4);
                p.attack = rng.vary(p.attack, 0.3);
                p.release = rng.vary(p.release, 0.3);
                p.env_amt = rng.vary(p.env_amt, 0.25).clamp(0.0, 1.0);
                p.fm_index = rng.vary(p.fm_index, 0.3);
                p.chorus = rng.vary(p.chorus, 0.4).clamp(0.0, 1.0);
                p.reverb = rng.vary(p.reverb, 0.4).clamp(0.0, 1.0);
                p.formant = (p.formant + rng.f() * 0.3).min(1.0);
                if inst.engine == EngineKind::Fm && sub == "Bells" {
                    p.fm_ratio = *rng.pick(&[1.4, 2.0, 3.5, 3.0, 5.0, 7.0]);
                }
                if inst.name == "Wheel Organ" && sub == "Tonewheel Organ" {
                    p.drawbars = *rng.pick(ORGAN_BARS);
                }
                let styles = derive_styles(kind, sub, p.engine, &p);
                let genres = pick_genres(kind, sub, inst.name, &mut rng);
                let mut chars = type_chars(kind, inst.engine);
                if p.reverb > 0.5 && !chars.contains(&"Reverb") { chars.push("Reverb"); }
                if p.delay > 0.25 { chars.push("Delay"); }
                if p.drive > 0.6 { chars.push("Distorted"); }
                if p.unison > 1 { chars.push("Layered"); }
                if p.lfo_pitch > 0.07 { chars.push("Vibrato"); }
                let description = describe(sub, inst.name, p.engine, &styles, &p);
                out.push(Preset {
                    name,
                    kind,
                    subtype: sub,
                    instrument: ii,
                    designer: "Factory",
                    styles,
                    genres,
                    chars,
                    patch: p,
                    description,
                    user: false,
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tags and descriptions must agree with the patch, and no sound is
    /// credited to a made-up person.
    #[test]
    fn metadata_matches_patches() {
        let lib = build_library();
        let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
        let mut descs = std::collections::HashSet::new();
        for p in &lib {
            assert_eq!(p.designer, "Factory", "{}", p.name);
            assert!(!(p.styles.contains(&"Bright") && p.styles.contains(&"Dark")), "{}", p.name);
            if p.styles.contains(&"Soft") { assert!(p.patch.attack > 0.15, "{}", p.name); }
            if p.styles.contains(&"Punchy") { assert!(p.patch.attack < 0.01, "{}", p.name); }
            assert!((1..=3).contains(&p.styles.len()), "{} {:?}", p.name, p.styles);
            assert!(!p.description.contains("Brightness opens the tone"), "{}", p.name);
            for t in p.styles.iter().chain(p.genres.iter()) {
                assert!(STYLES.contains(t) || GENRES.contains(t), "unknown tag {t}");
                *counts.entry(t).or_default() += 1;
            }
            descs.insert(p.description.clone());
        }
        println!("{} presets, {} distinct descriptions", lib.len(), descs.len());
        println!("{counts:?}");
        for p in lib.iter().step_by(53) {
            println!("{} [{} / {}] {:?} {:?} — {}", p.name, p.kind, p.subtype, p.styles, p.genres, p.description);
        }
    }
}
