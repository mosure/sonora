use super::{Q, Song};
use piano_engine::Event;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hands {
    #[default]
    Both,
    Right,
    Left,
}
impl Hands {
    pub fn name(self) -> &'static str {
        match self {
            Self::Both => "Both hands",
            Self::Right => "Right hand",
            Self::Left => "Left hand",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Both => Self::Right,
            Self::Right => Self::Left,
            Self::Left => Self::Both,
        }
    }
    pub fn includes(self, bass: bool) -> bool {
        self == Self::Both || (self == Self::Left) == bass
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grade {
    #[default]
    Pending,
    Hit,
    Corrected,
    Missed,
}

#[derive(Default, Debug)]
pub struct Goal {
    pub tick: u32,
    pub keys: Vec<u8>,
    pub grade: Grade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub bars: u32,
    pub systems: u32,
}
impl Page {
    pub fn size(self) -> u32 {
        self.bars * self.systems
    }
}

#[derive(Default)]
pub struct Practice {
    pub hands: Hands,
    pub goals: Vec<Goal>,
    pub index: usize,
    pub pressed: Vec<u8>,
    pub played: Vec<u8>,
    pub expected: Vec<u8>,
    pub bad: bool,
    pub hits: u32,
    pub errors: u32,
    pub misses: u32,
    pub timed: bool,
    pub running: bool,
    pub listening: bool,
    pub looping: bool,
    pub tick: f64,
    pub timing: Option<f64>,
    pub sounding: Vec<u8>,
    pub visible: usize,
    end: u32,
    bar: u32,
    schedule: Vec<(u32, u8, u8)>,
    queue: usize,
    dirty: bool,
    just_started: bool,
}

impl Practice {
    pub fn new(song: &Song, hands: Hands) -> Self {
        let mut p = Self {
            hands,
            bar: song.bar(),
            end: song.bars() * song.bar(),
            ..Default::default()
        };
        for n in song.notes.iter().filter(|n| hands.includes(n.bass)) {
            if p.goals.last().is_none_or(|g| g.tick != n.start) {
                p.goals.push(Goal {
                    tick: n.start,
                    ..Default::default()
                });
            }
            p.goals.last_mut().unwrap().keys.push(n.key);
        }
        if p.goals.is_empty() && hands != Hands::Both {
            return Self::new(song, Hands::Both);
        }
        // Imported parts can overlap the same pitch. End the old note
        // before retriggering, never halfway through the new note.
        let mut next = [u32::MAX; 128];
        for n in song.notes.iter().rev().filter(|n| hands.includes(n.bass)) {
            let release = n.start + (n.len * 95 / 100).max(1);
            p.schedule.push((n.start, n.key, n.velocity));
            p.schedule
                .push((release.min(next[n.key as usize]), n.key, 0));
            next[n.key as usize] = n.start;
        }
        p.schedule.sort_by_key(|&(t, k, v)| (t, v != 0, k));
        p.reset();
        p
    }

    /// (tick, key, velocity) in performance order. Velocity zero releases the key.
    pub fn performance(&self) -> &[(u32, u8, u8)] {
        &self.schedule
    }

    pub fn finished(&self) -> bool {
        self.index >= self.goals.len() && !self.listening
    }
    pub fn current_tick(&self) -> u32 {
        (self.tick as u32).min(self.end - 1)
    }
    pub fn page(&self, layout: Page) -> u32 {
        self.current_tick() / self.bar / layout.size()
    }
    pub fn pages(&self, layout: Page) -> u32 {
        (self.end / self.bar).div_ceil(layout.size())
    }
    pub fn target(&self) -> &[u8] {
        self.goals
            .get(self.index)
            .map_or(&[], |g| g.keys.as_slice())
    }
    pub fn accuracy(&self) -> Option<u32> {
        let total = self.hits + self.misses + self.errors;
        (total > 0).then(|| (100 * self.hits + total / 2) / total)
    }
    pub fn seek(&mut self, tick: u32) {
        let tick = tick.min(self.end - 1);
        self.index = self
            .goals
            .partition_point(|g| g.tick < tick)
            .min(self.goals.len().saturating_sub(1));
        self.tick = tick as f64;
        self.queue = self.schedule.partition_point(|e| e.0 < tick);
        self.visible = self.queue;
        self.sounding.clear();
        self.just_started = false;
        self.timing = None;
        self.running = false;
        self.listening = false;
        self.pressed.clear();
        self.played.clear();
        self.expected.clear();
        self.bad = false;
        self.dirty = false;
    }
    fn start(&self) -> u32 {
        self.goals
            .first()
            .map_or(0, |g| g.tick / self.bar * self.bar)
    }
    pub fn reset(&mut self) {
        self.seek(self.start());
        self.errors = 0;
        self.hits = 0;
        self.misses = 0;
        for g in &mut self.goals {
            g.grade = Grade::Pending;
        }
    }

    pub fn listen(&mut self) {
        if self.listening {
            self.seek(self.tick as u32);
            return;
        }
        let start = if self.finished() {
            self.start()
        } else {
            self.current_tick()
        };
        self.seek(start);
        self.listening = true;
        self.just_started = true;
    }

    fn advance(&mut self, grade: Grade) {
        self.goals[self.index].grade = grade;
        self.index += 1;
        self.dirty = false;
        self.pressed.clear();
        if self.index == self.goals.len() {
            self.running = false;
            self.tick = (self.end - 1) as f64;
            if self.looping {
                self.reset();
            }
        } else if !self.running {
            self.tick = self.goals[self.index].tick as f64;
        }
    }

    pub fn strike(&mut self, key: u8) {
        if self.listening || self.finished() {
            return;
        }
        self.expected = self.target().to_vec();
        let t = self.goals[self.index].tick;
        self.timing =
            (self.running && self.expected.contains(&key)).then_some(self.tick - t as f64);
        if self.timed && !self.running && self.expected.contains(&key) {
            self.running = true;
            self.tick = t as f64;
        }
        let early = self.running && self.tick + ((Q as f64) * 0.4) < t as f64;
        self.bad = !self.expected.contains(&key) || early;
        self.played = self.pressed.clone();
        self.played.push(key);
        if self.bad {
            self.errors += 1;
            self.dirty = true;
            return;
        }
        if self.pressed.contains(&key) {
            self.played.pop();
            return;
        }
        self.pressed.push(key);
        self.hits += 1;
        if self.pressed.len() == self.expected.len() {
            self.advance(if self.dirty {
                Grade::Corrected
            } else {
                Grade::Hit
            });
        }
    }

    /// Supply a short look-ahead so chords and note releases are timed by the
    /// sample clock instead of the frame on which they become visible.
    pub fn update(&mut self, delta: f64, bpm: u16, events: &mut Vec<Event>) {
        if !(self.running || self.listening) {
            return;
        }
        let speed = bpm as f64 * Q as f64 / 60.;
        if !std::mem::take(&mut self.just_started) {
            self.tick += delta * speed;
        }
        if self.listening {
            if self.tick >= self.end as f64 {
                let overshoot = self.tick - self.end as f64;
                self.seek(self.start());
                self.listening = self.looping;
                events.push(Event::new(piano_engine::STOP_DEMO, 0, 0.));
                if !self.looping {
                    return;
                }
                self.tick += overshoot % ((self.end - self.start()) as f64);
            }
            while let Some(&(t, k, v)) = self.schedule.get(self.queue) {
                let delay = (t as f64 - self.tick) / speed;
                if delay > 0.105 {
                    break;
                }
                // Avoid a burst of stale attacks when a hidden browser tab
                // resumes. Still send note-offs to retire existing voices.
                if delay > -0.150 || v == 0 {
                    events.push(Event::demo(k, v, delay.max(0.) as f32));
                }
                self.queue += 1;
            }
            while let Some(&(t, k, v)) = self.schedule.get(self.visible) {
                if t as f64 > self.tick {
                    break;
                }
                if v > 0 {
                    self.sounding.push(k);
                } else {
                    self.sounding.retain(|key| *key != k);
                }
                self.visible += 1;
            }
            self.index = self
                .goals
                .partition_point(|g| g.tick as f64 <= self.tick)
                .saturating_sub(1);
        } else {
            while self.running && self.tick > self.goals[self.index].tick as f64 + 0.45 * Q as f64 {
                self.misses += (self.target().len() - self.pressed.len()) as u32;
                self.expected = self.target().to_vec();
                self.played = self.pressed.clone();
                self.bad = true;
                self.timing = None;
                self.advance(Grade::Missed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::originals;
    #[test]
    fn every_piece_completes_and_turns_pages_in_each_hand() {
        let lib = originals();
        assert_eq!(lib.len(), 8);
        let page = Page {
            bars: 4,
            systems: 2,
        };
        for song in lib {
            assert!(song.notes.iter().all(|n| (36..=96).contains(&n.key)));
            assert!(song.bars() >= 16);
            for hands in [Hands::Both, Hands::Left, Hands::Right] {
                let mut p = Practice::new(&song, hands);
                for i in 0..p.goals.len() {
                    assert_eq!(p.index, i);
                    let target = p.target().to_owned();
                    for k in target.into_iter().rev() {
                        p.strike(k);
                    }
                    if let Some(g) = p.goals.get(i + 1) {
                        assert_eq!(p.page(page), g.tick / song.bar() / 8);
                    }
                }
                assert!(p.finished());
                assert_eq!(p.accuracy(), Some(100));
            }
        }
    }
    #[test]
    fn wrong_extra_and_duplicate_keys_do_not_skip_a_chord() {
        let mut p = Practice::new(&originals()[0], Hands::Both);
        assert_eq!(p.target(), [48, 64]);
        p.strike(60);
        p.strike(64);
        p.strike(64);
        assert_eq!(p.index, 0);
        p.strike(48);
        assert_eq!(p.index, 1);
        assert_eq!(p.accuracy(), Some(67));
        assert_eq!(p.goals[0].grade, Grade::Corrected);
        assert_eq!(p.expected, [48, 64]);
        assert_eq!(p.played, [64, 48]);
    }
    #[test]
    fn timed_counts_omissions_demo_never_scores() {
        let mut p = Practice::new(&originals()[0], Hands::Both);
        p.timed = true;
        p.strike(48);
        p.update(0., 60, &mut vec![]);
        p.update(0.6, 60, &mut vec![]);
        assert_eq!(p.misses, 1);
        p.reset();
        p.listen();
        let mut events = vec![];
        for _ in 0..3000 {
            p.update(0.05, 120, &mut events);
        }
        assert!(!p.listening && p.accuracy().is_none());
        assert_eq!(events.len(), p.schedule.len() + 1);
    }
    #[test]
    fn demo_tracks_sustained_notes_and_skips_leading_empty_bars() {
        let lib = originals();
        let mut left = Practice::new(&lib[1], Hands::Left);
        assert_eq!(left.current_tick(), 8 * lib[1].bar());
        left.listen();
        let mut events = vec![];
        left.update(0.016, 60, &mut events);
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].value as u8,
            lib[1].notes.iter().find(|n| n.bass).unwrap().velocity
        );
        assert_eq!(events[0].delay, 0.);
        let mut p = Practice::new(&lib[0], Hands::Both);
        p.listen();
        p.update(0.01, 60, &mut vec![]);
        assert_eq!(p.sounding, [48, 64]);
        for _ in 0..50 {
            p.update(0.022, 60, &mut vec![]);
        }
        assert_eq!(p.sounding, [48, 67]);
        p.listen();
        assert!(p.sounding.is_empty());
        assert!(p.accuracy().is_none());
    }
    #[test]
    fn playing_in_time_records_early_and_late_strikes() {
        let mut p = Practice::new(&originals()[0], Hands::Right);
        p.timed = true;
        p.strike(64);
        p.update(0., 60, &mut vec![]);
        p.update(0.9, 60, &mut vec![]);
        p.strike(67);
        assert!(p.timing.unwrap() < 0.);
        p.update(0.67, 60, &mut vec![]);
        p.strike(69);
        assert!(p.timing.unwrap() > 0.);
        assert_eq!(p.hits, 3);
    }
}
