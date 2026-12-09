//! Rust port of selected sound models from Mutable Instruments Plaits
//! (analog bass drum, analog snare drum, 808-style hi-hat, modal resonator
//! voice and Karplus-Strong string voice) and the stmlib helpers they use.
//!
//! Original C++: https://github.com/pichenettes/eurorack (plaits/) and
//! https://github.com/pichenettes/stmlib (dsp/).
//! Copyright 2014-2016 Emilie Gillet. Licensed under the MIT License; the
//! full notice is in THIRD_PARTY_NOTICES.md. This port is a translation, not
//! an official Mutable Instruments release.
//!
//! Frequencies are normalised (cycles per sample). The originals assume a
//! 48 kHz rate; per-sample time constants here are rescaled to the real rate.

// ---------------------------------------------------------------- stmlib bits

#[inline]
pub fn semitones_to_ratio(s: f32) -> f32 {
    (s * (1.0 / 12.0)).exp2()
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    if x < -3.0 {
        -1.0
    } else if x > 3.0 {
        1.0
    } else {
        soft_limit(x)
    }
}

#[derive(Clone, Copy)]
enum Approx {
    Dirty,
    Fast,
    Accurate,
}

#[inline]
fn tan_approx(f: f32, a: Approx) -> f32 {
    use std::f32::consts::PI;
    match a {
        Approx::Dirty => f * (PI + 3.736e-01 * PI.powi(3) * f * f),
        Approx::Fast => {
            let f2 = f * f;
            f * (PI + f2 * (3.260e-01 * PI.powi(3) + 1.823e-01 * PI.powi(5) * f2))
        }
        Approx::Accurate => {
            let f2 = f * f;
            let (a, b, c, d, e) = (
                3.333314036e-01 * PI.powi(3),
                1.333923995e-01 * PI.powi(5),
                5.33740603e-02 * PI.powi(7),
                2.900525e-03 * PI.powi(9),
                9.5168091e-03 * PI.powi(11),
            );
            f * (PI + f2 * (a + f2 * (b + f2 * (c + f2 * (d + f2 * e)))))
        }
    }
}

/// stmlib::Svf: state-variable filter returning (lp, bp, hp).
#[derive(Clone, Copy, Default)]
struct Svf {
    g: f32,
    r: f32,
    h: f32,
    s1: f32,
    s2: f32,
}

