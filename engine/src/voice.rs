use crate::{Bank, Frame, bank::Head, patch::*};
use std::f32::consts::{PI, TAU};

pub fn frequency(note: u8) -> f32 {
    440. * ((note as f32 - 69.) / 12.).exp2()
}

/// A smooth, asymmetric stretch around A4. Both the modeled strings and the
/// sample read heads follow the same curve, including between sampled keys.
pub fn stretch_cents(note: u8) -> f32 {
    let d = note as f32 - 69.;
    if d < 0. {
        0.095 * d + 22.2 * (d / 48.).powi(3)
    } else {
        0.38 * d + 18. * (d / 39.).powf(2.8)
    }
}

pub fn concert_frequency(note: u8) -> f32 {
    frequency(note) * (stretch_cents(note) / 1200.).exp2()
}

#[derive(Clone, Copy, Default)]
struct Partial {
    re: f32,
    im: f32,
    cos: f32,
    sin: f32,
    angle: f32,
    loss: f32,
}

impl Partial {
    fn tune(&mut self, bend: f32) {
        let (sin, cos) = (self.angle * bend).sin_cos();
        self.cos = cos * self.loss;
        self.sin = sin * self.loss;
    }

    #[inline]
    fn step(&mut self) -> f32 {
        let x = self.re * self.cos - self.im * self.sin;
        self.im = self.re * self.sin + self.im * self.cos;
        self.re = x;
        self.im
    }
}

const PARTIALS: usize = 32;
#[derive(Default)]
pub(crate) struct Voice {
    pub key: u8,
    pub demo: bool,
    pub held: bool,
    pub latched: bool,
    pub replaced: bool,
    pub age: usize,
    pub level: f32,
    pub last: Frame,
    env: f32,
    peak: f32,
    peak_loss: f32,
    delay: usize,
    attack: f32,
    release: f32,
    decay: f32,
    model: f32,
    initial: f32,
    initial_loss: f32,
    aftersound: f32,
    body: [Partial; PARTIALS],
    count: usize,
    sample: Head,
    tone: f32,
    lp: Frame,
    pan: f32,
    bend: f32,
}

impl Voice {
    pub fn strike(
        key: u8,
        velocity: u8,
        demo: bool,
        patch: Patch,
        soft: f32,
        rate: f32,
        bank: &Bank,
    ) -> Self {
        let p = patch.0;
        let v = (velocity as f32 / 127.).powf(2.0_f32.powf(1.6 * (0.5 - p[TOUCH])));
        let tone = (p[TONE] + (p[HAMMER] - 0.5) * 0.55 - soft * 0.31).clamp(0., 1.);
        let register = (key as f32 - 21.) / 87.;
        let energy = (0.045 + 0.955 * v).powf(0.42 + 1.48 * p[DYNAMICS]);
        let level = energy * (1. - 0.40 * soft) * (1. - 0.54 * register.powi(3));
        let f = concert_frequency(key);
        let mix = if bank.ready() { p[MODEL] } else { 1. };
        let mut voice = Self {
            key,
            held: true,
            demo,
            level,
            env: 1.,
            peak: level,
            peak_loss: (-1. / (0.12 * rate)).exp(),
            pan: ((key as f32 - 62.) / 58.).clamp(-0.68, 0.68),
            delay: (rate * (0.00035 + 0.007 * p[ESCAPEMENT] * (1.15 - v))) as usize,
            attack: 1.
                / (rate * (0.0018 + 0.006 * (1. - p[HAMMER]) * (1. - v) + 0.002 * p[ESCAPEMENT])),
            // The acoustic recordings carry a natural decay of their own.
            decay: (-((0.75 - p[DECAY]).max(0.) * (0.75 + register)) / rate).exp(),
            sample: Head::new(bank, key, v + 0.65 * (tone - 0.5), rate),
            tone: 1. - (-TAU * (950. + f * 1.3 + 15000. * tone.powi(2) * (0.30 + v)) / rate).exp(),
            model: mix,
            bend: 1.,
            ..Self::default()
        };
        if mix > 0. {
            // Two slopes approximate the initial energy transfer to the
            // bridge and the slower residual vibration. The fast component
            // dominates in the high register. Keep the recorded envelope
            // the same. This applies only to the modal part.
            let treble = ((key as f32 - 38.) / 59.).clamp(0., 1.);
            voice.initial = 1.;
            voice.aftersound = 1. - 0.76 * treble.powf(1.6);
            let first_tau = (0.073 + 0.24 * (1. - treble)) * (0.42 + 0.92 * p[DECAY]);
            voice.initial_loss = (-1. / (rate * first_tau)).exp();
            let strings = patch.choir().min(if key < 29 {
                1
            } else if key < 44 {
                2
            } else {
                3
            });
            let spread = (0.12 + 9. * p[DETUNE].powi(2)) / 1200.;
            let stiffness =
                (0.000065 + 0.00026 * (1. - register).powi(6) + 0.0025 * register.powi(6))
                    * (0.06 + 4.9 * p[STIFFNESS].powi(2));
            let hardness = 0.12 + 0.88 * (0.55 * tone + 0.45 * v);
            let mut power = 0.;
            // f_n = n f_1 sqrt((1 + B n²)/(1+B)). Group the weakest
            // upper partials onto the center string to bound callback work.
            for harmonic in 1..=20 {
                let n = harmonic as f32;
                let hz = f * n * ((1. + stiffness * n * n) / (1. + stiffness)).sqrt();
                if hz > rate * 0.415 {
                    break;
                } // headroom for a whole-tone bend
                let mut amp =
                    n.powf(-1.9 + hardness * 1.10) * (-hz / (1300. + 6300. * hardness)).exp();
                // Hammer strike position introduces a series of spectral notches.
                amp *= (n * PI / (8.4 - 2. * register)).sin().abs().sqrt();
                if harmonic == 1 && key < 42 {
                    amp *= 0.4 + 0.6 * (key - 21) as f32 / 21.;
                }
                if amp < 0.0005 && harmonic > 4 {
                    continue;
                }
                power += amp * amp;
                let unisons = if harmonic <= 6 { strings } else { 1 };
                for s in 0..unisons {
                    let offset = match (unisons, s) {
                        (3, 1) => -0.94,
                        (3, 2) => 1.08,
                        (2, 0) => -0.5,
                        (2, 1) => 0.5,
                        _ => 0.,
                    };
                    let angle = TAU * hz * (offset * spread).exp2() / rate;
                    let tau = (0.62 + 3.15 * p[DECAY]) * (1. - 0.89 * register.powi(2))
                        / (1. + 0.14 * (n - 1.) + 0.09 * s as f32);
                    let mut part = Partial {
                        angle,
                        re: amp / unisons as f32,
                        loss: (-1. / (rate * tau)).exp(),
                        ..Default::default()
                    };
                    part.tune(1.);
                    voice.body[voice.count] = part;
                    voice.count += 1;
                }
            }
            for part in &mut voice.body[..voice.count] {
                part.re *= 0.158 / power.sqrt().max(0.001);
            }
        }
        voice
    }

