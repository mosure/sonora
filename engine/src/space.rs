use crate::{Frame, voice::concert_frequency};
use std::f32::consts::TAU;

/// Damped complex poles. Coupling the dry bridge signal into these modes
/// makes an unstruck string respond to energy at its own frequencies.
#[derive(Clone, Copy, Default)]
struct Mode {
    x: f32,
    y: f32,
    cos: f32,
    sin: f32,
    r: f32,
    gain: f32,
}

impl Mode {
    fn tune(&mut self, hz: f32, rate: f32, seconds: f32) {
        (self.sin, self.cos) = (TAU * hz / rate).sin_cos();
        self.r = (-1. / (seconds * rate)).exp();
    }
    #[inline]
    fn drive(&mut self, input: f32) -> f32 {
        let x = self.x * self.cos - self.y * self.sin;
        self.y = (self.y * self.cos + self.x * self.sin) * self.r;
        self.x = x * self.r + input * self.gain;
        self.x
    }
}

struct Line {
    buffer: Vec<f32>,
    pos: usize,
    low: f32,
}
impl Line {
    fn new(frames: usize) -> Self {
        Self {
            buffer: vec![0.; frames],
            pos: 0,
            low: 0.,
        }
    }
    fn push(&mut self, input: f32, tone: f32) {
        self.low += (input - self.low) * tone;
        if self.low.abs() < 1e-25 {
            self.low = 0.;
        }
        self.buffer[self.pos] = self.low;
        self.pos += 1;
        if self.pos == self.buffer.len() {
            self.pos = 0;
        }
    }
}

pub(crate) struct Space {
    rate: f32,
    strings: [Mode; 88],
    body: [Mode; 8],
    lines: [Line; 8],
    last_size: f32,
    tone: f32,
    dc: Frame,
}

impl Space {
    pub fn new(rate: f32) -> Self {
        let mut strings = [Mode::default(); 88];
        for (i, mode) in strings.iter_mut().enumerate() {
            mode.tune(concert_frequency(21 + i as u8), rate, 0.38);
        }
        Self {
            rate,
            strings,
            body: [Mode::default(); 8],
            lines: [
                0.0233, 0.0311, 0.0373, 0.0413, 0.0479, 0.0533, 0.0613, 0.0719,
            ]
            .map(|secs| Line::new((rate * secs) as usize | 1)),
            last_size: -1.,
            tone: 1. - (-TAU * 5500. / rate).exp(),
            dc: [0.; 2],
        }
    }

    pub fn clear(&mut self) {
        for mode in self.strings.iter_mut().chain(&mut self.body) {
            mode.x = 0.;
            mode.y = 0.;
        }
        for line in &mut self.lines {
            line.low = 0.;
            line.buffer.fill(0.);
        }
        self.dc = [0.; 2];
    }

    pub fn dampers(&mut self, open: &[bool; 88], pedal: f32) {
        for (i, (mode, &key)) in self.strings.iter_mut().zip(open).enumerate() {
            let amount = if key || i >= 69 { 1. } else { pedal };
            mode.gain = (1.4 * amount) / self.rate;
            mode.r = (-1. / ((0.018 + 0.51 * amount) * self.rate)).exp();
        }
    }

    pub fn size(&mut self, size: f32) {
        // This runs every 32 frames. Flush residual energy long before it
        // reaches subnormal range (which is expensive on some CPUs).
        for m in self.strings.iter_mut().chain(&mut self.body) {
            if m.x.abs() + m.y.abs() < 1e-25 {
                m.x = 0.;
                m.y = 0.;
            }
        }
        if (size - self.last_size).abs() < 0.0001 {
            return;
        }
        self.last_size = size;
        let freqs = [92., 143., 207., 271., 379., 493., 707., 1130.];
        for (mode, f) in self.body.iter_mut().zip(freqs) {
            let tau = 0.054 - f * 0.000029;
            mode.tune(f * (1.41 - 0.68 * size), self.rate, tau);
            mode.gain = 0.95 / (tau * self.rate);
        }
    }

    pub fn process(
        &mut self,
        mut dry: Frame,
        board: f32,
        resonance: f32,
        room: f32,
        decay: f32,
        width: f32,
    ) -> Frame {
        let bridge = (dry[0] + dry[1]) * 0.5;
        let mut sympath = 0.;
        for string in &mut self.strings {
            sympath += string.drive(bridge);
        }
        let mut wood = [0.; 2];
        for (i, mode) in self.body.iter_mut().enumerate() {
            wood[i & 1] += mode.drive(bridge);
        }
        let mean = (wood[0] + wood[1]) * 0.5;
        for c in 0..2 {
            dry[c] += resonance * sympath + board * (mean + 0.35 * width * (wood[c] - mean));
        }
        // Eight-line feedback delay network with a unitary Householder
        // reflection and progressively filtered echoes.
        let mut sum = 0.;
        let mut wet = [0.; 2];
        for (i, line) in self.lines.iter().enumerate() {
            let v = line.buffer[line.pos];
            sum += v;
            wet[i & 1] += if i & 2 == 0 { v } else { -v };
        }
        for (i, line) in self.lines.iter_mut().enumerate() {
            let input = if i & 4 == 0 { dry[i & 1] } else { -dry[i & 1] };
            let v = line.buffer[line.pos];
            line.push(
                0.3 * input + (0.62 + 0.26 * decay) * (v - 0.25 * sum),
                self.tone,
            );
        }
        let mono = (wet[0] + wet[1]) * 0.5;
        for c in 0..2 {
            dry[c] += room * 0.65 * (mono + width * (wet[c] - mono));
            self.dc[c] += (dry[c] - self.dc[c]) * (TAU * 9. / self.rate);
            if self.dc[c].abs() < 1e-25 {
                self.dc[c] = 0.;
            }
            dry[c] -= self.dc[c];
        }
        dry
    }
}