impl Svf {
    fn set_f_q(&mut self, f: f32, resonance: f32, a: Approx) {
        self.g = tan_approx(f, a);
        self.r = 1.0 / resonance;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    #[inline]
    fn process(&mut self, x: f32) -> (f32, f32, f32) {
        let hp = (x - self.r * self.s1 - self.g * self.s1 - self.s2) * self.h;
        let bp = self.g * hp + self.s1;
        self.s1 = self.g * hp + bp;
        let lp = self.g * bp + self.s2;
        self.s2 = self.g * bp + lp;
        (lp, bp, hp)
    }
}

/// Small xorshift for the noise sources (stmlib::Random equivalent).
#[derive(Clone, Copy)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed.max(1))
    }
    #[inline]
    fn float(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Rescale a per-sample decay coefficient written for 48 kHz.
#[inline]
fn rate_coef(c: f32, sr: f32) -> f32 {
    c.powf(48000.0 / sr)
}

// ------------------------------------------------------------ analog bass drum

/// plaits::AnalogBassDrum (triggered mode): a bridged-T style resonator struck
/// by a pulse, with attack FM and self FM. Also good for toms at higher pitch.
#[derive(Clone, Copy, Default)]
pub struct AnalogBassDrum {
    sr: f32,
    pulse_remaining: i32,
    fm_pulse_remaining: i32,
    pulse: f32,
    pulse_height: f32,
    pulse_lp: f32,
    fm_pulse_lp: f32,
    retrig_pulse: f32,
    lp_out: f32,
    tone_lp: f32,
    resonator: Svf,
    // parameters latched at trigger
    f0: f32,
    q: f32,
    tone_f: f32,
    exciter_leak: f32,
    attack_fm: f32,
    self_fm: f32,
    fm_pulse_len: i32,
}

impl AnalogBassDrum {
    #[inline]
    fn diode(x: f32) -> f32 {
        if x >= 0.0 {
            x
        } else {
            let x = x * 2.0;
            0.7 * x / (1.0 + x.abs())
        }
    }

    /// f0 in cycles/sample; tone, decay, attack_fm, self_fm in 0..1.
    pub fn trigger(&mut self, sr: f32, accent: f32, f0: f32, tone: f32, decay: f32, attack_fm: f32, self_fm: f32) {
        self.sr = sr;
        self.f0 = f0;
        self.q = 1500.0 * semitones_to_ratio(decay * 80.0);
        self.tone_f = (4.0 * f0 * semitones_to_ratio(tone * 108.0)).min(1.0);
        self.exciter_leak = 0.08 * (tone + 0.25);
        self.attack_fm = attack_fm;
        self.self_fm = self_fm;
        self.pulse_remaining = (1.0e-3 * sr) as i32;
        self.fm_pulse_len = (6.0e-3 * sr) as i32;
        self.fm_pulse_remaining = self.fm_pulse_len;
        self.pulse_height = 3.0 + 7.0 * accent;
        self.lp_out = 0.0;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let sr = self.sr.max(1.0);
        let pulse_decay = 1.0 - 1.0 / (0.2e-3 * sr);
        let pulse_filter = 1.0 / (0.1e-3 * sr);
        let retrig_decay = 1.0 - 1.0 / (0.05 * sr);
        let scale = 0.001 / self.f0.max(1e-6);

        let mut pulse;
        if self.pulse_remaining > 0 {
            self.pulse_remaining -= 1;
            pulse = if self.pulse_remaining > 0 { self.pulse_height } else { self.pulse_height - 1.0 };
            self.pulse = pulse;
        } else {
            self.pulse *= pulse_decay;
            pulse = self.pulse;
        }
        self.pulse_lp += pulse_filter * (pulse - self.pulse_lp);
        pulse = Self::diode((pulse - self.pulse_lp) + pulse * 0.044);

        let mut fm_pulse = 0.0;
        if self.fm_pulse_remaining > 0 {
            self.fm_pulse_remaining -= 1;
            fm_pulse = 1.0;
            self.retrig_pulse = if self.fm_pulse_remaining > 0 { 0.0 } else { -0.8 };
        } else {
            self.retrig_pulse *= retrig_decay;
        }
        self.fm_pulse_lp += pulse_filter * (fm_pulse - self.fm_pulse_lp);

        let punch = 0.7 + Self::diode(10.0 * self.lp_out - 1.0);
        let attack_fm = self.fm_pulse_lp * 1.7 * self.attack_fm;
        let self_fm = punch * 0.08 * self.self_fm;
        let f = (self.f0 * (1.0 + attack_fm + self_fm)).clamp(0.0, 0.4);

        self.resonator.set_f_q(f, 1.0 + self.q * f, Approx::Dirty);
        let (lp, bp, _) = self.resonator.process((pulse - self.retrig_pulse * 0.2) * scale);
        self.lp_out = lp;
        self.tone_lp += self.tone_f * (pulse * self.exciter_leak + bp - self.tone_lp);
        self.tone_lp
    }
}

// ----------------------------------------------------------- analog snare drum

const SNARE_MODES: usize = 5;

/// plaits::AnalogSnareDrum (triggered mode): five tuned shell modes plus a
/// band-passed noise "snappy" component.
#[derive(Clone, Copy, Default)]
pub struct AnalogSnareDrum {
    sr: f32,
    pulse_remaining: i32,
    pulse: f32,
    pulse_height: f32,
    pulse_lp: f32,
    noise_envelope: f32,
    resonators: [Svf; SNARE_MODES],
    noise_filter: Svf,
    gain: [f32; SNARE_MODES],
    noise_env_decay: f32,
    exciter_leak: f32,
    snappy: f32,
}

impl AnalogSnareDrum {
    pub fn trigger(&mut self, sr: f32, accent: f32, f0: f32, tone: f32, decay: f32, snappy: f32) {
        self.sr = sr;
        let decay_xt = decay * (1.0 + decay * (decay - 1.0));
        let q = 2000.0 * semitones_to_ratio(decay_xt * 84.0);
        self.noise_env_decay = rate_coef(1.0 - 0.0017 * semitones_to_ratio(-decay * (50.0 + snappy * 10.0)), sr);
        self.exciter_leak = snappy * (2.0 - snappy) * 0.1;
        self.snappy = (snappy * 1.1 - 0.05).clamp(0.0, 1.0);
        self.pulse_remaining = (1.0e-3 * sr) as i32;
        self.pulse_height = 3.0 + 7.0 * accent;
        self.noise_envelope = 2.0;

        const MODE_F: [f32; SNARE_MODES] = [1.00, 2.00, 3.18, 4.16, 5.62];
        for i in 0..SNARE_MODES {
            let f = (f0 * MODE_F[i]).min(0.499);
            self.resonators[i].set_f_q(f, 1.0 + f * if i == 0 { q } else { q * 0.25 }, Approx::Fast);
        }
        let mut tone = tone;
        if tone < 0.666667 {
            // 808-style (2 modes)
            tone *= 1.5;
            self.gain = [1.5 + (1.0 - tone) * (1.0 - tone) * 4.5, 2.0 * tone + 0.15, 0.0, 0.0, 0.0];
        } else {
            tone = (tone - 0.666667) * 3.0;
            self.gain[0] = 1.5 - tone * 0.5;
            self.gain[1] = 2.15 - tone * 0.7;
            for i in 2..SNARE_MODES {
                self.gain[i] = tone;
                tone *= tone;
            }
        }
        let f_noise = (f0 * 16.0).clamp(0.0, 0.499);
        self.noise_filter.set_f_q(f_noise, 1.0 + f_noise * 1.5, Approx::Fast);
    }

    #[inline]
    pub fn next(&mut self, rng: &mut Rng) -> f32 {
        let pulse_decay = 1.0 - 1.0 / (0.1e-3 * self.sr.max(1.0));
        let pulse;
        if self.pulse_remaining > 0 {
            self.pulse_remaining -= 1;
            pulse = if self.pulse_remaining > 0 { self.pulse_height } else { self.pulse_height - 1.0 };
            self.pulse = pulse;
        } else {
            self.pulse *= pulse_decay;
            pulse = self.pulse;
        }
        self.pulse_lp += 0.75 * (pulse - self.pulse_lp);
        let mut shell = 0.0;
        for i in 0..SNARE_MODES {
            let excitation = if i == 0 { (pulse - self.pulse_lp) + 0.006 * pulse } else { 0.026 * pulse };
            let (_, bp, _) = self.resonators[i].process(excitation);
            shell += self.gain[i] * (bp + excitation * self.exciter_leak);
        }
        let shell = soft_clip(shell);
        let mut noise = (2.0 * rng.float() - 1.0).max(0.0);
        self.noise_envelope *= self.noise_env_decay;
        noise *= self.noise_envelope * self.snappy * 2.0;
        let (_, noise, _) = self.noise_filter.process(noise);
        noise + shell * (1.0 - self.snappy)
    }
}

// ------------------------------------------------- band-limited oscillator

/// plaits::Oscillator, square and saw shapes (polyBLEP, no external FM).
#[derive(Clone, Copy)]
struct BlepOsc {
    phase: f32,
    next_sample: f32,
    high: bool,
}

impl Default for BlepOsc {
    fn default() -> Self {
        BlepOsc { phase: 0.5, next_sample: 0.0, high: true }
    }
}

#[inline]
fn this_blep(t: f32) -> f32 {
    0.5 * t * t
}
#[inline]
fn next_blep(t: f32) -> f32 {
    let t = 1.0 - t;
    -0.5 * t * t
}

impl BlepOsc {
    #[inline]
    fn saw(&mut self, f: f32) -> f32 {
        let f = f.clamp(0.000001, 0.25);
        let mut this = self.next_sample;
        let mut next = 0.0;
        self.phase += f;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let t = self.phase / f;
            this -= this_blep(t);
            next -= next_blep(t);
        }
        next += self.phase;
        self.next_sample = next;
        2.0 * this - 1.0
    }
    #[inline]
    fn square(&mut self, f: f32) -> f32 {
        let f = f.clamp(0.000001, 0.25);
        let pw = 0.5f32.clamp(f * 2.0, 1.0 - 2.0 * f);
        let mut this = self.next_sample;
        let mut next = 0.0;
        self.phase += f;
        if self.high ^ (self.phase >= pw) {
            let t = (self.phase - pw) / f;
            this += this_blep(t);
            next += next_blep(t);
            self.high = self.phase >= pw;
        }
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let t = self.phase / f;
            this -= this_blep(t);
            next -= next_blep(t);
            self.high = false;
        }
        next += if self.phase < pw { 0.0 } else { 1.0 };
        self.next_sample = next;
        2.0 * this - 1.0
    }
}

