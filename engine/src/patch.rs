//! Physical and musical controls. The first two banks follow a Launchkey 61 MK2
//! from left to right. All parameters are normalized, including the mixer.
pub const COUNT: usize = 17;
pub const REVERB: usize = 0;
pub const RESONANCE: usize = 1;
pub const TONE: usize = 2;
pub const TOUCH: usize = 3;
pub const DYNAMICS: usize = 4;
pub const STIFFNESS: usize = 5;
pub const DETUNE: usize = 6;
pub const HAMMER: usize = 7;
pub const BOARD: usize = 8;
pub const SIZE: usize = 9;
pub const DECAY: usize = 10;
pub const DAMPER: usize = 11;
pub const CHOIR: usize = 12;
pub const ESCAPEMENT: usize = 13;
pub const WIDTH: usize = 14;
pub const MODEL: usize = 15;
pub const VOLUME: usize = 16;

pub const NAMES: [&str; COUNT] = [
    "Reverb",
    "Resonance",
    "Tone",
    "Sensitivity",
    "Dynamic range",
    "Inharmonicity",
    "Detune",
    "Hammer",
    "Soundboard",
    "Board size",
    "Decay",
    "Damping",
    "String choir",
    "Escapement",
    "Stereo width",
    "Model blend",
    "Volume",
];
pub const TIPS: [&str; COUNT] = [
    "Mix of the stereo room reflections",
    "Coupling to strings freed by keys or pedal",
    "Brightness of the piano and its velocity layers",
    "How easily a soft stroke reaches forte",
    "Contrast between soft and loud playing",
    "Stretch of upper partials in the modeled strings",
    "Beating between strings in each unison",
    "Felt hardness and high-frequency excitation",
    "Level of the resonating wooden body",
    "Larger boards move body resonances lower",
    "Ring time of the strings and room",
    "Speed of damper contact on key release",
    "One, two or three modeled strings per key",
    "Hammer travel and the delay before impact",
    "Bass to the left, treble to the right",
    "From stereo recordings to modeled strings",
    "Master output level",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch(pub [f32; COUNT]);

pub struct Preset {
    pub name: &'static str,
    pub kind: &'static str,
    pub patch: Patch,
}

macro_rules! preset {
    ($name:literal, $kind:literal, $($v:literal),+) => {
        Preset { name: $name, kind: $kind, patch: Patch([$($v as f32 / 100.),+]) }
    };
}

pub const PRESETS: [Preset; 8] = [
    preset!(
        "Concert Grand",
        "Warm, balanced",
        23,
        42,
        55,
        50,
        57,
        45,
        31,
        51,
        46,
        72,
        65,
        50,
        100,
        28,
        84,
        22,
        74
    ),
    preset!(
        "Felt Upright",
        "Close, muted",
        12,
        23,
        16,
        58,
        38,
        72,
        45,
        11,
        66,
        26,
        33,
        64,
        55,
        52,
        48,
        28,
        74
    ),
    preset!(
        "Studio Grand",
        "Crisp, direct",
        8,
        24,
        78,
        45,
        48,
        33,
        19,
        78,
        34,
        60,
        54,
        63,
        100,
        12,
        76,
        15,
        74
    ),
    preset!(
        "Salon Piano",
        "Round, intimate",
        18,
        36,
        44,
        52,
        49,
        57,
        38,
        40,
        63,
        44,
        49,
        47,
        55,
        34,
        61,
        34,
        74
    ),
    preset!(
        "Glass Grand",
        "Bright, shimmering",
        42,
        59,
        85,
        59,
        44,
        64,
        54,
        79,
        28,
        65,
        75,
        36,
        100,
        16,
        96,
        47,
        74
    ),
    preset!(
        "Nocturne",
        "Soft, spacious",
        56,
        70,
        27,
        42,
        66,
        35,
        26,
        24,
        53,
        89,
        86,
        27,
        100,
        44,
        92,
        30,
        74
    ),
    preset!(
        "Honky Tonk",
        "Dry, detuned",
        10,
        18,
        71,
        62,
        32,
        88,
        98,
        85,
        74,
        16,
        31,
        72,
        100,
        19,
        50,
        65,
        74
    ),
    preset!(
        "Una Corda",
        "Single string model",
        34,
        49,
        37,
        55,
        60,
        41,
        0,
        33,
        75,
        60,
        69,
        53,
        0,
        45,
        67,
        100,
        74
    ),
];

impl Default for Patch {
    fn default() -> Self {
        PRESETS[0].patch
    }
}

impl Patch {
    pub fn choir(self) -> usize {
        1 + (self.0[CHOIR] * 2.).round() as usize
    }
    pub fn value(self, id: usize) -> String {
        if id == CHOIR {
            format!("{}×", self.choir())
        } else {
            format!("{:.0}%", self.0[id] * 100.)
        }
    }

    pub fn set(&mut self, id: usize, value: f32) {
        if id < COUNT && value.is_finite() {
            self.0[id] = value.clamp(0., 1.);
        }
    }
}
