use crate::{
    control::*,
    io::{self, Backend, Devices, Input, Wave},
    music::{self, Song, practice::*},
};
use bevy::{platform::time::Instant, prelude::Resource};
use piano_engine::{self as dsp, Event, patch::*};
use serde::{Deserialize, Serialize};

pub const HEADER: u32 = 1;
pub const SHEET: u32 = 2;
pub const TRANSPORT: u32 = 4;
pub const RACK: u32 = 8;
pub const SCOPE: u32 = 16;
pub const KEYS: u32 = 32;
pub const MAIN: u32 = 64;
pub const MODAL: u32 = 128;
pub const NOTICE: u32 = 256;
pub const ALL: u32 = 511;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Settings,
    Guide,
    Sections,
    Presets,
    Remove(usize),
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    preset: usize,
    params: [f32; COUNT],
    mapping: Map,
    scores: Vec<Song>,
    last: usize,
    original_count: usize,
    full: bool,
    accent: bool,
    click_volume: u8,
    lights: bool,
    buffer_frames: u32,
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            preset: 0,
            params: Patch::default().0,
            mapping: Map::default(),
            scores: vec![],
            last: 0,
            // Preferences written before the expanded library have no count.
            original_count: 8,
            full: false,
            accent: true,
            click_volume: 60,
            lights: true,
            buffer_frames: 256,
        }
    }
}

#[derive(Resource)]
pub struct Session {
    pub tab: Tab,
    pub dialog: Option<Dialog>,
    pub devices: Devices,
    pub library: Vec<Song>,
    pub selected: usize,
    pub filter: u8,
    pub library_page: usize,
    pub per_page: usize,
    pub player: Practice,
    preview: Option<(usize, Practice)>,
    pub page: Page,
    pub preset: usize,
    pub patch: Patch,
    pub mapping: Map,
    pub learn: Option<usize>,
    pub keys: [u8; 128],
    pub pedal: f32,
    pub octave: i8,
    pub full: bool,
    pub bpm: u16,
    pub metro: bool,
    pub accent: bool,
    pub click_volume: u8,
    pub lights: bool,
    pub buffer_frames: u32,
    pub beat: u8,
    pub changed: u32,
    pub toast: String,
    pub waveform: Wave,
    pub live: bool,
    pub recent: Option<usize>,
    pub hint: Option<usize>,
    pub elapsed: f64,
    pub last_note: Option<u8>,
    pub prev_volume: f32,
    original_count: usize,
    last_tap: f64,
    tick_start: f64,
    toast_until: f64,
    last_audio: f64,
    last_wave: f64,
    last_playhead: f64,
    save_at: Option<f64>,
    history: Wave,
    events: Vec<Event>,
}