// --------------------------------------------------------------------- hi-hat

/// plaits::HiHat in its two configurations from HiHatEngine:
/// - `ring = false`: HiHat<SquareNoise, SwingVCA, resonance, single-stage>,
///   six detuned square oscillators through a swing VCA (808 style);
/// - `ring = true`: HiHat<RingModNoise, LinearVCA, no resonance, two-stage>,
///   three ring-modulated square x saw pairs with a two-stage decay.
#[derive(Clone, Copy, Default)]
pub struct HiHat {
    ring: bool,
    osc: [BlepOsc; 6],
    ring_f: [f32; 6],
    phase: [u32; 6],
    increment: [u32; 6],
    envelope: f32,
    env_decay: f32,
    cut_decay: f32,
    noise_clock: f32,
    noise_sample: f32,
    noise_f: f32,
    noisiness: f32,
    color: Svf,
    hpf: Svf,
}

impl HiHat {
    pub fn trigger(&mut self, sr: f32, accent: f32, f0: f32, tone: f32, decay: f32, noisiness: f32, ring: bool) {
        self.ring = ring;
        if ring {
            // RingModNoise: pair frequencies from the 808-style circuit
            let ratio = 2.0 * f0 / (0.01 + 2.0 * f0);
            let hz = [200.0, 7530.0, 510.0, 8075.0, 730.0, 10500.0];
            for i in 0..6 {
                self.ring_f[i] = hz[i] / sr * ratio;
            }
        } else {
            const RATIOS: [f32; 6] = [1.0, 1.304, 1.466, 1.787, 1.932, 2.536];
            for i in 0..6 {
                let f = (2.0 * f0 * RATIOS[i]).min(0.499);
                self.increment[i] = (f * 4294967296.0) as u32;
            }
        }
        self.env_decay = rate_coef(1.0 - 0.003 * semitones_to_ratio(-decay * 84.0), sr);
        self.cut_decay = rate_coef(1.0 - 0.0025 * semitones_to_ratio(-decay * 36.0), sr);
        self.envelope = (1.5 + 0.5 * (1.0 - decay)) * (0.3 + 0.7 * accent);
        let cutoff = (150.0 / sr * semitones_to_ratio(tone * 72.0)).clamp(0.0, 16000.0 / sr);
        self.color.set_f_q(cutoff, if ring { 1.0 } else { 3.0 + 3.0 * tone }, Approx::Accurate);
        self.hpf.set_f_q(cutoff, 0.5, Approx::Accurate);
        let n2 = noisiness * noisiness;
        self.noisiness = n2;
        self.noise_f = (f0 * (16.0 + 16.0 * (1.0 - n2))).clamp(0.0, 0.5);
    }

