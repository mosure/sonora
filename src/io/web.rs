use super::*;
use crate::{control, music::import};
use piano_engine::{Event, Patch};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=sonora)]
    fn send(kind: u8, key: u8, value: f32, delay: f32);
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
    fn readStore() -> Option<String>;
    #[wasm_bindgen(js_namespace=sonora)]
    fn saveStore(value: &str) -> bool;
}
thread_local! {static INPUTS:RefCell<Vec<Input>>=const{RefCell::new(Vec::new())};}

#[wasm_bindgen]
pub fn receive(bytes: &[u8], port: control::Port, age_ms: f64) {
    if let Some(m) = control::decode(bytes, port) {
        if let Midi::Live(e) = m {
            send(e.kind, e.key, e.value, 0.);
        }
        let now = Instant::now();
        let age = std::time::Duration::try_from_secs_f64(age_ms * 0.001).unwrap_or_default();
        let at = now.checked_sub(age).unwrap_or(now);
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
