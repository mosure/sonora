use super::*;
use crate::{control, keyboard, music::import};
use piano_engine::{Event, KEY, PANIC, Patch};
use std::{cell::RefCell, time::Duration};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=sonora)]
    fn send(kind: u8, key: u8, value: f32, delay: f32);
    #[wasm_bindgen(js_namespace=sonora, js_name=send)]
    fn send_key(kind: u8, key: u8, value: f32, delay: f32, join: bool);
    #[wasm_bindgen(js_namespace=sonora)]
    fn status() -> String;
    #[wasm_bindgen(js_namespace=sonora)]
    fn scope(wave: &mut [f32]) -> bool;
    #[wasm_bindgen(js_namespace=sonora)]
    fn changeOutput(dir: i8);
    #[wasm_bindgen(js_namespace=sonora)]
    fn changeMidi(dir: i8);
    #[wasm_bindgen(js_namespace=sonora)]
    fn lightPads(data: &[u8]);
    #[wasm_bindgen(js_namespace=sonora)]
    fn openFile();
    #[wasm_bindgen(js_namespace=sonora)]
    fn downloadSongbook();
    #[wasm_bindgen(js_namespace=sonora)]
    fn readStore() -> Option<String>;
    #[wasm_bindgen(js_namespace=sonora)]
    fn saveStore(value: &str) -> bool;
}
thread_local! {
    static INPUTS: RefCell<Vec<Input>> = const { RefCell::new(Vec::new()) };
    static KEYS: RefCell<Computer> = RefCell::default();
}

fn timestamp(age_ms: f64) -> Instant {
    let now = Instant::now();
    let age = Duration::try_from_secs_f64(age_ms * 0.001).unwrap_or_default();
    now.checked_sub(age).unwrap_or(now)
}

// Anchor the window to the first physical press. A run of fast notes must
// never keep extending the deadline. MIDI and demo events bypass this path.
const CHORD: Duration = Duration::from_millis(12);

#[derive(Default)]
struct Computer {
    keys: keyboard::PlayKeys,
    octave: Option<i8>,
    first: Option<Instant>,
    pitches: u128,
    paint_after: Option<Instant>,
}

impl Computer {
    fn play(&mut self, e: Event, at: Instant) {
        if e.kind == KEY && e.value > 0. {
            // A re-strike starts a new group so it cannot overtake its own
            // note-off. Releasing a previous chord must not split this one.
            let pitch = 1u128 << e.key;
            let join = self.pitches & pitch == 0
                && self
                    .first
                    .is_some_and(|first| at.saturating_duration_since(first) < CHORD);
            if !join {
                self.first = Some(at);
                self.pitches = 0;
                self.paint_after = Some(Instant::now() + CHORD);
            }
            self.pitches |= pitch;
            send_key(e.kind, e.key, e.value, CHORD.as_secs_f32(), join);
        } else {
            // The same delay keeps short taps and pedal changes in order.
            send(e.kind, e.key, e.value, CHORD.as_secs_f32());
        }
        INPUTS.with_borrow_mut(|q| q.push(Input::Midi(Midi::Live(e), at)));
    }
}

pub fn set_keyboard_octave(octave: Option<i8>) {
    KEYS.with_borrow_mut(|k| k.octave = octave);
}

pub fn chord_pending() -> bool {
    KEYS.with_borrow(|k| k.paint_after.is_some_and(|end| Instant::now() < end))
}

#[wasm_bindgen]
pub fn computer_key(code: &str, down: bool, strong: bool, age_ms: f64) -> bool {
    KEYS.with_borrow_mut(|k| {
        let at = timestamp(age_ms);
        if matches!(code, "BracketLeft" | "BracketRight") {
            if down && let Some(octave) = k.octave {
                let step = if code == "BracketRight" { 1 } else { -1 };
                k.octave = Some((octave + step).clamp(-2, 2));
                let action = Midi::Action(control::Action::Octave(step));
                INPUTS.with_borrow_mut(|q| q.push(Input::Midi(action, at)));
            }
            return true;
        }
        let Some(key) = keyboard::from_dom(code) else {
            return false;
        };
        let event = if down {
            k.octave
                .and_then(|octave| k.keys.press(key, octave, strong))
        } else {
            k.keys.release(key)
        };
        if let Some(e) = event {
            k.play(e, at);
        }
        true
    })
}

#[wasm_bindgen]
pub fn release_computer_keys() {
    KEYS.with_borrow_mut(|k| {
        let mut held = std::mem::take(&mut k.keys);
        held.release_all(|e| k.play(e, Instant::now()));
    });
}

#[wasm_bindgen]
pub fn receive(bytes: &[u8], port: control::Port, age_ms: f64) {
    if let Some(m) = control::decode(bytes, port) {
        if let Midi::Live(e) = m {
            send(e.kind, e.key, e.value, 0.);
        }
        let at = timestamp(age_ms);
        INPUTS.with_borrow_mut(|q| q.push(Input::Midi(m, at)));
    }
}
#[wasm_bindgen]
pub fn import_score(name: &str, bytes: &[u8]) {
    INPUTS.with_borrow_mut(|q| q.push(Input::Import(import::load(name, bytes))));
}
#[wasm_bindgen]
pub fn notice(message: String) {
    INPUTS.with_borrow_mut(|q| q.push(Input::Notice(message)));
}

pub struct Backend {
    pub devices: Devices,
    last: String,
    pads: Option<[u8; 16]>,
}
impl Backend {
    pub fn new(patch: Patch, _buffer_frames: u32) -> Self {
        let b = Self {
            devices: Devices::default(),
            last: String::new(),
            pads: None,
        };
        for (i, p) in patch.0.iter().enumerate() {
            b.send(Event::param(i, *p));
        }
        b
    }
    pub fn send(&self, e: Event) {
        if e.kind == PANIC {
            KEYS.with_borrow_mut(|k| {
                *k = Computer {
                    octave: k.octave,
                    ..Computer::default()
                }
            });
        }
        send(e.kind, e.key, e.value, e.delay);
    }
    pub fn refresh(&mut self, _: Patch) {
        changeMidi(0);
        changeOutput(0);
    }
    pub fn output(&mut self, dir: i8, _: Patch) {
        changeOutput(dir);
    }
    pub fn midi(&mut self, dir: i8) {
        changeMidi(dir);
    }
    pub fn pads(&mut self, colors: [u8; 16]) {
        if self.devices.pad_output && self.pads != Some(colors) {
            lightPads(control::lights(self.devices.surface.daw(), colors).as_flattened());
            self.pads = Some(colors);
        }
    }
    pub fn import(&self) {
        openFile();
    }
    pub fn songbook(&self) {
        downloadSongbook();
    }
    pub fn poll(&mut self, inputs: &mut Vec<Input>, wave: &mut Wave) -> bool {
        let s = status();
        if s != self.last {
            self.pads = None;
            self.devices = serde_json::from_str(&s).unwrap_or_default();
            self.last = s;
        }
        INPUTS.with_borrow_mut(|q| inputs.append(q));
        scope(wave)
    }
}
pub fn read_store() -> Option<String> {
    readStore()
}
pub fn write_store(value: &str) -> bool {
    saveStore(value)
}