    #[inline]
    pub fn next(&mut self, rng: &mut Rng) -> f32 {
        let src = if self.ring {
            let mut m = 0.0;
            for p in 0..3 {
                let a = self.osc[2 * p].square(self.ring_f[2 * p]);
                let b = self.osc[2 * p + 1].saw(self.ring_f[2 * p + 1]);
                m += a * b;
            }
            m
        } else {
            let mut n = 0u32;
            for i in 0..6 {
                self.phase[i] = self.phase[i].wrapping_add(self.increment[i]);
                n += self.phase[i] >> 31;
            }
            0.33 * n as f32 - 1.0
        };
        let (_, mut out, _) = self.color.process(src);
        self.noise_clock += self.noise_f;
        if self.noise_clock >= 1.0 {
            self.noise_clock -= 1.0;
            self.noise_sample = rng.float() - 0.5;
        }
        out += self.noisiness * (self.noise_sample - out);
        let out = if self.ring {
            // two-stage envelope, linear VCA
            self.envelope *= if self.envelope > 0.5 { self.env_decay } else { self.cut_decay };
            out * self.envelope
        } else {
            self.envelope *= self.env_decay;
            // swing VCA
            let mut s = out * if out > 0.0 { 4.0 } else { 0.1 };
            s = s / (1.0 + s.abs());
            (s + 0.1) * self.envelope
        };
        self.hpf.process(out).2
    }
}

// -------------------------------------------- kit voices built from these parts
//
// Plaits has no clap or cowbell model. These two are Patchwork Lab's own
// designs, assembled from the ported stmlib filter and Plaits oscillator.

/// Hand clap: four quick noise bursts then a tail, through a band-pass.
#[derive(Clone, Copy, Default)]
pub struct Clap {
    t: f32,
    dt: f32,
    tail_rate: f32,
    bp: Svf,
}

impl Clap {
    pub fn trigger(&mut self, sr: f32, decay_scale: f32) {
        self.t = 0.0;
        self.dt = 1.0 / sr;
        self.tail_rate = 12.0 / decay_scale.max(0.1);
        self.bp = Svf::default();
        self.bp.set_f_q(1100.0 / sr, 2.2, Approx::Accurate);
    }
    #[inline]
    pub fn next(&mut self, rng: &mut Rng) -> f32 {
        let t = self.t;
        self.t += self.dt;
        let mut burst = 0.0;
        for o in [0.0f32, 0.011, 0.022, 0.033] {
            if t >= o {
                burst += (-(t - o) * 180.0).exp();
            }
        }
        let env = burst * 0.6 + (-t * self.tail_rate).exp() * 0.5;
        let (_, bp, _) = self.bp.process(2.0 * rng.float() - 1.0);
        bp * env
    }
}

/// Cowbell: two band-limited square waves (540 Hz and 800 Hz, the classic
/// drum-machine pair) through a band-pass, with a fast drop then a ring.
#[derive(Clone, Copy, Default)]
pub struct Cowbell {
    osc: [BlepOsc; 2],
    f: [f32; 2],
    t: f32,
    dt: f32,
    ring_rate: f32,
    bp: Svf,
}

impl Cowbell {
    pub fn trigger(&mut self, sr: f32, decay_scale: f32) {
        self.osc = [BlepOsc::default(); 2];
        self.f = [540.0 / sr, 800.0 / sr];
        self.t = 0.0;
        self.dt = 1.0 / sr;
        self.ring_rate = 9.0 / decay_scale.max(0.1);
        self.bp = Svf::default();
        self.bp.set_f_q(900.0 / sr, 1.5, Approx::Accurate);
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        let t = self.t;
        self.t += self.dt;
        let x = self.osc[0].square(self.f[0]) + self.osc[1].square(self.f[1]);
        let env = 0.6 * (-t * 60.0).exp() + 0.4 * (-t * self.ring_rate).exp();
        let (_, bp, _) = self.bp.process(x);
        bp * env
    }
}

// ------------------------------------------------------------- modal resonator

const MAX_MODES: usize = 24;

const LUT_STIFFNESS: [f32; 65] = [
    -6.250000000e-02, -5.859375000e-02, -5.468750000e-02, -5.078125000e-02,
    -4.687500000e-02, -4.296875000e-02, -3.906250000e-02, -3.515625000e-02,
    -3.125000000e-02, -2.734375000e-02, -2.343750000e-02, -1.953125000e-02,
    -1.562500000e-02, -1.171875000e-02, -7.812500000e-03, -3.906250000e-03,
    0.000000000e+00, 0.000000000e+00, 0.000000000e+00, 0.000000000e+00,
    1.009582073e-03, 2.416076364e-03, 4.002252878e-03, 5.791066350e-03,
    7.808404022e-03, 1.008346028e-02, 1.264915914e-02, 1.554263074e-02,
    1.880574864e-02, 2.248573583e-02, 2.663584813e-02, 3.131614488e-02,
    3.659435812e-02, 4.254687278e-02, 4.925983210e-02, 5.683038428e-02,
    6.536808837e-02, 7.499649981e-02, 8.585495846e-02, 9.810060511e-02,
    1.119106556e-01, 1.274849653e-01, 1.450489216e-01, 1.648567056e-01,
    1.871949702e-01, 2.123869891e-01, 2.407973346e-01, 2.728371538e-01,
    3.089701187e-01, 3.497191360e-01, 3.956739150e-01, 4.474995013e-01,
    5.059459012e-01, 5.718589358e-01, 6.461924814e-01, 7.300222738e-01,
    8.245614757e-01, 9.311782340e-01, 1.000037649e+00, 1.005639154e+00,
    1.048005353e+00, 1.183990632e+00, 1.457101344e+00, 2.000000000e+00,
    2.000000000e+00,
];

