//! A stereo, sample-rate independent piano shared by CPAL, the AudioWorklet
//! and the offline renderer. No allocations or locks on the render path.
mod bank;
pub mod patch;
mod space;
mod voice;
#[cfg(all(target_arch = "wasm32", feature = "samples"))]
mod worklet;

pub use bank::Bank;
use patch::*;
pub use patch::{PRESETS, Patch};
use space::Space;
use std::sync::Arc;
use voice::Voice;
pub use voice::{concert_frequency, frequency};

pub type Frame = [f32; 2];
pub const POLYPHONY: usize = 64;
pub const PARAM: u8 = 0;
pub const KEY: u8 = 1;
pub const PEDAL: u8 = 2;
pub const SOFT: u8 = 3;
pub const SOSTENUTO: u8 = 4;
pub const BEND: u8 = 5;
pub const CLOCK: u8 = 6;
pub const DEMO: u8 = 7;
pub const STOP_DEMO: u8 = 8;
pub const PANIC: u8 = 9;
pub const EXPRESSION: u8 = 10;
pub const CLICK_MIX: u8 = 11;
/// Zero-based, fractional position in the measure, in metronome beats.
pub const CLOCK_POSITION: u8 = 12;
/// The pianist's foot stays independent of the recorded performance.
pub const DEMO_PEDAL: u8 = 13;
/// Anchor subsequent DEMO and DEMO_PEDAL timestamps to this audio frame.
/// A new anchor replaces future demo events, leaving live input untouched.
pub const DEMO_ORIGIN: u8 = 14;
const DEMO_RETIME: u8 = 15;

/// Small, copyable wire format shared with the worklet. Zero velocity means off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub kind: u8,
    pub key: u8,
    pub value: f32,
    pub delay: f32,
}
impl Event {
    pub const fn new(kind: u8, key: u8, value: f32) -> Self {
        Self {
            kind,
            key,
            value,
            delay: 0.,
        }
    }
    pub fn note(key: u8, velocity: u8) -> Self {
        Self::new(KEY, key, velocity as f32)
    }
    pub fn param(id: usize, value: f32) -> Self {
        Self::new(PARAM, id as u8, value)
    }
    pub fn demo(key: u8, velocity: u8, delay: f32) -> Self {
        Self {
            delay,
            ..Self::new(DEMO, key, velocity as f32)
        }
    }
    /// Replace the last `count` scheduled score events at a new tempo.
    /// Notes and pedal changes at the boundary must occur exactly once,
    /// even if the display and audio block straddle a note onset.
    pub fn retime_demo(count: usize) -> Self {
        Self::new(DEMO_RETIME, 0, count as f32)
    }
}

#[derive(Default)]
struct Click {
    remaining: f64,
    interval: f64,
    beat: usize,
    meter: usize,
    accent: bool,
    age: usize,
    sounding: bool,
    enabled: bool,
}
impl Click {
    fn position(&mut self, phase: f32) {
        if !self.enabled {
            return;
        }
        let phase = (phase as f64).rem_euclid(self.meter as f64);
        self.beat = phase.ceil() as usize % self.meter;
        self.remaining = (phase.ceil() - phase) * self.interval;
        // Resynchronizing on top of a ringing click must not cut off its tail.
        if self.sounding && self.remaining == 0. {
            self.remaining = self.interval;
            self.beat = (self.beat + 1) % self.meter;
        }
    }
    fn set(&mut self, rate: f32, bpm: f32, meter: u8) {
        if bpm <= 0. {
            self.enabled = false;
            return;
        }
        let interval = rate as f64 * 60. / bpm.clamp(7.5, 960.) as f64;
        if self.enabled {
            self.remaining *= interval / self.interval;
        } else {
            self.beat = 0;
            self.remaining = 0.;
        }
        self.meter = meter.clamp(1, 32) as usize;
        self.interval = interval;
        self.enabled = true;
    }
    fn next(&mut self, rate: f32, accent_enabled: bool) -> f32 {
        if self.enabled && self.remaining <= 0. {
            self.remaining += self.interval;
            self.accent = accent_enabled && self.beat == 0;
            self.beat = (self.beat + 1) % self.meter;
            self.age = 0;
            self.sounding = true;
        }
        if self.enabled {
            self.remaining -= 1.;
        }
        // Complete the current tap even when disabled halfway through it.
        if !self.sounding {
            return 0.;
        }
        let t = self.age as f32 / rate;
        self.age += 1;
        if t > 0.058 {
            self.sounding = false;
            return 0.;
        }
        let hz = if self.accent { 1640. } else { 1090. };
        0.13 * (t * 2100.).min(1.) * (-158. * t).exp() * (std::f32::consts::TAU * hz * t).sin()
    }
}

