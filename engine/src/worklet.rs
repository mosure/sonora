//! Standalone WASM ABI. The decode worker and the AudioWorklet use separate
//! instances. JS writes only into explicitly sized staging buffers and never
//! keeps a view across a memory-growing call.
use super::*;
use crate::bank::{Sample, decode_ogg};
use std::cell::RefCell;

#[derive(Default)]
struct Host {
    compressed: Vec<u8>,
    pcm: Vec<[i16; 2]>,
    bank: Bank,
    engine: Option<Engine>,
    block: Vec<Frame>,
}
thread_local! {static HOST: RefCell<Host> = RefCell::default();}

#[unsafe(no_mangle)]
pub extern "C" fn prepare_ogg(size: usize) -> *mut u8 {
    HOST.with_borrow_mut(|h| {
        h.compressed.resize(size, 0);
        h.compressed.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn decode_sample() -> usize {
    HOST.with_borrow_mut(|h| {
        h.pcm = decode_ogg(&h.compressed).unwrap_or_default();
        h.pcm.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn pcm_buffer(frames: usize) -> *mut [i16; 2] {
    HOST.with_borrow_mut(|h| {
        h.pcm.resize(frames, [0; 2]);
        h.pcm.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn add_sample(gain: f32, corr: f32) {
    HOST.with_borrow_mut(|h| {
        h.bank.samples.push(Sample {
            data: std::mem::take(&mut h.pcm),
            gain,
            corr,
        })
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn start_engine(rate: u32) -> *const Frame {
    HOST.with_borrow_mut(|h| {
        h.engine = Some(Engine::new(rate, Arc::new(std::mem::take(&mut h.bank))));
        h.block.resize(4096, [0.; 2]);
        h.block.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn event(kind: u8, key: u8, value: f32, delay: f32) {
    HOST.with_borrow_mut(|h| {
        if let Some(e) = &mut h.engine {
            e.send(Event {
                kind,
                key,
                value,
                delay,
            })
        }
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn render(frames: usize) {
    HOST.with_borrow_mut(|h| {
        if let Some(e) = &mut h.engine {
            e.render(&mut h.block[..frames])
        }
    });
}