#[inline]
fn interpolate(table: &[f32], index: f32, size: f32) -> f32 {
    let i = (index * size).max(0.0);
    let n = (i as usize).min(table.len() - 2);
    let fr = (i - n as f32).min(1.0);
    table[n] + (table[n + 1] - table[n]) * fr
}

/// plaits::ModalVoice (triggered mode): an impulse through a low-pass
/// "mallet" filter striking a bank of 24 tuned band-pass modes.
/// `structure` morphs from inharmonic (bars, bells) through harmonic to
/// stretched partials; `brightness` sets the strike; `damping` the ring time.
#[derive(Clone, Copy)]
pub struct ModalVoice {
    excitation: Svf,
    modes: [Svf; MAX_MODES],
    mode_amp: [f32; MAX_MODES],
    mode_gain: [f32; MAX_MODES],
    pending: f32,
}

impl Default for ModalVoice {
    fn default() -> Self {
        // Resonator::Init(position = 0.015): mode amplitudes from the
        // approximate cosine oscillator, as in stmlib.
        let mut amp = [0.0; MAX_MODES];
        let mut freq = 0.015f32;
        let mut sign = 16.0;
        freq -= 0.25;
        if freq < 0.0 {
            freq = -freq;
        } else if freq > 0.5 {
            freq -= 0.5;
        } else {
            sign = -16.0;
        }
        let coef = sign * freq * (1.0 - 2.0 * freq);
        let (mut y1, mut y0) = (coef * 0.25, 0.5f32);
        for a in amp.iter_mut() {
            let t = y0;
            y0 = coef * y0 - y1;
            y1 = t;
            *a = (t + 0.5) * 0.25;
        }
        ModalVoice { excitation: Svf::default(), modes: [Svf::default(); MAX_MODES], mode_amp: amp, mode_gain: [0.0; MAX_MODES], pending: 0.0 }
    }
}

impl ModalVoice {
    pub fn trigger(&mut self, accent: f32, f0: f32, structure: f32, brightness: f32, damping: f32) {
        let brightness = brightness + 0.25 * accent * (1.0 - brightness);
        let damping = damping + 0.25 * accent * (1.0 - damping);
        let f = 2.0 * f0;
        let cutoff = (f * semitones_to_ratio((brightness * (2.0 - brightness) - 0.5) * 60.0)).min(0.499);
        let attenuation = 1.0 - damping * 0.5;
        let amplitude = (0.12 + 0.08 * accent) * attenuation;
        self.pending = amplitude * semitones_to_ratio(cutoff * cutoff * 24.0) / cutoff.max(1e-5);
        self.excitation.set_f_q(cutoff, 1.5, Approx::Dirty);

        // Resonator::Process coefficient setup
        let mut stiffness = interpolate(&LUT_STIFFNESS, structure, 64.0);
        let mut comp = 1.0;
        {
            let mut st = stiffness;
            for _ in 0..2 {
                comp += st;
                st *= if st < 0.0 { 0.93 } else { 0.98 };
            }
        }
        let f0 = f0 / comp;
        let mut harmonic = f0;
        let mut stretch = 1.0;
        let q_sqrt = semitones_to_ratio(damping * 79.7);
        let mut q = 500.0 * q_sqrt * q_sqrt;
        let mut b = brightness * (1.0 - structure * 0.3);
        b *= 1.0 - damping * 0.3;
        let q_loss = b * (2.0 - b) * 0.85 + 0.15;
        for i in 0..MAX_MODES {
            let mf = (harmonic * stretch).min(0.499);
            self.modes[i].set_f_q(mf, 1.0 + mf * q, Approx::Fast);
            self.mode_gain[i] = self.mode_amp[i] * (1.0 - mf * 2.0);
            stretch += stiffness;
            stiffness *= if stiffness < 0.0 { 0.93 } else { 0.98 };
            harmonic += f0;
            q *= q_loss;
        }
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let x = std::mem::take(&mut self.pending);
        let (ex, _, _) = self.excitation.process(x);
        let mut out = 0.0;
        for i in 0..MAX_MODES {
            let (_, bp, _) = self.modes[i].process(ex);
            out += self.mode_gain[i] * bp;
        }
        out
    }
}

// --------------------------------------------------------------------- string

const STRING_LEN: usize = 1024;
const STRETCH_LEN: usize = STRING_LEN / 4;
/// One buffer holds the string delay line followed by the dispersion allpass.
const STRING_BUF: usize = STRING_LEN + STRETCH_LEN;