    pub fn damp(&mut self, pedal: f32, damping: f32, rate: f32) {
        // The last (treble) section has no damper. Re-pedaling arrests a
        // release at its current level without re-attacking the string.
        let tau = if self.replaced {
            0.037
        } else if self.held || self.latched || self.key >= 90 || pedal >= 0.75 {
            self.release = 1.;
            return;
        } else {
            let bass = (90. - self.key as f32) / 69.;
            (0.014 + 0.082 * (1. - damping).powi(2) + 0.074 * bass.powi(2))
                / (1. - (pedal / 0.75).powi(2)).max(0.025)
        };
        self.release = (-1. / (rate * tau)).exp();
    }

    pub fn tune(&mut self, bend: f32) {
        while self.count > 0 {
            let m = &self.body[self.count - 1];
            if m.re.abs() + m.im.abs() > 1e-16 {
                break;
            }
            self.count -= 1;
        }
        for m in &mut self.body[..self.count] {
            if m.re.abs() + m.im.abs() < 1e-22 {
                m.re = 0.;
                m.im = 0.;
            }
        }
        for y in &mut self.lp {
            if y.abs() < 1e-23 {
                *y = 0.;
            }
        }

        if (self.bend - bend).abs() > 1e-6 {
            self.bend = bend;
            for part in &mut self.body[..self.count] {
                part.tune(bend);
            }
        }
    }

    pub fn next(&mut self, width: f32, bank: &Bank) -> Frame {
        self.age += 1;
        self.env *= self.release * self.decay;
        if self.age <= self.delay {
            return [0.; 2];
        }
        let t = ((self.age - self.delay) as f32 * self.attack).min(1.);
        let gain = t * t * (3. - 2. * t) * self.level * self.env;
        let mut out = [0.; 2];
        if self.model < 1. {
            out = self.sample.read(bank, self.bend);
        }
        let mut modeled = 0.;
        for part in &mut self.body[..self.count] {
            modeled += part.step();
        }
        if self.initial > 1e-12 {
            self.initial *= self.initial_loss;
        }
        modeled *= self.aftersound + (1. - self.aftersound) * self.initial;
        let mix = self.model;
        for (filtered, input) in self.lp.iter_mut().zip(out) {
            *filtered += self.tone * (input * (1. - mix) + modeled * mix - *filtered);
        }
        let mid = (self.lp[0] + self.lp[1]) * 0.5;
        let side = (self.lp[0] - self.lp[1]) * 0.5 * width;
        let pan = self.pan * width;
        self.last = [
            (mid + side) * gain * (1. - pan).sqrt(),
            (mid - side) * gain * (1. + pan).sqrt(),
        ];
        // A decaying peak accounts for quiet intervals between unison beats.
        // This lets a naturally silent treble voice return to the pool even
        // when the key or pedal is still down.
        self.peak = (self.peak * self.peak_loss)
            .max(self.last[0].abs())
            .max(self.last[1].abs());
        self.last
    }

    pub fn remaining(&self) -> f32 {
        (self.env * self.level).min(self.peak)
    }
}