/// Split the wall-clock interval at incoming MIDI timestamps. A queued
/// chord can span multiple strikes even if the display rendered just once.
struct FrameClock {
    end: Instant,
    remaining: f64,
}
impl FrameClock {
    fn advance_to(&mut self, at: Instant) -> f64 {
        let before = self.remaining;
        self.remaining = before.min(self.end.saturating_duration_since(at).as_secs_f64());
        before - self.remaining
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::from_saved(Saved::default())
    }
}
impl Session {
    pub fn load() -> Self {
        Self::from_saved(
            io::read_store()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default(),
        )
    }
    fn from_saved(mut saved: Saved) -> Self {
        let mut library = music::originals();
        let original_count = library.len();
        saved.scores.retain_mut(|s| s.normalize().is_ok());
        library.append(&mut saved.scores);
        let selected = if saved.last >= saved.original_count {
            original_count.saturating_add(saved.last - saved.original_count)
        } else {
            saved.last
        }
        .min(library.len() - 1);
        let player = Practice::new(&library[selected], Hands::Both);
        let mut patch = Patch::default();
        for (i, x) in saved.params.iter().enumerate() {
            patch.set(i, *x);
        }
        let mut s = Self {
            bpm: library[selected].bpm,
            library,
            original_count,
            selected,
            player,
            preview: None,
            page: Page {
                systems: 2,
                bars: 4,
            },
            devices: Default::default(),
            tab: Tab::Practice,
            dialog: None,
            preset: saved.preset.min(7),
            patch,
            mapping: saved.mapping,
            learn: None,
            filter: 0,
            library_page: 0,
            per_page: 8,
            keys: [0; 128],
            pedal: 0.,
            octave: 0,
            full: saved.full,
            metro: false,
            beat: 0,
            accent: saved.accent,
            click_volume: saved.click_volume.min(100),
            lights: saved.lights,
            buffer_frames: match saved.buffer_frames {
                0 | 64 | 128 | 256 | 512 | 1024 => saved.buffer_frames,
                _ => 256,
            },
            changed: ALL,
            toast: String::new(),
            recent: None,
            hint: None,
            elapsed: 0.,
            last_tap: -10.,
            tick_start: 0.,
            toast_until: 0.,
            last_audio: -10.,
            last_wave: 0.,
            last_playhead: 0.,
            save_at: None,
            history: [0.; io::SCOPE],
            waveform: [0.; io::SCOPE],
            live: false,
            events: vec![],
            last_note: None,
            prev_volume: 0.74,
        };
        s.preview_wave();
        s
    }
    pub fn song(&self) -> &Song {
        &self.library[self.selected]
    }
    pub fn previewing(&self) -> Option<usize> {
        self.preview.as_ref().map(|(i, _)| *i)
    }
    /// Position in the filtered list for the Play button and layout changes.
    /// Keep the stop button for a running preview on screen. Otherwise prefer
    /// the score in practice if visible, then the first card on this page.
    pub(crate) fn focused_card(&self, list: &[usize]) -> Option<usize> {
        let start = self.library_page * self.per_page;
        let focus = self.previewing().unwrap_or(self.selected);
        list.get(start)?;
        let offset = list[start..]
            .iter()
            .take(self.per_page)
            .position(|&id| id == focus)
            .unwrap_or(0);
        Some(start + offset)
    }
    pub fn filtered(&self) -> Vec<usize> {
        // Put the three long works first, without renumbering scores,
        // saved selections or the hardware track buttons.
        let featured = [8, 9, 10];
        featured
            .into_iter()
            .chain((0..self.library.len()).filter(|i| !featured.contains(i)))
            .filter(|&i| match self.filter {
                0 => true,
                5 => i >= self.original_count,
                _ => self.library[i].level == self.filter,
            })
            .collect()
    }
    pub fn imported(&self, id: usize) -> bool {
        id >= self.original_count && id < self.library.len()
    }
    fn save_later(&mut self) {
        self.save_at = Some(self.elapsed + 0.4);
    }
    pub fn save(&mut self) {
        if self.save_at.take().is_none() {
            return;
        }
        let data = Saved {
            preset: self.preset,
            params: self.patch.0,
            mapping: self.mapping.clone(),
            last: self.selected,
            original_count: self.original_count,
            scores: self.library[self.original_count..].to_owned(),
            full: self.full,
            accent: self.accent,
            click_volume: self.click_volume,
            lights: self.lights,
            buffer_frames: self.buffer_frames,
        };
        if !serde_json::to_string(&data).is_ok_and(|json| io::write_store(&json)) {
            self.notice("Could not save locally. This session is still playable.");
        }
    }
    fn preview_wave(&mut self) {
        let mut engine = dsp::Engine::new(24000, dsp::Bank::model_only());
        engine.set_patch(self.patch);
        // An arpeggio rendered with the current model. Replace this preview
        // with the actual output trace whenever the audio stream is active.
        for (i, y) in self.waveform.iter_mut().enumerate() {
            match i {
                0 => engine.send(Event::note(48, 88)),
                78 => engine.send(Event::note(55, 71)),
                143 => engine.send(Event::note(64, 99)),
                248 => engine.send(Event::note(72, 84)),
                354 => {
                    for k in [48, 55, 64, 72] {
                        engine.send(Event::note(k, 0));
                    }
                }
                _ => {}
            }
            let mut energy = 0.;
            for _ in 0..68 {
                let [l, r] = engine.next_frame();
                energy += l * l + r * r;
            }
            *y = (energy / 136.).sqrt();
        }
        self.changed |= SCOPE;
    }
    pub fn notice(&mut self, text: &str) {
        self.toast = text.into();
        self.toast_until = self.elapsed + 3.6;
        self.changed |= NOTICE;
    }
    pub fn update(&mut self, io: &mut Backend, delta: f64) {
        self.elapsed += delta;
        if self.save_at.is_some_and(|t| self.elapsed > t) {
            self.save();
        }
        if self.elapsed > self.toast_until && !self.toast.is_empty() {
            self.toast.clear();
            self.changed |= NOTICE;
        }
        let mut inputs = vec![];
        let fresh = io.poll(&mut inputs, &mut self.history);
        if io.devices != self.devices {
            self.devices = io.devices.clone();
            self.changed |= HEADER | MODAL | MAIN;
        }
        let mut clock = FrameClock {
            end: Instant::now(),
            remaining: delta,
        };
        for i in inputs {
            match i {
                Input::Midi(m, at) => {
                    let lead = clock.advance_to(at);
                    if self.player.running {
                        self.advance_score(io, lead);
                    }
                    self.midi(io, m);
                }
                Input::Import(score) => self.add_song(io, score),
                Input::Notice(msg) => self.notice(&msg),
            }
        }
        if fresh && self.elapsed - self.last_wave > 1. / 30. {
            self.last_wave = self.elapsed;
            if self.history.iter().any(|v| v.abs() > 0.0006) {
                self.waveform = self.history;
                self.last_audio = self.elapsed;
                self.live = true;
                self.changed |= SCOPE;
            } else if self.live && self.elapsed - self.last_audio > 0.35 {
                self.live = false;
                self.preview_wave();
            }
        }
        // Demo scheduling keeps its own sample-clock look-ahead.
        if let Some((index, preview)) = &mut self.preview {
            preview.update(delta, self.library[*index].bpm, &mut self.events);
            for e in self.events.drain(..) {
                io.send(e);
            }
            if !preview.listening {
                self.preview = None;
                self.changed |= MAIN;
                if self.metro {
                    self.click(io);
                }
            }
        } else {
            self.advance_score(
                io,
                if self.player.listening {
                    delta
                } else {
                    clock.remaining
                },
            );
        }
        if self.metro {
            let beat = (((self.elapsed - self.tick_start) * self.click_rate() as f64 / 60.) as u64
                % self.song().beats() as u64) as u8;
            if beat != self.beat {
                self.beat = beat;
                self.changed |= TRANSPORT;
            }
        }
        if self.devices.pad_output {
            io.pads(self.pad_colors());
        }
    }
    fn advance_score(&mut self, io: &Backend, delta: f64) {
        if self.player.running || self.player.listening {
            let before = (
                self.player.index,
                self.player.visible,
                self.player.listening,
                self.player.current_tick() / self.song().bar(),
            );
            self.player.steady = self.metro;
            self.player.update(delta, self.bpm, &mut self.events);
            for e in self.events.drain(..) {
                io.send(e);
            }
            if before
                != (
                    self.player.index,
                    self.player.visible,
                    self.player.listening,
                    self.player.current_tick() / self.song().bar(),
                )
            {
                self.changed |= SHEET | KEYS | TRANSPORT;
                if self.dialog == Some(Dialog::Sections)
                    && before.3 != self.player.current_tick() / self.song().bar()
                {
                    self.changed |= MODAL;
                }
            }
            if self.player.running && self.elapsed - self.last_playhead > 1. / 24. {
                self.changed |= SHEET;
                self.last_playhead = self.elapsed;
            }
        }
    }
    fn pad_colors(&self) -> [u8; 16] {
        if !self.lights {
            return [0; 16];
        }
        let mut pads = [1; 16];
        pads[self.preset] = 9;
        let page = self.player.page(self.page);
        pads[8..].copy_from_slice(&[
            2,
            if self.player.listening { 21 } else { 23 },
            if self.metro { 9 } else { 1 },
            if self.metro && self.beat == 0 { 3 } else { 2 },
            if page > 0 { 45 } else { 0 },
            if page + 1 < self.player.pages(self.page) {
                45
            } else {
                0
            },
            match self.player.hands {
                Hands::Both => 3,
                Hands::Left => 53,
                Hands::Right => 37,
            },
            7,
        ]);
        pads
    }
    pub fn add_song(&mut self, io: &mut Backend, score: Result<Song, String>) {
        match score {
            Ok(s) => {
                let existing = self
                    .library
                    .iter()
                    .position(|t| t.title == s.title && t.notes == s.notes);
                let index = existing.unwrap_or_else(|| {
                    self.library.push(s);
                    self.library.len() - 1
                });
                self.action(io, Action::Choose(index));
                self.filter = 0;
                self.notice(if existing.is_some() {
                    "This score is already in your library"
                } else {
                    "Score added to your library"
                });
            }
            Err(e) => self.notice(&e),
        }
    }