const LUT_SVF_SHIFT: [f32; 257] = [
    7.500000000e-01, 7.591880421e-01, 7.683455389e-01, 7.774424499e-01, 7.864497239e-01, 7.953397451e-01, 8.040867240e-01, 8.126670211e-01,
    8.210593968e-01, 8.292451828e-01, 8.372083767e-01, 8.449356653e-01, 8.524163823e-01, 8.596424124e-01, 8.666080494e-01, 8.733098228e-01,
    8.797462999e-01, 8.859178746e-01, 8.918265520e-01, 8.974757332e-01, 9.028700082e-01, 9.080149595e-01, 9.129169800e-01, 9.175831064e-01,
    9.220208696e-01, 9.262381615e-01, 9.302431183e-01, 9.340440198e-01, 9.376492031e-01, 9.410669892e-01, 9.443056230e-01, 9.473732226e-01,
    9.502777394e-01, 9.530269262e-01, 9.556283121e-01, 9.580891845e-01, 9.604165758e-01, 9.626172547e-01, 9.646977214e-01, 9.666642057e-01,
    9.685226683e-01, 9.702788030e-01, 9.719380415e-01, 9.735055596e-01, 9.749862835e-01, 9.763848977e-01, 9.777058532e-01, 9.789533760e-01,
    9.801314757e-01, 9.812439545e-01, 9.822944161e-01, 9.832862746e-01, 9.842227627e-01, 9.851069409e-01, 9.859417053e-01, 9.867297957e-01,
    9.874738036e-01, 9.881761792e-01, 9.888392394e-01, 9.894651739e-01, 9.900560522e-01, 9.906138300e-01, 9.911403551e-01, 9.916373732e-01,
    9.921065333e-01, 9.925493929e-01, 9.929674233e-01, 9.933620136e-01, 9.937344761e-01, 9.940860496e-01, 9.944179041e-01, 9.947311441e-01,
    9.950268127e-01, 9.953058946e-01, 9.955693195e-01, 9.958179650e-01, 9.960526598e-01, 9.962741861e-01, 9.964832825e-01, 9.966806459e-01,
    9.968669346e-01, 9.970427696e-01, 9.972087374e-01, 9.973653916e-01, 9.975132546e-01, 9.976528197e-01, 9.977845524e-01, 9.979088923e-01,
    9.980262540e-01, 9.981370293e-01, 9.982415876e-01, 9.983402778e-01, 9.984334293e-01, 9.985213529e-01, 9.986043419e-01, 9.986826732e-01,
    9.987566083e-01, 9.988263939e-01, 9.988922628e-01, 9.989544348e-01, 9.990131175e-01, 9.990685067e-01, 9.991207871e-01, 9.991701333e-01,
    9.992167099e-01, 9.992606725e-01, 9.993021676e-01, 9.993413338e-01, 9.993783018e-01, 9.994131950e-01, 9.994461297e-01, 9.994772160e-01,
    9.995065576e-01, 9.995342523e-01, 9.995603927e-01, 9.995850659e-01, 9.996083544e-01, 9.996303357e-01, 9.996510834e-01, 9.996706665e-01,
    9.996891506e-01, 9.997065972e-01, 9.997230647e-01, 9.997386078e-01, 9.997532786e-01, 9.997671260e-01, 9.997801962e-01, 9.997925329e-01,
    9.998041771e-01, 9.998151678e-01, 9.998255416e-01, 9.998353332e-01, 9.998445753e-01, 9.998532986e-01, 9.998615323e-01, 9.998693039e-01,
    9.998766393e-01, 9.998835630e-01, 9.998900981e-01, 9.998962664e-01, 9.999020885e-01, 9.999075839e-01, 9.999127708e-01, 9.999176666e-01,
    9.999222876e-01, 9.999266493e-01, 9.999307661e-01, 9.999346519e-01, 9.999383196e-01, 9.999417815e-01, 9.999450491e-01, 9.999481332e-01,
    9.999510443e-01, 9.999537919e-01, 9.999563854e-01, 9.999588333e-01, 9.999611438e-01, 9.999633246e-01, 9.999653831e-01, 9.999673260e-01,
    9.999691598e-01, 9.999708907e-01, 9.999725245e-01, 9.999740666e-01, 9.999755221e-01, 9.999768960e-01, 9.999781927e-01, 9.999794167e-01,
    9.999805719e-01, 9.999816623e-01, 9.999826915e-01, 9.999836630e-01, 9.999845799e-01, 9.999854454e-01, 9.999862623e-01, 9.999870333e-01,
    9.999877611e-01, 9.999884480e-01, 9.999890964e-01, 9.999897083e-01, 9.999902860e-01, 9.999908312e-01, 9.999913458e-01, 9.999918315e-01,
    9.999922900e-01, 9.999927227e-01, 9.999931311e-01, 9.999935167e-01, 9.999938805e-01, 9.999942240e-01, 9.999945482e-01, 9.999948542e-01,
    9.999951430e-01, 9.999954156e-01, 9.999956729e-01, 9.999959157e-01, 9.999961450e-01, 9.999963613e-01, 9.999965656e-01, 9.999967583e-01,
    9.999969403e-01, 9.999971120e-01, 9.999972741e-01, 9.999974271e-01, 9.999975715e-01, 9.999977078e-01, 9.999978364e-01, 9.999979579e-01,
    9.999980725e-01, 9.999981807e-01, 9.999982828e-01, 9.999983792e-01, 9.999984701e-01, 9.999985560e-01, 9.999986370e-01, 9.999987135e-01,
    9.999987857e-01, 9.999988539e-01, 9.999989182e-01, 9.999989789e-01, 9.999990362e-01, 9.999990903e-01, 9.999991414e-01, 9.999991896e-01,
    9.999992351e-01, 9.999992780e-01, 9.999993185e-01, 9.999993568e-01, 9.999993929e-01, 9.999994269e-01, 9.999994591e-01, 9.999994895e-01,
    9.999995181e-01, 9.999995452e-01, 9.999995707e-01, 9.999995948e-01, 9.999996175e-01, 9.999996390e-01, 9.999996593e-01, 9.999996784e-01,
    9.999996964e-01, 9.999997135e-01, 9.999997296e-01, 9.999997447e-01, 9.999997591e-01, 9.999997726e-01, 9.999997853e-01, 9.999997974e-01,
    9.999998088e-01, 9.999998195e-01, 9.999998296e-01, 9.999998392e-01, 9.999998482e-01, 9.999998567e-01, 9.999998648e-01, 9.999998724e-01,
    9.999998795e-01,
];

