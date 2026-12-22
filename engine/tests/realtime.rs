//! Instrument allocations only inside the measured callback on this thread.
use piano_engine::{Bank, Engine, Event, PANIC, PEDAL, PRESETS};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

struct Meter;
thread_local! { static TOTAL:Cell<Option<u32>>=const {Cell::new(None)}; }

fn record() {
    TOTAL.with(|n| n.set(n.get().map(|count| count + 1)));
}

// SAFETY: Forward each operation to System with identical arguments. The
// thread-local counter has constant initialization and performs no allocation.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record();
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        record();
        unsafe { System.dealloc(p, layout) }
    }
}

#[global_allocator]
static HEAP: Meter = Meter;

#[test]
fn callback_never_allocates_or_frees_under_load() {
    #[cfg(feature = "samples")]
    let bank = Bank::decode(include_bytes!("../../assets/sounds/grand.bank")).unwrap();
    #[cfg(not(feature = "samples"))]
    let bank = Bank::model_only();
    let mut engine = Engine::new(48000, bank);
    let mut block = [[0.; 2]; 128];
    TOTAL.set(Some(0));
    engine.send(Event::new(PEDAL, 0, 1.));
    for k in 21..=108 {
        engine.set_patch(PRESETS[k as usize % 8].patch);
        engine.send(Event::note(k, 89));
        engine.send(Event::demo(k, 110, 0.005));
        engine.render(&mut block);
        engine.send(Event::note(k, 0));
        engine.send(Event::demo(k, 0, 0.01));
    }
    engine.send(Event::new(PANIC, 0, 0.));
    engine.render(&mut block);
    engine.render(&mut block);
    let operations = TOTAL.replace(None);
    assert_eq!(operations, Some(0));
}
