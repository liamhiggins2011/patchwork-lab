//! Six-operator FM voice ported from Google's "music-synthesizer-for-android"
//! (msfa) engine: fm_core.cc (the 32 DX7 algorithm routings), fm_op_kernel.cc
//! (operator with self-feedback), env.cc (four-rate/four-level envelope) and
//! dx7note.cc (output-level, velocity and rate scaling).
//!
//! Original: https://github.com/google/music-synthesizer-for-android
//! Copyright 2012 Google Inc. Licensed under the Apache License, Version 2.0;
//! see THIRD_PARTY_NOTICES.md and LICENSES/Apache-2.0.txt.
//!
//! Changes from the original: translated from C++ to Rust; the integer
//! envelope and level maths are kept, but oscillators run in floating point
//! (f32 phase in cycles, std sine) instead of fixed-point lookup tables;
//! gains are interpolated per sample; the envelope clock is rescaled to the
//! host sample rate; patches are built from Patchwork Lab's own parameters
//! rather than loaded from DX7 sysex data.

use std::f32::consts::TAU;

const LG_N: i32 = 6; // msfa block size 64
const ENV_RATE_HZ: f32 = 44100.0; // envelope timing reference

/// Operator flags from fm_core.cc.
const OUT_BUS_ADD: u8 = 1 << 2;
const FB_IN: u8 = 1 << 6;
const FB_OUT: u8 = 1 << 7;

/// The 32 DX7 algorithms, operator order OP6..OP1 (fm_core.cc).
pub const ALGORITHMS: [[u8; 6]; 32] = [
    [0xc1, 0x11, 0x11, 0x14, 0x01, 0x14],
    [0x01, 0x11, 0x11, 0x14, 0xc1, 0x14],
    [0xc1, 0x11, 0x14, 0x01, 0x11, 0x14],
    [0x41, 0x11, 0x94, 0x01, 0x11, 0x14],
    [0xc1, 0x14, 0x01, 0x14, 0x01, 0x14],
    [0x41, 0x94, 0x01, 0x14, 0x01, 0x14],
    [0xc1, 0x11, 0x05, 0x14, 0x01, 0x14],
    [0x01, 0x11, 0xc5, 0x14, 0x01, 0x14],
    [0x01, 0x11, 0x05, 0x14, 0xc1, 0x14],
    [0x01, 0x05, 0x14, 0xc1, 0x11, 0x14],
    [0xc1, 0x05, 0x14, 0x01, 0x11, 0x14],
    [0x01, 0x05, 0x05, 0x14, 0xc1, 0x14],
    [0xc1, 0x05, 0x05, 0x14, 0x01, 0x14],
    [0xc1, 0x05, 0x11, 0x14, 0x01, 0x14],
    [0x01, 0x05, 0x11, 0x14, 0xc1, 0x14],
    [0xc1, 0x11, 0x02, 0x25, 0x05, 0x14],
    [0x01, 0x11, 0x02, 0x25, 0xc5, 0x14],
    [0x01, 0x11, 0x11, 0xc5, 0x05, 0x14],
    [0xc1, 0x14, 0x14, 0x01, 0x11, 0x14],
    [0x01, 0x05, 0x14, 0xc1, 0x14, 0x14],
    [0x01, 0x14, 0x14, 0xc1, 0x14, 0x14],
    [0xc1, 0x14, 0x14, 0x14, 0x01, 0x14],
    [0xc1, 0x14, 0x14, 0x01, 0x14, 0x04],
    [0xc1, 0x14, 0x14, 0x14, 0x04, 0x04],
    [0xc1, 0x14, 0x14, 0x04, 0x04, 0x04],
    [0xc1, 0x05, 0x14, 0x01, 0x14, 0x04],
    [0x01, 0x05, 0x14, 0xc1, 0x14, 0x04],
    [0x04, 0xc1, 0x11, 0x14, 0x01, 0x14],
    [0xc1, 0x14, 0x01, 0x14, 0x04, 0x04],
    [0x04, 0xc1, 0x11, 0x14, 0x04, 0x04],
    [0xc1, 0x14, 0x04, 0x04, 0x04, 0x04],
    [0xc4, 0x04, 0x04, 0x04, 0x04, 0x04],
];

const LEVEL_LUT: [i32; 20] = [0, 5, 9, 13, 17, 20, 23, 25, 27, 29, 31, 33, 35, 37, 39, 41, 42, 43, 45, 46];

/// Env::scaleoutlevel
pub fn scale_out_level(l: i32) -> i32 {
    if l >= 20 {
        28 + l
    } else {
        LEVEL_LUT[l.clamp(0, 19) as usize]
    }
}

const VELOCITY_DATA: [i32; 64] = [
    0, 70, 86, 97, 106, 114, 121, 126, 132, 138, 142, 148, 152, 156, 160, 163, 166, 170, 173, 174, 178, 181, 184, 186, 189, 190, 194, 196,
    198, 200, 202, 205, 206, 209, 211, 214, 216, 218, 220, 222, 224, 225, 227, 229, 230, 232, 233, 235, 237, 238, 240, 241, 242, 243, 244,
    246, 246, 248, 249, 250, 251, 252, 253, 254,
];