/// plaits::StringVoice + plaits::String: a burst of filtered noise one
/// period long plucks a Karplus-Strong delay line with a damping low-pass and
/// Hermite fractional delay. `structure` follows Plaits: below 0.24 a
/// non-linear "curved bridge" adds sitar-like buzz, 0.24-0.26 is a plain
/// string, above 0.26 an allpass stretches the partials (stiff, piano-wire
/// dispersion) with some pitch noise at the top of the range.
#[derive(Clone)]
pub struct StringVoice {
    pub(crate) line: Vec<f32>,
    write: usize,
    stretch_write: usize,
    dispersion_noise: f32,
    damping_filter: Svf,
    dc_x: f32,
    dc_y: f32,
    dc_pole: f32,
    excitation: Svf,
    noise_left: usize,
    curved_bridge: f32,
    src_phase: f32,
    out_sample: [f32; 2],
    // latched parameters
    delay: f32,
    src_ratio: f32,
    /// > 0: dispersion amount; <= 0: curved-bridge amount (negated)
    non_linearity: f32,
    bridge: f32,
    noise_amount: f32,
    noise_filter: f32,
    stretch_point: f32,
    stretch_correction: f32,
    ap_gain: f32,
}

impl StringVoice {
    /// With its delay line allocated (do this off the audio thread).
    pub fn with_buffer() -> Self {
        StringVoice { line: vec![0.0; STRING_BUF], ..Self::default() }
    }
}

impl Default for StringVoice {
    /// No allocation: the delay line is empty until a buffer is moved in.
    fn default() -> Self {
        StringVoice {
            line: Vec::new(),
            write: 0,
            stretch_write: 0,
            dispersion_noise: 0.0,
            damping_filter: Svf::default(),
            dc_x: 0.0,
            dc_y: 0.0,
            dc_pole: 1.0 - 20.0 / 48000.0,
            excitation: Svf::default(),
            noise_left: 0,
            curved_bridge: 0.0,
            src_phase: 0.0,
            out_sample: [0.0; 2],
            delay: 100.0,
            src_ratio: 1.0,
            non_linearity: 0.0,
            bridge: 0.0,
            noise_amount: 0.0,
            noise_filter: 0.0,
            stretch_point: 0.0,
            stretch_correction: 1.0,
            ap_gain: 0.0,
        }
    }
}

impl StringVoice {
    #[inline]
    fn read_hermite(&self, delay: f32) -> f32 {
        let di = delay as usize;
        let f = delay - di as f32;
        let t = self.write + di + STRING_LEN;
        let xm1 = self.line[(t - 1) % STRING_LEN];
        let x0 = self.line[t % STRING_LEN];
        let x1 = self.line[(t + 1) % STRING_LEN];
        let x2 = self.line[(t + 2) % STRING_LEN];
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b_neg = w + a;
        (((a * f) - b_neg) * f + c) * f + x0
    }

    #[inline]
    fn read_linear(&self, delay: f32) -> f32 {
        let di = delay as usize;
        let f = delay - di as f32;
        let a = self.line[(self.write + di) % STRING_LEN];
        let b = self.line[(self.write + di + 1) % STRING_LEN];
        a + (b - a) * f
    }

    /// DelayLine::Allpass on the stretch section of the buffer.
    #[inline]
    fn stretch_allpass(&mut self, x: f32, delay: usize, coef: f32) -> f32 {
        let read = self.line[STRING_LEN + (self.stretch_write + delay) % STRETCH_LEN];
        let write = x + coef * read;
        self.line[STRING_LEN + self.stretch_write] = write;
        self.stretch_write = (self.stretch_write + STRETCH_LEN - 1) % STRETCH_LEN;
        -write * coef + read
    }

