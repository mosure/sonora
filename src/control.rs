use piano_engine::{self as dsp, Event, patch::*};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Practice,
    Library,
    Studio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tab(Tab),
    Settings,
    Guide,
    Close,
    Choose(usize),
    Preview(usize),
    Sections,
    Passage {
        bar: u32,
        listen: bool,
    },
    Presets,
    Preset(usize),
    Param(usize),
    Listen,
    Reset,
    Loop,
    Tempo(i16),
    Tap,
    Metro,
    ClickVolume(i16),
    Accent,
    Page(i8),
    Hands,
    Timed,
    Seek(u32),
    PadLights,
    Pedal,
    Panic,
    Octave(i8),
    Import,
    Songbook,
    Output(i8),
    #[cfg(not(target_arch = "wasm32"))]
    Buffer(i8),
    Midi(i8),
    Refresh,
    Learn(usize),
    Restore,
    LibraryPage(i8),
    Filter(u8),
    Remove(usize),
    ConfirmRemove,
    CycleSong(i8),
    ToggleRange,
    Mute,
    ResetSound,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Midi {
    Live(Event),
    Control { cc: u8, value: u8, port: Port },
    Action(Action),
}

pub const MK2: [u8; COUNT] = [
    21, 22, 23, 24, 25, 26, 27, 28, 41, 42, 43, 44, 45, 46, 47, 48, 7,
];
pub const MK3: [u8; COUNT] = [
    21, 22, 23, 24, 25, 26, 27, 28, 53, 54, 55, 56, 57, 58, 59, 60, 61,
];
pub const MK4: [u8; COUNT] = [
    21, 22, 23, 24, 25, 26, 27, 28, 5, 6, 7, 8, 9, 10, 11, 12, 13,
];
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Map {
    pub normal: [u8; COUNT],
    pub mk3: [u8; COUNT],
    #[serde(alias = "daw")]
    pub mk4: [u8; COUNT],
}
impl Default for Map {
    fn default() -> Self {
        Self {
            normal: MK2,
            mk3: MK3,
            mk4: MK4,
        }
    }
}
impl Map {
    pub fn learn(&mut self, id: usize, cc: u8, port: Port) {
        let map = match port {
            Port::DawMk3 => &mut self.mk3,
            Port::DawMk4 => &mut self.mk4,
            _ => &mut self.normal,
        };
        if let Some(i) = map.iter().position(|c| *c == cc) {
            map.swap(i, id);
        }
        map[id] = cc;
    }
    pub fn assignments(&self, port: Port) -> &[u8; COUNT] {
        match port {
            Port::DawMk3 => &self.mk3,
            Port::DawMk4 => &self.mk4,
            _ => &self.normal,
        }
    }
    pub fn lookup(&self, cc: u8, port: Port) -> Option<usize> {
        self.assignments(port)
            .iter()
            .position(|c| *c == cc)
            .or(match (port, cc) {
                (Port::Performance, 1) => Some(TONE),
                (Port::Performance, 91) => Some(REVERB),
                _ => None,
            })
    }
}

fn pad(i: u8) -> Action {
    match i {
        0..=7 => Action::Preset(i as usize),
        8 => Action::Reset,
        9 => Action::Listen,
        10 => Action::Metro,
        11 => Action::Tap,
        12 => Action::Page(-1),
        13 => Action::Page(1),
        14 => Action::Hands,
        _ => Action::Panic,
    }
}