    pub fn set_param(&mut self, io: &Backend, id: usize, value: f32) {
        self.patch.set(id, value);
        io.send(Event::param(id, self.patch.0[id]));
        self.recent = Some(id);
        self.changed |= RACK | MAIN | MODAL;
        if id == VOLUME {
            self.changed |= HEADER;
        }
        self.save_later();
    }
    fn midi(&mut self, io: &mut Backend, m: Midi) {
        match m {
            Midi::Live(e) => self.performance(io, e),
            Midi::Action(a) => self.action(io, a),
            Midi::Control { cc, value, port } => {
                if let Some(id) = self.learn.take() {
                    self.mapping.learn(id, cc, port);
                    self.notice(&format!("{} assigned to CC {cc}", NAMES[id]));
                    self.changed |= MAIN | MODAL;
                    self.save_later();
                } else if let Some(id) = self.mapping.lookup(cc, port) {
                    self.set_param(io, id, value as f32 / 127.);
                } else if value >= 64
                    && let Some(action) = button(cc, port)
                {
                    self.action(io, action);
                }
            }
        }
    }
    fn performance(&mut self, io: &Backend, e: Event) {
        match e.kind {
            dsp::KEY => {
                self.keys[e.key as usize] = e.value as u8;
                if e.value > 0. {
                    self.last_note = Some(e.key);
                    if self.tab == Tab::Practice && self.dialog.is_none() {
                        let was_running = self.player.running;
                        self.player.strike(e.key);
                        if self.metro && !was_running && self.player.running {
                            self.click(io);
                        }
                        self.changed |= SHEET | TRANSPORT;
                    }
                }
                self.changed |= KEYS | MAIN;
            }
            dsp::PEDAL => {
                self.pedal = e.value;
                self.changed |= KEYS | MAIN;
            }
            _ => {}
        }
    }
    pub fn perform(&mut self, io: &Backend, event: Event) {
        io.send(event);
        self.performance(io, event);
    }
    fn click_rate(&self) -> f32 {
        self.bpm as f32 * self.song().beats() as f32 * music::Q as f32 / self.song().bar() as f32
    }
    fn click_mix(&self, io: &Backend) {
        io.send(Event::new(
            dsp::CLICK_MIX,
            self.accent as u8,
            self.click_volume as f32 / 100.,
        ));
    }
    fn tempo(&mut self, io: &Backend, bpm: u16) {
        let old = self.bpm;
        self.bpm = bpm.clamp(30, 240);
        // Keep the animated beat and the audio clock in phase while turning
        // the tempo control partway through a beat.
        self.tick_start =
            self.elapsed - (self.elapsed - self.tick_start) * old as f64 / self.bpm as f64;
        if self.metro && self.preview.is_none() {
            io.send(Event::new(
                dsp::CLOCK,
                self.song().beats(),
                self.click_rate(),
            ));
        }
    }
    fn click(&mut self, io: &Backend) {
        let phase = if self.player.running || self.player.listening {
            self.player.tick.rem_euclid(self.song().bar() as f64) * self.song().beats() as f64
                / self.song().bar() as f64
        } else {
            0.
        };
        self.tick_start = self.elapsed - phase * 60. / self.click_rate() as f64;
        self.beat = phase.floor() as u8;
        io.send(Event::new(dsp::CLOCK, 0, 0.));
        if self.metro && self.preview.is_none() {
            self.click_mix(io);
            io.send(Event::new(
                dsp::CLOCK,
                self.song().beats(),
                self.click_rate(),
            ));
            io.send(Event::new(dsp::CLOCK_POSITION, 0, phase as f32));
        }
    }
    fn stop(&mut self, io: &Backend) {
        io.send(Event::new(dsp::STOP_DEMO, 0, 0.));
        if self.preview.take().is_some() && self.metro {
            self.click(io);
        }
        if self.player.listening {
            self.player.listen();
        }
        self.player.running = false;
    }
    fn silence(&mut self, io: &Backend) {
        self.stop(io);
        self.keys.fill(0);
        self.last_note = None;
        self.pedal = 0.;
        self.metro = false;
        io.send(Event::new(dsp::PANIC, 0, 0.));
    }