    /// `structure` 0..1 as in Plaits (see the type's docs).
    pub fn trigger(&mut self, sr: f32, accent: f32, f0: f32, brightness: f32, damping: f32, structure: f32) {
        if self.line.len() != STRING_BUF {
            return; // no buffer: stay silent rather than allocate here
        }
        self.line.iter_mut().for_each(|x| *x = 0.0);
        self.curved_bridge = 0.0;
        self.dc_pole = 1.0 - 20.0 / sr;
        let mut brightness = brightness + 0.25 * accent * (1.0 - brightness);
        let damping = damping + 0.25 * accent * (1.0 - damping);
        let f = 4.0 * f0;
        let cutoff = (f * semitones_to_ratio((brightness * (2.0 - brightness) - 0.5) * 72.0)).min(0.499);
        self.excitation.set_f_q(cutoff, 0.5, Approx::Dirty);
        self.noise_left = (1.0 / f0.max(1e-5)) as usize;

        let delay = (1.0 / f0.max(1e-5)).clamp(4.0, STRING_LEN as f32 - 4.0);
        let mut src_ratio = delay * f0;
        if src_ratio >= 0.9999 {
            self.src_phase = 1.0;
            src_ratio = 1.0;
        }
        self.src_ratio = src_ratio;
        let mut damping_cutoff = (12.0 + damping * damping * 60.0 + brightness * 24.0).min(84.0);
        let mut damping_f = (f0 * semitones_to_ratio(damping_cutoff)).min(0.499);
        if damping >= 0.95 {
            let inf = 20.0 * (damping - 0.95);
            brightness += inf * (1.0 - brightness);
            damping_f += inf * (0.4999 - damping_f);
            damping_cutoff += inf * (128.0 - damping_cutoff);
        }
        self.damping_filter.set_f_q(damping_f, 0.5, Approx::Fast);
        self.delay = delay * interpolate(&LUT_SVF_SHIFT, damping_cutoff, 1.0);

        // StringVoice: structure -> non-linearity
        let nl = if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else if structure > 0.26 {
            (structure - 0.26) * 1.35135
        } else {
            0.0
        };
        self.non_linearity = nl;
        let amount = nl.abs();
        self.bridge = amount * amount * 0.01;
        let nsq = if amount > 0.75 { 4.0 * (amount - 0.75) } else { 0.0 };
        self.noise_amount = nsq * nsq * 0.1;
        self.noise_filter = 0.06 + 0.94 * brightness * brightness;
        self.stretch_point = amount * (2.0 - amount) * 0.225;
        self.stretch_correction = ((160.0 / sr) * delay).clamp(1.0, 2.1);
        self.ap_gain = -0.618 * amount / (0.15 + amount);
        self.dispersion_noise = 0.0;
        self.stretch_write = 0;
    }

    #[inline]
    pub fn next(&mut self, rng: &mut Rng) -> f32 {
        if self.line.len() != STRING_BUF {
            return 0.0;
        }
        let input = if self.noise_left > 0 {
            self.noise_left -= 1;
            2.0 * rng.float() - 1.0
        } else {
            0.0
        };
        let (input, _, _) = self.excitation.process(input);
        self.src_phase += self.src_ratio;
        if self.src_phase > 1.0 {
            self.src_phase -= 1.0;
            let mut s;
            if self.non_linearity > 0.0 {
                // dispersion: noisy delay plus an allpass that stretches partials
                let noise = rng.float() - 0.5;
                self.dispersion_noise += self.noise_filter * (noise - self.dispersion_noise);
                let delay = self.delay * (1.0 + self.dispersion_noise * self.noise_amount);
                let ap_delay = delay * self.stretch_point;
                let main_delay = delay - ap_delay * (0.408 - self.stretch_point * 0.308) * self.stretch_correction;
                if ap_delay >= 4.0 && main_delay >= 4.0 {
                    s = self.read_linear(main_delay);
                    s = self.stretch_allpass(s, ap_delay as usize, self.ap_gain);
                } else {
                    s = self.read_hermite(delay);
                }
            } else {
                // curved bridge
                let delay = self.delay * (1.0 - self.curved_bridge * self.bridge);
                s = self.read_hermite(delay);
                let value = s.abs() - 0.025;
                let sign = if s > 0.0 { 1.0 } else { -1.5 };
                self.curved_bridge = (value.abs() + value) * sign;
            }
            s = (s + input).clamp(-20.0, 20.0);
            // DC blocker
            let y = self.dc_y * self.dc_pole + s - self.dc_x;
            self.dc_x = s;
            self.dc_y = y;
            let (lp, _, _) = self.damping_filter.process(y);
            self.line[self.write] = lp;
            self.write = (self.write + STRING_LEN - 1) % STRING_LEN;
            self.out_sample[1] = self.out_sample[0];
            self.out_sample[0] = lp;
        }
        self.out_sample[1] + (self.out_sample[0] - self.out_sample[1]) * self.src_phase
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pluck(structure: f32, hz: f32) -> Vec<f32> {
        let sr = 48000.0;
        let mut v = StringVoice::with_buffer();
        let mut rng = Rng::new(7);
        v.trigger(sr, 0.8, hz / sr, 0.5, 0.7, structure);
        (0..48000).map(|_| v.next(&mut rng)).collect()
    }

    /// A plain string plays at its pitch.
    #[test]
    fn plain_string_is_in_tune() {
        let x = pluck(0.25, 220.0);
        // autocorrelation pitch (zero crossings miscount bright harmonics)
        let seg = &x[4800..14400];
        let mut best = (0usize, f32::MIN);
        for lag in 48..1200 {
            let r: f32 = seg[..seg.len() - lag].iter().zip(&seg[lag..]).map(|(a, b)| a * b).sum();
            if r > best.1 {
                best = (lag, r);
            }
        }
        let hz = 48000.0 / best.0 as f32;
        assert!((hz - 220.0).abs() < 220.0 * 0.03, "measured {hz} Hz");
    }

    /// Every structure setting, buzz to stiff, stays stable and audible.
    #[test]
    fn string_stable_across_structure() {
        for st in [0.0f32, 0.1, 0.25, 0.5, 0.8, 1.0] {
            for hz in [55.0f32, 220.0, 1760.0] {
                let x = pluck(st, hz);
                assert!(x.iter().all(|v| v.is_finite() && v.abs() < 20.0), "structure {st} at {hz} Hz unstable");
                let rms = (x[..12000].iter().map(|v| v * v).sum::<f32>() / 12000.0).sqrt();
                assert!(rms > 1e-3, "structure {st} at {hz} Hz silent (rms {rms})");
            }
        }
    }
}