// Only send LED or mode messages to a positively identified Launchkey
// control interface. The performance port must never receive LED notes.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Port {
    #[default]
    Performance,
    InControl,
    DawMk3,
    DawMk4,
}
impl Port {
    pub fn daw(self) -> bool {
        matches!(self, Self::DawMk3 | Self::DawMk4)
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn port_kind(name: &str) -> Port {
    let s = name.to_lowercase().replace([' ', '-', '_'], "");
    if !s.contains("launchkey") {
        return Port::Performance;
    }
    if s.contains("incontrol") {
        return Port::InControl;
    }
    let second = ["midiin2", "midiout2", "midi2"]
        .iter()
        .any(|v| s.contains(v));
    if s.contains("daw") || (second && (s.contains("mk3") || s.contains("mk4"))) {
        return if s.contains("mk3") {
            Port::DawMk3
        } else {
            Port::DawMk4
        };
    }
    if second && s.contains("mk2") {
        return Port::InControl;
    }
    Port::Performance
}
const BASIC_PADS: [u8; 16] = [
    40, 41, 42, 43, 48, 49, 50, 51, 36, 37, 38, 39, 44, 45, 46, 47,
];
const SESSION_PADS: [u8; 16] = [
    96, 97, 98, 99, 100, 101, 102, 103, 112, 113, 114, 115, 116, 117, 118, 119,
];
pub type PadMessages = [[u8; 3]; 16];

pub fn lights(daw: bool, palette: [u8; 16]) -> PadMessages {
    let (status, notes) = if daw {
        (0x90, SESSION_PADS)
    } else {
        (0x9f, BASIC_PADS)
    };
    std::array::from_fn(|i| [status, notes[i], palette[i]])
}

pub fn decode(bytes: &[u8], port: Port) -> Option<Midi> {
    let daw = port.daw();
    let [status, a, b, ..] = *bytes else {
        return None;
    };
    if a > 127 || b > 127 {
        return None;
    }
    let channel = status & 15;
    let f = b as f32 / 127.;
    let event = |kind, value| Some(Midi::Live(Event::new(kind, 0, value)));
    match status & 0xf0 {
        0x80 | 0x90 => {
            let velocity = if status & 0xf0 == 0x80 { 0 } else { b };
            if channel == 9 && (36..=51).contains(&a) {
                // Launchkey pad numbers run in groups of four, bottom row first.
                let i = BASIC_PADS.iter().position(|p| *p == a)?;
                return (velocity > 0).then_some(Midi::Action(pad(i as u8)));
            }
            if port != Port::Performance {
                if port == Port::InControl && matches!(a, 104 | 120) {
                    return (velocity > 0).then_some(Midi::Action(Action::Tempo(if a == 104 {
                        1
                    } else {
                        -1
                    })));
                }
                let index = SESSION_PADS.iter().position(|p| *p == a)?;
                return (velocity > 0).then_some(Midi::Action(pad(index as u8)));
            }
            (21..=108)
                .contains(&a)
                .then_some(Midi::Live(Event::note(a, velocity)))
        }
        0xe0 => event(
            dsp::BEND,
            (((b as i32) << 7) + a as i32 - 8192) as f32 / 8192.,
        ),
        0xb0 => {
            if daw && channel != 15 {
                return None;
            }
            // Mode reports on the MK3 and relative transport encoders on
            // the MK4 must not move a dial or consume a pending MIDI Learn.
            if (port == Port::DawMk3 && matches!(a, 3 | 9 | 10))
                || (port == Port::DawMk4 && (85..=92).contains(&a))
            {
                return None;
            }
            match a {
                64 => event(dsp::PEDAL, f),
                66 => event(dsp::SOSTENUTO, f),
                67 => event(dsp::SOFT, f),
                11 if !daw => event(dsp::EXPRESSION, f),
                120 | 123 => Some(Midi::Action(Action::Panic)),
                _ => Some(Midi::Control {
                    cc: a,
                    value: b,
                    port,
                }),
            }
        }
        _ => None,
    }
}

pub fn button(cc: u8, port: Port) -> Option<Action> {
    let daw = port.daw();
    Some(match cc {
        51..=58 if !daw => Action::Preset((cc - 51) as usize),
        59 if !daw => Action::Panic,
        37..=44 if daw => Action::Preset((cc - 37) as usize),
        45 if daw => Action::Panic,
        112 => Action::Page(-1),
        113 => Action::Page(1),
        102 if port == Port::DawMk3 => Action::CycleSong(-1),
        103 if port == Port::DawMk3 => Action::CycleSong(1),
        102 => Action::CycleSong(1),
        103 => Action::CycleSong(-1),
        104 => Action::Tempo(1),
        105 => Action::Tempo(-1),
        114 => Action::Reset,
        115 => Action::Listen,
        116 if daw => Action::Reset,
        116 | 118 => Action::Loop,
        117 => Action::Metro,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daw_faders_keep_independent_ranges_and_ignore_mode_reports() {
        let mut map = Map::default();
        for (port, first) in [(Port::DawMk3, 53), (Port::DawMk4, 5)] {
            for index in 0..9 {
                let cc = first + index;
                assert_eq!(
                    decode(&[0xbf, cc, 75], port),
                    Some(Midi::Control {
                        cc,
                        value: 75,
                        port
                    })
                );
                assert_eq!(map.lookup(cc, port), Some(BOARD + index as usize));
                assert_eq!(decode(&[0xbe, cc, 127], port), None);
            }
            assert_eq!(button(37, port), Some(Action::Preset(0)));
            assert_eq!(button(45, port), Some(Action::Panic));
            assert_eq!(
                decode(&[0x90, 112, 88], port),
                Some(Midi::Action(Action::Reset))
            );
        }
        assert_eq!(decode(&[0xbf, 9, 3], Port::DawMk3), None);
        assert_eq!(decode(&[0xbf, 91, 65], Port::DawMk4), None);
        assert_eq!(button(102, Port::DawMk3), Some(Action::CycleSong(-1)));
        assert_eq!(button(102, Port::DawMk4), Some(Action::CycleSong(1)));
        map.learn(BOARD, 21, Port::DawMk3);
        assert_eq!(map.lookup(53, Port::DawMk3), Some(REVERB));
        assert_eq!(map.lookup(21, Port::DawMk4), Some(REVERB));
        assert_eq!(map.lookup(21, Port::Performance), Some(REVERB));
    }

    #[test]
    fn mk2_controls_pads_and_midi_keys_do_not_collide() {
        for (i, cc) in MK2.into_iter().enumerate() {
            assert_eq!(Map::default().lookup(cc, Port::Performance), Some(i));
        }
        for (i, n) in [
            40, 41, 42, 43, 48, 49, 50, 51, 36, 37, 38, 39, 44, 45, 46, 47,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                decode(&[0x99, n, 100], Port::Performance),
                Some(Midi::Action(pad(i as u8)))
            );
            assert_eq!(
                decode(&[0x90, n, 100], Port::Performance),
                Some(Midi::Live(Event::note(n, 100)))
            );
            assert_eq!(decode(&[0x99, n, 0], Port::Performance), None);
        }
        assert_eq!(
            decode(&[0x90, 69, 0], Port::Performance),
            decode(&[0x80, 69, 77], Port::Performance)
        );
        assert_eq!(
            decode(&[0xb0, 64, 127], Port::Performance),
            Some(Midi::Live(Event::new(dsp::PEDAL, 0, 1.)))
        );
        assert_eq!(button(115, Port::Performance), Some(Action::Listen));
        assert_eq!(button(59, Port::Performance), Some(Action::Panic));
        assert_eq!(decode(&[0xf8], Port::Performance), None);
    }
    #[test]
    fn separate_ports_and_learned_controls() {
        assert_eq!(port_kind("Launchkey MK4 DAW"), Port::DawMk4);
        assert_eq!(port_kind("MIDIIN2 (Launchkey MK3)"), Port::DawMk3);
        assert_eq!(port_kind("Launchkey MK2 MIDI 2"), Port::InControl);
        assert_eq!(port_kind("Launchkey 61 InControl"), Port::InControl);
        assert_eq!(port_kind("Launchkey 61 MIDI 1"), Port::Performance);
        assert_eq!(port_kind("Other DAW"), Port::Performance);
        let mut palette = [0; 16];
        palette[0] = 9;
        palette[11] = 21;
        assert_eq!(lights(false, palette)[0], [0x9f, 40, 9]);
        assert_eq!(lights(false, palette)[11], [0x9f, 39, 21]);
        assert_eq!(lights(true, palette)[11], [0x90, 115, 21]);
        assert_eq!(
            decode(&[0x9f, 119, 127], Port::InControl),
            Some(Midi::Action(Action::Panic))
        );
        assert_eq!(
            decode(&[0x90, 96, 127], Port::DawMk4),
            Some(Midi::Action(Action::Preset(0)))
        );
        assert_eq!(
            decode(&[0x90, 96, 127], Port::Performance),
            Some(Midi::Live(Event::note(96, 127)))
        );
        let mut m = Map::default();
        assert_eq!(m.lookup(11, Port::DawMk4), Some(WIDTH));
        m.learn(BOARD, 22, Port::Performance);
        assert_eq!(m.lookup(22, Port::Performance), Some(BOARD));
        assert_eq!(m.lookup(41, Port::Performance), Some(RESONANCE));
    }
}