    pub fn action(&mut self, io: &mut Backend, action: Action) {
        use Action::*;
        if let Param(id) = action {
            self.recent = Some(id);
            self.changed |= MAIN;
            return;
        }
        self.changed |= ALL;
        if self.preview.is_some()
            && matches!(
                action,
                Tab(_)
                    | Settings
                    | Guide
                    | Presets
                    | Import
                    | Remove(_)
                    | LibraryPage(_)
                    | Filter(_)
            )
        {
            self.stop(io);
        }
        if matches!(action, Settings | Guide | Presets) {
            // A modal temporarily blocks grading. Resume on the next target.
            self.player.running = false;
        }
        match action {
            Tab(tab) => {
                if self.tab != tab {
                    self.stop(io);
                }
                self.tab = tab;
                self.dialog = None;
                self.learn = None;
                if tab == crate::control::Tab::Library
                    && let Some(index) = self.filtered().iter().position(|&n| n == self.selected)
                {
                    self.library_page = index / self.per_page;
                }
            }
            Settings => self.dialog = Some(Dialog::Settings),
            Guide => self.dialog = Some(Dialog::Guide),
            Presets => self.dialog = Some(Dialog::Presets),
            Sections => {
                self.player.running = false;
                self.dialog = Some(Dialog::Sections);
            }
            Passage { bar, listen } => {
                self.dialog = None;
                self.action(io, Seek(bar * self.song().bar()));
                if listen {
                    self.action(io, Listen);
                }
            }
            Close => {
                self.dialog = None;
                self.learn = None;
            }
            Preview(i) => {
                let playing = self.previewing() == Some(i);
                self.stop(io);
                if !playing && let Some(song) = self.library.get(i) {
                    let mut preview = Practice::new(song, music::practice::Hands::Both);
                    preview.listen();
                    self.preview = Some((i, preview));
                    io.send(Event::new(dsp::CLOCK, 0, 0.));
                }
            }
            Choose(i) => {
                self.stop(io);
                self.selected = i.min(self.library.len() - 1);
                self.player = Practice::new(self.song(), self.player.hands);
                self.bpm = self.song().bpm;
                self.tab = crate::control::Tab::Practice;
                self.dialog = None;
                self.click(io);
                self.save_later();
            }
            CycleSong(d) => {
                let next = (self.selected as isize + d as isize)
                    .rem_euclid(self.library.len() as isize) as usize;
                self.action(io, Choose(next));
            }
            Preset(i) => {
                self.preset = i.min(7);
                let vol = self.patch.0[VOLUME];
                self.patch = PRESETS[self.preset].patch;
                self.patch.0[VOLUME] = vol;
                for (i, v) in self.patch.0.iter().enumerate() {
                    io.send(Event::param(i, *v));
                }
                self.dialog = None;
                self.recent = None;
                self.preview_wave();
                self.save_later();
            }
            ResetSound => self.action(io, Preset(self.preset)),
            Tempo(d) => self.tempo(io, self.bpm.saturating_add_signed(d)),
            Tap => {
                let interval = self.elapsed - self.last_tap;
                if (0.22..=2.1).contains(&interval) {
                    let quarters = self.song().bar() as f64
                        / (music::Q * u32::from(self.song().beats())) as f64;
                    self.tempo(io, (quarters * 60. / interval).round() as u16);
                    self.click(io);
                } else {
                    self.notice("Tap again to set the tempo");
                }
                self.last_tap = self.elapsed;
            }
            Metro => {
                self.metro = !self.metro;
                self.click(io);
            }
            PadLights => {
                self.lights = !self.lights;
                self.save_later();
            }
            ClickVolume(d) => {
                self.click_volume = (self.click_volume as i16 + d).clamp(0, 100) as u8;
                self.click_mix(io);
                self.save_later();
            }
            Accent => {
                self.accent = !self.accent;
                self.click_mix(io);
                self.save_later();
            }
            Listen if self.tab == crate::control::Tab::Library => {
                let list = self.filtered();
                if let Some(index) = self.focused_card(&list) {
                    self.action(io, Preview(list[index]));
                }
            }
            Listen => {
                if self.player.listening {
                    self.stop(io);
                } else {
                    self.player.listen();
                    if self.metro {
                        self.click(io);
                    }
                }
            }
            Reset => {
                self.stop(io);
                self.player.reset();
            }
            Loop => self.player.looping = !self.player.looping,
            Page(dir) => {
                let pages = self.player.pages(self.page);
                let next =
                    (self.player.page(self.page) as i32 + dir as i32).clamp(0, pages as i32 - 1);
                self.action(io, Seek(next as u32 * self.page.size() * self.song().bar()));
            }
            Seek(t) => {
                self.stop(io);
                self.player.seek(t);
            }
            Hands => {
                self.stop(io);
                let hands = self.player.hands.next();
                let mut practice = Practice::new(self.song(), hands);
                if practice.hands != hands {
                    self.notice("That part is empty. Showing both hands.");
                }
                practice.timed = self.player.timed;
                practice.looping = self.player.looping;
                self.player = practice;
            }
            Timed => {
                self.stop(io);
                self.player.timed = !self.player.timed;
                if self.player.timed {
                    self.notice("Play the first target to start the clock");
                }
            }
            Pedal => self.perform(
                io,
                Event::new(dsp::PEDAL, 0, if self.pedal > 0. { 0. } else { 1. }),
            ),
            Panic => self.silence(io),
            Octave(d) => self.octave = (self.octave + d).clamp(-2, 2),
            Import => io.import(),
            Songbook => io.songbook(),
            Remove(i) => {
                if self.imported(i) {
                    self.dialog = Some(Dialog::Remove(i));
                }
            }
            ConfirmRemove => {
                if let Some(Dialog::Remove(i)) = self.dialog
                    && self.imported(i)
                {
                    self.library.remove(i);
                    if self.selected == i {
                        self.stop(io);
                        self.selected = i.min(self.library.len() - 1);
                        self.player = Practice::new(self.song(), music::practice::Hands::Both);
                        self.bpm = self.song().bpm;
                        self.click(io);
                    } else if self.selected > i {
                        self.selected -= 1;
                    }
                    self.dialog = None;
                    if self.library.len() == self.original_count {
                        self.filter = 0;
                    }
                    self.save_later();
                    self.notice("Score removed from this library");
                }
            }
            Output(dir) => {
                self.silence(io);
                io.output(dir, self.patch);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Buffer(dir) => {
                const SIZES: [u32; 6] = [0, 64, 128, 256, 512, 1024];
                let current = SIZES
                    .iter()
                    .position(|&size| size == self.buffer_frames)
                    .unwrap_or(3);
                self.buffer_frames = SIZES
                    [(current as isize + dir as isize).rem_euclid(SIZES.len() as isize) as usize];
                self.silence(io);
                io.change_buffer(self.buffer_frames, self.patch);
                self.save_later();
            }
            Midi(dir) => {
                self.silence(io);
                io.midi(dir);
            }
            Refresh => {
                self.silence(io);
                io.refresh(self.patch);
            }
            Learn(id) => {
                self.learn = if self.learn == Some(id) {
                    None
                } else {
                    Some(id)
                }
            }
            Restore => {
                self.mapping = Map::default();
                self.learn = None;
                self.save_later();
                self.notice("Default control assignments restored");
            }
            LibraryPage(d) => {
                let pages = self.filtered().len().div_ceil(self.per_page).max(1);
                self.library_page =
                    (self.library_page as isize + d as isize).clamp(0, pages as isize - 1) as usize;
            }
            Filter(i) => {
                self.filter = i;
                self.library_page = 0;
            }
            ToggleRange => {
                self.full = !self.full;
                self.save_later();
            }
            Mute => {
                let old = self.patch.0[VOLUME];
                if old > 0. {
                    self.prev_volume = old;
                }
                self.set_param(io, VOLUME, if old > 0. { 0. } else { self.prev_volume });
            }
            Param(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn library_play_follows_visible_cards_across_filters_and_resize() {
        let mut s = Session {
            tab: Tab::Library,
            ..Default::default()
        };
        let cards = s.filtered();
        assert_eq!(cards[s.focused_card(&cards).unwrap()], s.selected);
        s.filter = 4;
        let advanced = s.filtered();
        assert_eq!(s.focused_card(&advanced), Some(0));
        assert_eq!(s.library[advanced[0]].level, 4);
        s.filter = 5;
        assert_eq!(s.focused_card(&s.filtered()), None);

        s.filter = 0;
        s.library_page = 1;
        assert_eq!(s.focused_card(&cards), Some(8));
        let id = cards[14];
        s.preview = Some((
            id,
            Practice::new(&s.library[id], music::practice::Hands::Both),
        ));
        for (w, h) in [(390., 844.), (768., 1024.), (1440., 900.)] {
            crate::ui::Layout::new(w, h, 1.).configure(&mut s);
            assert_eq!(s.library_page, 14 / s.per_page);
            assert_eq!(s.focused_card(&cards), Some(14));
        }
    }

    #[test]
    fn saved_imports_follow_new_originals_without_losing_selection() {
        let mut score = music::originals().remove(0);
        score.title = "My arrangement".into();
        let legacy = serde_json::json!({"scores": [score], "last": 8});
        let session = Session::from_saved(serde_json::from_value(legacy).unwrap());
        assert!(session.imported(session.selected));
        assert_eq!(session.song().title, "My arrangement");
        let new = Saved {
            last: 8,
            original_count: 16,
            ..Default::default()
        };
        assert_eq!(
            Session::from_saved(new).song().title,
            "Where the River Turns"
        );
    }

    #[test]
    fn delayed_frames_grade_each_midi_strike_at_its_own_time() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut frame = FrameClock {
            end: at(1350),
            remaining: 1.35,
        };
        let mut p = Practice::new(&music::originals()[0], Hands::Right);
        p.timed = true;
        let mut events = vec![];
        // At 120 BPM the first three melody pitches fall at 0, 500, 750 ms.
        // Both early and late strikes arrived within the same slow frame.
        for (ms, key) in [(100, 64), (570, 67), (870, 69)] {
            p.update(frame.advance_to(at(ms)), 120, &mut events);
            p.strike(key);
            if key == 67 {
                assert!((p.timing.unwrap() * 1000. / 96. + 30.).abs() < 0.001);
            }
        }
        assert_eq!(p.hits, 3);
        assert_eq!(p.misses, 0);
        assert!((p.timing.unwrap() * 1000. / 96. - 20.).abs() < 0.001);
        // Out-of-order packets cannot move the clock backwards.
        assert_eq!(frame.advance_to(at(800)), 0.);
        assert!((frame.remaining - 0.48).abs() < 1e-9);
    }
}