/// dx7note.cc ScaleVelocity
fn scale_velocity(velocity: i32, sensitivity: i32) -> i32 {
    let v = VELOCITY_DATA[(velocity.clamp(0, 127) >> 1) as usize] - 239;
    ((sensitivity * v + 7) >> 3) << 4
}

/// dx7note.cc ScaleRate
fn scale_rate(midinote: i32, sensitivity: i32) -> i32 {
    let x = (midinote / 3 - 7).clamp(0, 31);
    (sensitivity * x) >> 3
}

/// env.cc Env, kept in its original integer form.
#[derive(Clone, Copy, Default)]
struct Env {
    rates: [i32; 4],
    levels: [i32; 4],
    outlevel: i32,
    rate_scaling: i32,
    level: i32,
    target: i32,
    rising: bool,
    ix: i32,
    inc: i32,
    down: bool,
}

impl Env {
    fn init(&mut self, r: [i32; 4], l: [i32; 4], outlevel: i32, rate_scaling: i32) {
        self.rates = r;
        self.levels = l;
        self.outlevel = outlevel;
        self.rate_scaling = rate_scaling;
        self.level = 0;
        self.down = true;
        self.advance(0);
    }
    fn advance(&mut self, ix: i32) {
        self.ix = ix;
        if ix < 4 {
            let newlevel = self.levels[ix as usize];
            let mut actual = scale_out_level(newlevel) >> 1;
            actual = (actual << 6) + self.outlevel - 4256;
            actual = actual.max(16);
            self.target = actual << 16;
            self.rising = self.target > self.level;
            let mut qrate = (self.rates[ix as usize] * 41) >> 6;
            qrate += self.rate_scaling;
            qrate = qrate.min(63);
            self.inc = (4 + (qrate & 3)) << (2 + LG_N + (qrate >> 2));
        }
    }
    fn keydown(&mut self, d: bool) {
        if self.down != d {
            self.down = d;
            self.advance(if d { 0 } else { 3 });
        }
    }
    fn getsample(&mut self) -> i32 {
        if self.ix < 3 || (self.ix < 4 && !self.down) {
            if self.rising {
                const JUMP: i32 = 1716;
                if self.level < (JUMP << 16) {
                    self.level = JUMP << 16;
                }
                let step = (((17i64 << 24) - self.level as i64) >> 24) * self.inc as i64;
                self.level = (self.level as i64 + step).min(i32::MAX as i64) as i32;
                if self.level >= self.target {
                    self.level = self.target;
                    self.advance(self.ix + 1);
                }
            } else {
                self.level -= self.inc;
                if self.level <= self.target {
                    self.level = self.target;
                    self.advance(self.ix + 1);
                }
            }
        }
        self.level
    }
}

/// One operator's settings, in DX7 units where it matters.
#[derive(Clone, Copy, Default)]
pub struct OpSpec {
    /// frequency ratio to the note
    pub ratio: f32,
    /// detune in cents
    pub cents: f32,
    /// output level 0..99
    pub level: i32,
    pub rates: [i32; 4],
    pub levels: [i32; 4],
    /// key velocity sensitivity 0..7
    pub vel_sens: i32,
    /// keyboard rate scaling 0..7
    pub rate_scale: i32,
}

#[derive(Clone, Copy, Default)]
pub struct VoiceSpec {
    /// 0-based algorithm (DX7 algorithm number - 1)
    pub algorithm: usize,
    /// feedback 0..7
    pub feedback: i32,
    /// operators in DX7 order OP1..OP6
    pub ops: [OpSpec; 6],
}

/// A sounding FM note.
#[derive(Clone, Copy, Default)]
pub struct Dx7Voice {
    env: [Env; 6],
    ratio: [f32; 6],
    phase: [f32; 6],
    gain: [f32; 6],
    dgain: [f32; 6],
    algorithm: usize,
    fb_shift: i32,
    fb: [f32; 2],
    clock: f32,
    period: f32,
    out_gain: f32,
}

#[inline]
fn exp2_gain(level: i32) -> f32 {
    // Exp2::lookup(level - (14 << 24)) in Q24, as a float
    ((level as f32) / (1u32 << 24) as f32 - 14.0).exp2()
}