pub struct Engine {
    rate: f32,
    bank: Arc<Bank>,
    target: Patch,
    smooth: Patch,
    voices: Vec<Voice>,
    // Live and playback keys open a damper independently of voice stealing.
    down: [u8; 88],
    caught: [bool; 88],
    tail: Vec<Frame>,
    cursor: usize,
    fade_left: usize,
    frame: u64,
    pending: Vec<(u64, Event)>,
    room: Space,
    pedal: f32,
    demo_pedal: f32,
    demo_origin: Option<u64>,
    demo_skip: usize,
    soft: f32,
    sostenuto: bool,
    expression: f32,
    gain: f32,
    bend: f32,
    pitch: f32,
    click: Click,
    accent: bool,
    click_level: f32,
    click_target: f32,
}

impl Engine {
    pub fn new(rate: u32, bank: Arc<Bank>) -> Self {
        let rate = rate.clamp(16000, 384000) as f32;
        let mut engine = Self {
            rate,
            bank,
            target: Patch::default(),
            smooth: Patch::default(),
            voices: Vec::with_capacity(POLYPHONY),
            down: [0; 88],
            caught: [false; 88],
            tail: vec![[0.; 2]; (rate * 0.004) as usize],
            cursor: 0,
            fade_left: 0,
            frame: 0,
            pending: Vec::with_capacity(1024),
            room: Space::new(rate),
            pedal: 0.,
            demo_pedal: 0.,
            demo_origin: None,
            demo_skip: 0,
            soft: 0.,
            sostenuto: false,
            expression: 1.,
            gain: 0.74,
            bend: 1.,
            pitch: 1.,
            click: Click::default(),
            accent: true,
            click_level: 0.6,
            click_target: 0.6,
        };
        engine.refresh_dampers();
        engine
    }

    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }
    pub fn set_patch(&mut self, patch: Patch) {
        for (i, value) in patch.0.into_iter().enumerate() {
            self.target.set(i, value);
        }
        if self.frame == 0 {
            self.smooth = self.target;
            self.gain = self.target.0[VOLUME];
        }
        self.refresh_dampers();
    }

    fn refresh_dampers(&mut self) {
        let open = std::array::from_fn(|i| self.down[i] != 0 || self.caught[i]);
        for voice in &mut self.voices {
            let pedal = if voice.demo {
                self.demo_pedal.max(self.pedal)
            } else {
                self.pedal
            };
            voice.damp(pedal, self.target.0[DAMPER], self.rate);
        }
        self.room.dampers(&open, self.pedal.max(self.demo_pedal));
    }

    // Preserve the stolen voice's instantaneous signal and slope by rendering
    // a short, cubic eased tail into an already allocated circular buffer.
    fn retire(&mut self, index: usize) {
        let mut v = self.voices.swap_remove(index);
        let len = self.tail.len();
        for i in 0..len {
            let t = i as f32 / len as f32;
            let a = 1. - t * t * (3. - 2. * t);
            let tail = &mut self.tail[(self.cursor + i) % len];
            let out = v.next(self.smooth.0[WIDTH], &self.bank);
            tail[0] += out[0] * a;
            tail[1] += out[1] * a;
        }
    }

    pub fn send(&mut self, event: Event) {
        let Event {
            kind,
            key,
            value,
            delay,
        } = event;
        if !value.is_finite() || !delay.is_finite() {
            return;
        }
        if matches!(kind, DEMO_ORIGIN | DEMO_RETIME) {
            let mut origin = self.frame + self.fade_left as u64;
            let retime = kind == DEMO_RETIME && self.demo_origin.is_some();
            let mut replace = if retime { value as usize } else { usize::MAX };
            // Pending messages are in reverse deadline order. Discard only
            // the suffix being resent. An older attack or release waiting
            // on the next audio block still belongs to the previous tempo.
            self.pending.retain(|&(frame, e)| {
                if !matches!(e.kind, DEMO | DEMO_PEDAL) {
                    return true;
                }
                if replace > 0 {
                    replace -= 1;
                    return false;
                }
                origin = origin.max(frame);
                true
            });
            // If audio was ahead of the UI, part of the replacement batch
            // has already sounded. Don't repeat those events.
            self.demo_skip = if retime { replace } else { 0 };
            self.demo_origin = Some(origin);
            return;
        }
        if self.demo_skip > 0 && delay > 0. && matches!(kind, DEMO | DEMO_PEDAL) {
            self.demo_skip -= 1;
            return;
        }
        // Events received right after "all sound off" belong to the new
        // performance. Place them beyond the fade, in arrival order.
        let wait = if matches!(kind, PANIC | STOP_DEMO | PARAM) {
            0
        } else {
            self.fade_left as u64
        };
        let mut deadline = self.frame + wait;
        if delay > 0. {
            let origin = self
                .demo_origin
                .filter(|_| matches!(kind, DEMO | DEMO_PEDAL));
            let seconds = if origin.is_some() {
                delay
            } else {
                delay.min(60.)
            };
            let frames = (f64::from(self.rate) * f64::from(seconds)).round() as u64;
            deadline = deadline.max(origin.unwrap_or(self.frame).saturating_add(frames));
        }
        if deadline > self.frame {
            if self.pending.len() < self.pending.capacity() {
                let index = self.pending.partition_point(|e| e.0 > deadline);
                self.pending
                    .insert(index, (deadline, Event { delay: 0., ..event }));
            }
            return;
        }
        match kind {
            PARAM => {
                self.target.set(key as usize, value);
                if key as usize != DAMPER {
                    return;
                }
            }
            DEMO | KEY if (21..=108).contains(&key) => {
                let demo = kind == DEMO;
                let velocity = value.clamp(0., 127.) as u8;
                let bit = if demo { 2 } else { 1 };
                let index = (key - 21) as usize;
                if velocity == 0 {
                    self.down[index] &= !bit;
                } else {
                    self.down[index] |= bit;
                }
                for v in self
                    .voices
                    .iter_mut()
                    .filter(|v| v.key == key && v.demo == demo)
                {
                    v.held = false;
                    if velocity > 0 {
                        v.replaced = true;
                        v.latched = false;
                    }
                }
                if velocity > 0 {
                    if self.voices.len() == POLYPHONY {
                        let index = self
                            .voices
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, v)| {
                                (
                                    v.held,
                                    (v.remaining() * 10000.) as u32,
                                    std::cmp::Reverse(v.age),
                                )
                            })
                            .unwrap()
                            .0;
                        self.retire(index);
                    }
                    let mut voice = Voice::strike(
                        key,
                        velocity,
                        demo,
                        self.target,
                        self.soft,
                        self.rate,
                        &self.bank,
                    );
                    voice.latched = self.caught[index];
                    voice.tune(self.pitch);
                    self.voices.push(voice);
                }
            }
            PEDAL => self.pedal = value.clamp(0., 1.),
            DEMO_PEDAL => self.demo_pedal = value.clamp(0., 1.),
            SOFT => {
                self.soft = value.clamp(0., 1.);
                return;
            }
            SOSTENUTO => {
                let down = value >= 0.5;
                if down != self.sostenuto {
                    self.caught = self.down.map(|k| down && k != 0);
                    for v in &mut self.voices {
                        v.latched = down && v.held;
                    }
                    self.sostenuto = down;
                }
            }
            BEND => {
                self.bend = (value.clamp(-1., 1.) / 6.).exp2();
                return;
            }
            EXPRESSION => {
                self.expression = value.clamp(0., 1.);
                return;
            }
            CLOCK => {
                self.click.set(self.rate, value, key);
                return;
            }
            CLOCK_POSITION => {
                self.click.position(value);
                return;
            }
            CLICK_MIX => {
                self.accent = key != 0;
                self.click_target = value.clamp(0., 1.);
                if !self.click.sounding {
                    self.click_level = self.click_target;
                }
                return;
            }
            STOP_DEMO | PANIC => {
                self.demo_pedal = 0.;
                self.demo_origin = None;
                self.demo_skip = 0;
                self.pending
                    .retain(|(_, e)| kind != PANIC && !matches!(e.kind, DEMO | DEMO_PEDAL));
                if kind == PANIC {
                    if self.fade_left == 0 {
                        self.fade_left = self.tail.len();
                    }
                    return;
                }
                for key in &mut self.down {
                    *key &= 1;
                }
                for v in &mut self.voices {
                    if v.demo {
                        v.held = false;
                        v.latched = false;
                        v.replaced = true;
                    }
                }
            }
            _ => return,
        }
        self.refresh_dampers();
    }

    pub fn render(&mut self, out: &mut [Frame]) {
        for frame in out {
            *frame = self.next_frame();
        }
    }

    pub fn next_frame(&mut self) -> Frame {
        while self.pending.last().is_some_and(|e| e.0 <= self.frame) {
            let (_, event) = self.pending.pop().unwrap();
            self.send(event);
        }
        if self.frame.is_multiple_of(32) {
            let k = 1. - (-32. / (0.012 * self.rate)).exp();
            for (v, target) in self.smooth.0.iter_mut().zip(self.target.0) {
                *v += k * (target - *v);
            }
            self.room.size(self.smooth.0[SIZE]);
            self.pitch += (self.bend - self.pitch) * k;
            for v in &mut self.voices {
                v.tune(self.pitch);
            }
        }
        self.frame += 1;
        let p = self.smooth.0;
        let mut sum = std::mem::take(&mut self.tail[self.cursor]);
        self.cursor = (self.cursor + 1) % self.tail.len();
        let mut i = 0;
        while i < self.voices.len() {
            let voice = &mut self.voices[i];
            let v = voice.next(p[WIDTH], &self.bank);
            sum[0] += v[0];
            sum[1] += v[1];
            if voice.remaining() < 0.00002 || voice.age > (self.rate * 27.) as usize {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }
        let mut frame =
            self.room
                .process(sum, p[BOARD], p[RESONANCE], p[REVERB], p[DECAY], p[WIDTH]);
        self.gain += (self.target.0[VOLUME] * self.expression - self.gain) * (180. / self.rate);
        self.click_level += (self.click_target - self.click_level) * (180. / self.rate);
        let click = self.click.next(self.rate, self.accent) * self.click_level / 0.6;
        for v in &mut frame {
            *v = soft_limit((1.48 * *v + click) * self.gain);
        }
        if self.fade_left > 0 {
            self.fade_left -= 1;
            let t = self.fade_left as f32 / self.tail.len() as f32;
            let f = t * t * (3. - 2. * t);
            frame = [frame[0] * f, frame[1] * f];
            if self.fade_left == 0 {
                self.voices.clear();
                self.down.fill(0);
                self.caught.fill(false);
                self.tail.fill([0.; 2]);
                self.room.clear();
                self.pedal = 0.;
                self.soft = 0.;
                self.sostenuto = false;
                self.expression = 1.;
                self.bend = 1.;
                self.pitch = 1.;
                self.click = Click::default();
                self.refresh_dampers();
            }
        }
        frame
    }
}

/// Transparent up to -4.15 dBFS, continuously differentiable at the knee.
fn soft_limit(v: f32) -> f32 {
    let x = v.abs() - 0.62;
    if x <= 0. {
        v
    } else {
        v.signum() * (0.62 + x / (1. + x / 0.36))
    }
}
