//! Physical piano keys. Use the same positions for Bevy and KeyboardEvent.code.
use bevy::input::keyboard::KeyCode;
use piano_engine::{Event, PEDAL};
use std::collections::HashMap;

macro_rules! layout {
    ($($key:ident: $pitch:literal),* $(,)?) => {
        const NOTES: &[(KeyCode, &str, u8)] = &[$((KeyCode::$key, stringify!($key), $pitch)),*];
    };
}
layout! {
    KeyA: 60, KeyW: 61, KeyS: 62, KeyE: 63, KeyD: 64, KeyF: 65,
    KeyT: 66, KeyG: 67, KeyY: 68, KeyH: 69, KeyU: 70, KeyJ: 71,
    KeyK: 72, KeyO: 73, KeyL: 74, KeyP: 75, Semicolon: 76, Quote: 77,
    KeyZ: 48, KeyX: 50, KeyC: 52, KeyV: 53, KeyB: 55, KeyN: 57,
    KeyM: 59, Comma: 60, Period: 62, Slash: 64,
    Digit1: 36, Digit2: 38, Digit3: 40, Digit4: 41, Digit5: 43, Digit6: 45, Digit7: 47,
}

#[cfg(any(target_arch = "wasm32", test))]
pub fn from_dom(name: &str) -> Option<KeyCode> {
    if name == "Space" {
        return Some(KeyCode::Space);
    }
    NOTES.iter().find(|(_, code, _)| *code == name).map(|k| k.0)
}

#[derive(Default)]
pub struct PlayKeys {
    held: HashMap<KeyCode, u8>,
    pedal: bool,
}
impl PlayKeys {
    pub fn press(&mut self, code: KeyCode, octave: i8, strong: bool) -> Option<Event> {
        if code == KeyCode::Space {
            return (!std::mem::replace(&mut self.pedal, true)).then_some(Event::new(PEDAL, 0, 1.));
        }
        let &(_, _, base) = NOTES.iter().find(|k| k.0 == code)?;
        if self.held.contains_key(&code) {
            return None;
        }
        let key = (base as i16 + octave as i16 * 12).clamp(21, 108) as u8;
        let sounding = self.held.values().any(|&pitch| pitch == key);
        self.held.insert(code, key);
        (!sounding).then(|| Event::note(key, if strong { 113 } else { 82 }))
    }

    pub fn release(&mut self, code: KeyCode) -> Option<Event> {
        if code == KeyCode::Space {
            return std::mem::take(&mut self.pedal).then_some(Event::new(PEDAL, 0, 0.));
        }
        // Keep the pitch from key-down, including across octave changes.
        // A and comma, for example, can both be holding middle C.
        let key = self.held.remove(&code)?;
        (!self.held.values().any(|&pitch| pitch == key)).then(|| Event::note(key, 0))
    }

    pub fn release_all(&mut self, mut emit: impl FnMut(Event)) {
        for code in NOTES.iter().map(|k| k.0).chain([KeyCode::Space]) {
            if let Some(event) = self.release(code) {
                emit(event);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    #[test]
    fn same_positions_and_independent_releases() {
        let mut keys = PlayKeys::default();
        for &(code, name, _) in NOTES {
            assert_eq!(from_dom(name), Some(code));
        }
        assert_eq!(from_dom("KeyQ"), None);
        assert_eq!(keys.press(KeyZ, 0, false), Some(Event::note(48, 82)));
        assert_eq!(keys.press(KeyD, 0, true), Some(Event::note(64, 113)));
        assert_eq!(keys.press(KeyD, 1, false), None);
        assert_eq!(keys.press(Slash, 0, false), None);
        assert_eq!(keys.release(KeyD), None);
        assert_eq!(keys.press(KeyD, 1, false), Some(Event::note(76, 82)));
        assert_eq!(keys.release(Slash), Some(Event::note(64, 0)));
        assert_eq!(keys.release(KeyD), Some(Event::note(76, 0)));
        assert_eq!(keys.press(Space, 0, false), Some(Event::new(PEDAL, 0, 1.)));
        let mut events = vec![];
        keys.release_all(|e| events.push(e));
        keys.release_all(|e| events.push(e));
        assert_eq!(events, [Event::note(48, 0), Event::new(PEDAL, 0, 0.)]);
    }
}