impl Dx7Voice {
    /// Dx7Note::init. `spec.ops` is OP1..OP6; internally stored OP6..OP1
    /// to match the algorithm tables.
    pub fn init(&mut self, spec: &VoiceSpec, midinote: i32, velocity: i32, sr: f32) {
        for k in 0..6 {
            let op = &spec.ops[5 - k];
            let mut outlevel = scale_out_level(op.level.clamp(0, 99));
            outlevel = outlevel.min(127) << 5;
            outlevel += scale_velocity(velocity, op.vel_sens);
            outlevel = outlevel.max(0);
            let rs = scale_rate(midinote, op.rate_scale);
            self.env[k].init(op.rates, op.levels, outlevel, rs);
            self.ratio[k] = op.ratio * (op.cents / 1200.0).exp2();
            self.phase[k] = 0.0;
            self.gain[k] = 0.0;
            self.dgain[k] = 0.0;
        }
        self.algorithm = spec.algorithm.min(31);
        self.fb_shift = if spec.feedback != 0 { 8 - spec.feedback.clamp(0, 7) } else { 16 };
        self.fb = [0.0; 2];
        self.period = (1 << LG_N) as f32 * sr / ENV_RATE_HZ;
        self.clock = self.period; // run the envelopes on the first sample
        // carriers are the operators that write to the output bus (bus 0)
        let carriers = ALGORITHMS[self.algorithm].iter().filter(|f| **f & 3 == 0).count();
        self.out_gain = 1.0 / (carriers.max(1) as f32).sqrt();
    }

    pub fn key_up(&mut self) {
        for e in self.env.iter_mut() {
            e.keydown(false);
        }
    }

    /// One output sample at fundamental `f` Hz (pitch bend/vibrato included).
    #[inline]
    pub fn next(&mut self, f: f32, sr: f32) -> f32 {
        self.clock += 1.0;
        if self.clock >= self.period {
            self.clock -= self.period;
            let n = self.period.max(1.0);
            for k in 0..6 {
                let target = exp2_gain(self.env[k].getsample());
                self.dgain[k] = (target - self.gain[k]) / n;
            }
        }
        // FmCore::compute for one sample
        let alg = ALGORITHMS[self.algorithm];
        let mut bus = [0.0f32; 3]; // [output, bus1, bus2]
        let mut has = [true, false, false];
        for k in 0..6 {
            self.gain[k] += self.dgain[k];
            let flags = alg[k];
            let mut add = flags & OUT_BUS_ADD != 0;
            let inbus = ((flags >> 4) & 3) as usize;
            let outbus = (flags & 3) as usize;
            let g = self.gain[k].max(0.0);
            self.phase[k] = (self.phase[k] + f * self.ratio[k] / sr).fract();
            if g < 1.0e-4 {
                if !add {
                    has[outbus] = false;
                }
                continue;
            }
            if !has[outbus] {
                add = false;
            }
            let modin = if inbus != 0 && has[inbus] { bus[inbus] } else { 0.0 };
            let y = if inbus == 0 || !has[inbus] {
                if flags & (FB_IN | FB_OUT) == (FB_IN | FB_OUT) && self.fb_shift < 16 {
                    // compute_fb: average of the last two outputs, scaled
                    // (y0 + y) >> (fb_shift + 1), with 1.0 = one cycle of phase
                    let scaled = (self.fb[0] + self.fb[1]) / (1u32 << (self.fb_shift + 1)) as f32;
                    let y = (TAU * (self.phase[k] + scaled)).sin() * g;
                    self.fb[0] = self.fb[1];
                    self.fb[1] = y;
                    y
                } else {
                    (TAU * self.phase[k]).sin() * g
                }
            } else {
                (TAU * (self.phase[k] + modin)).sin() * g
            };
            bus[outbus] = if add { bus[outbus] + y } else { y };
            has[outbus] = true;
        }
        bus[0] * self.out_gain
    }
}

/// Envelope rate (0..99) whose segment over `delta` DX level steps lasts
/// about `secs`. Built from the envelope's own increment formula.
pub fn rate_for_time(secs: f32, delta_steps: f32, rising: bool) -> i32 {
    let blocks = (secs.max(0.0005) * ENV_RATE_HZ) / (1 << LG_N) as f32;
    // one DX level step = 32 envelope units, << 16 in the level register
    let span = delta_steps.max(1.0) * 32.0 * 65536.0 / if rising { 6.0 } else { 1.0 };
    let want = span / blocks;
    let mut best = (0, f32::MAX);
    for rate in 0..=99 {
        let q = (rate * 41) >> 6;
        let inc = ((4 + (q & 3)) << (2 + LG_N + (q >> 2))) as f32;
        let err = (inc.ln() - want.ln()).abs();
        if err < best.1 {
            best = (rate, err);
        }
    }
    best.0
}

/// Output level (0..99) giving a modulation index of about `index` radians
/// at full envelope level.
pub fn level_for_index(index: f32) -> i32 {
    if index <= 0.0 {
        return 0;
    }
    // gain (cycles) = 2^(units/256 - 14), units = 32*s - 224 at L=99
    let cycles = index / TAU;
    let units = 256.0 * (14.0 + cycles.log2());
    let s = ((units + 224.0) / 32.0).round() as i32;
    if s >= 48 {
        (s - 28).clamp(0, 99)
    } else {
        LEVEL_LUT.iter().position(|&x| x >= s).unwrap_or(19) as i32
    }
}
