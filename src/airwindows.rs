//! Rust port of Airwindows "Tape" (Chris Johnson): gentle tape saturation
//! ("UnBox" sin/asin band-limited drive), softened highs, a head-bump low-end
//! resonance and ADClip soft clipping, used here on the master output.
//!
//! Original: https://github.com/airwindows/airwindows
//! (plugins/LinuxVST/src/Tape). Copyright (c) 2016 airwindows.
//! Airwindows uses the MIT license; see THIRD_PARTY_NOTICES.md.
//!
//! Changes: translated to Rust, one struct per channel, fixed at the
//! plugin's default settings (Slam 0.5 = unity input gain, Bump 0.5); the
//! floating-point dither at the end is omitted.

#[derive(Clone, Copy, Default)]
struct Biquad {
    c: [f64; 9],
}

impl Biquad {
    /// Band-pass as set up in TapeProc.cpp (c[3] stays 0).
    fn bandpass(freq: f64, q: f64) -> Self {
        let mut c = [0.0; 9];
        c[0] = freq;
        c[1] = q;
        let k = (std::f64::consts::PI * freq).tan();
        let norm = 1.0 / (1.0 + k / q + k * k);
        c[2] = k / q * norm;
        c[4] = -c[2];
        c[5] = 2.0 * (k * k - 1.0) * norm;
        c[6] = (1.0 - k / q + k * k) * norm;
        Biquad { c }
    }
    /// The "interleaved biquad" step: sin in, filter, clamp, asin out.
    #[inline]
    fn sin_asin(&mut self, x: f64) -> f64 {
        let c = &mut self.c;
        let t = (x * c[2]) + c[7];
        c[7] = (x * c[3]) - (t * c[5]) + c[8];
        c[8] = (x * c[4]) - (t * c[6]);
        t.clamp(-1.0, 1.0).asin()
    }
}

#[derive(Clone, Copy, Default)]
pub struct TapeChannel {
    mid_roller: [f64; 2],
    head_bump: [f64; 2],
    bump_bq: [Biquad; 2],
    tone_bq: [Biquad; 2],
    last: f64,
    flip: bool,
    roll_amount: f64,
    head_bump_freq: f64,
}

const SOFTNESS: f64 = 0.618033988749894848204586;
const BUMP_GAIN: f64 = 0.05; // B = 0.5
const INPUT_GAIN: f64 = 1.0; // A = 0.5

impl TapeChannel {
    pub fn new(sr: f32) -> Self {
        let overall = sr as f64 / 44100.0;
        TapeChannel {
            roll_amount: (1.0 - SOFTNESS) / overall,
            head_bump_freq: 0.12 / overall,
            bump_bq: [Biquad::bandpass(0.0072 / overall, 0.0009); 2],
            tone_bq: [Biquad::bandpass(0.032 / overall, 0.0007); 2],
            ..Default::default()
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let mut input = x as f64;
        if input.abs() < 1.18e-23 {
            input = 0.0;
        }
        let dry = input;
        let i = if self.flip { 0 } else { 1 };
        self.mid_roller[i] = self.mid_roller[i] * (1.0 - self.roll_amount) + input * self.roll_amount;
        let highs = input - self.mid_roller[i];

        let mut hb = self.head_bump[i] + input * 0.05;
        hb -= hb * hb * hb * self.head_bump_freq;
        hb = hb.sin();
        self.head_bump[i] = self.bump_bq[i].sin_asin(hb);

        input = self.tone_bq[i].sin_asin(input.sin());
        self.flip = !self.flip;

        let ground = dry - input; // UnBox
        input *= INPUT_GAIN;

        let soften = 1.0 - (highs.abs() * std::f64::consts::FRAC_PI_2).min(std::f64::consts::FRAC_PI_2).cos();
        if highs > 0.0 {
            input -= soften;
        } else if highs < 0.0 {
            input += soften;
        }

        input = input.clamp(-1.2533141373155, 1.2533141373155);
        let a = input.abs();
        input = (input * a).sin() / if a == 0.0 { 1.0 } else { a };

        let suppress = (1.0 - input.abs()) * 0.00013;
        for hb in self.head_bump.iter_mut() {
            if *hb > suppress {
                *hb -= suppress;
            }
            if *hb < -suppress {
                *hb += suppress;
            }
        }

        input += ground;
        input += (self.head_bump[0] + self.head_bump[1]) * BUMP_GAIN;

        // ADClip
        if self.last >= 0.99 {
            self.last = if input < 0.99 { 0.99 * SOFTNESS + input * (1.0 - SOFTNESS) } else { 0.99 };
        }
        if self.last <= -0.99 {
            self.last = if input > -0.99 { -0.99 * SOFTNESS + input * (1.0 - SOFTNESS) } else { -0.99 };
        }
        if input > 0.99 {
            input = if self.last < 0.99 { 0.99 * SOFTNESS + self.last * (1.0 - SOFTNESS) } else { 0.99 };
        }
        if input < -0.99 {
            input = if self.last > -0.99 { -0.99 * SOFTNESS + self.last * (1.0 - SOFTNESS) } else { -0.99 };
        }
        self.last = input;
        input.clamp(-0.99, 0.99) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(amp: f32) -> (f32, f32, f32) {
        let mut t = TapeChannel::new(48000.0);
        let (mut pk, mut si, mut so) = (0.0f32, 0.0f32, 0.0f32);
        for n in 0..48000 {
            let x = amp * (n as f32 * 440.0 / 48000.0 * std::f32::consts::TAU).sin();
            let y = t.process(x);
            assert!(y.is_finite());
            if n > 4800 {
                pk = pk.max(y.abs());
                si += x * x;
                so += y * y;
            }
        }
        (pk, si, so)
    }

    /// Quiet material passes at about unity; loud material is soft-clipped.
    #[test]
    fn tape_is_near_unity_and_clips_softly() {
        let (_, si, so) = run(0.2);
        let db = 10.0 * (so / si).log10();
        assert!(db.abs() < 1.5, "gain at -14 dBFS: {db:.2} dB");
        let (pk, _, _) = run(1.5);
        assert!(pk <= 0.99 + 1e-6, "peak {pk}");
    }
}
