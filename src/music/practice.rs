use super::{Q, Song};
use piano_engine::{DEMO, DEMO_ORIGIN, DEMO_PEDAL, Event};

// Keep music playing during expensive page turns and slow browser paints.
// The audio thread can cancel this queue instantly on a transport change.
const LOOK_AHEAD: f64 = 2.5;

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
    /// Horizontal resolution for both hands, stable when switching parts.
    pub columns: u32,
    pub goals: Vec<Goal>,
    pub index: usize,
    pub pressed: Vec<u8>,
    pub played: Vec<u8>,
    pub expected: Vec<u8>,
    pub feedback_tick: u32,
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
    pulse: u32,
    // The written ticks always drive grading. Only the listening clock
    // stretches time between bar lines, and never against a metronome.
    pub steady: bool,
    pub pedal: bool,
    time_map: Vec<f64>,
    schedule: Vec<(u32, Event)>,
    origin: Option<(u16, bool, f64)>,
    queue: usize,
    dirty: bool,
    just_started: bool,
}

impl Practice {
    pub fn new(song: &Song, hands: Hands) -> Self {
        let shortest = song.notes.iter().map(|n| n.len).min().unwrap_or(Q);
        let mut p = Self {
            hands,
            columns: song.bar().div_ceil(shortest).clamp(8, 16),
            bar: song.bar(),
            pulse: song.pulse(),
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
            let release = n.start
                + if song.edition.measures.is_empty() {
                    (n.len * 95 / 100).max(1)
                } else {
                    n.len.saturating_sub(1).max(1)
                };
            p.schedule
                .push((n.start, Event::demo(n.key, n.velocity, 0.)));
            p.schedule
                .push((release.min(next[n.key as usize]), Event::demo(n.key, 0, 0.)));
            next[n.key as usize] = n.start;
        }
        for (down, up) in song.pedals() {
            p.schedule.push((down, Event::new(DEMO_PEDAL, 0, 1.)));
            p.schedule.push((up, Event::new(DEMO_PEDAL, 0, 0.)));
        }
        p.schedule.sort_by_key(|&(t, e)| (t, e.value != 0., e.key));
        let mut time = 0.;
        for &pct in song.edition.measures.iter().flat_map(|m| &m.pacing) {
            p.time_map.push(time);
            time += f64::from(p.pulse) * f64::from(pct) * 0.01;
        }
        p.time_map.push(time);
        p.reset();
        p
    }

    fn clock(&self, tick: f64, steady: bool) -> f64 {
        if steady || self.time_map.len() < 2 {
            return tick;
        }
        let pos = tick / f64::from(self.pulse);
        let i = (pos as usize).min(self.time_map.len() - 2);
        let a = self.time_map[i];
        a + (pos - i as f64) * (self.time_map[i + 1] - a)
    }

    fn score_tick(&self, clock: f64, steady: bool) -> f64 {
        if steady || self.time_map.len() < 2 {
            return clock;
        }
        let i = self
            .time_map
            .partition_point(|t| *t <= clock)
            .saturating_sub(1)
            .min(self.time_map.len() - 2);
        let a = self.time_map[i];
        f64::from(self.pulse) * (i as f64 + (clock - a) / (self.time_map[i + 1] - a))
    }

    /// Performance seconds and audio messages for the offline renderer.
    pub fn performance(&self, bpm: u16) -> impl Iterator<Item = (f64, Event)> + '_ {
        self.schedule.iter().map(move |&(t, e)| {
            (
                self.clock(f64::from(t), self.steady) * 60. / (f64::from(bpm) * f64::from(Q)),
                e,
            )
        })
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
        self.origin = None;
        self.visible = self.queue;
        self.sounding.clear();
        self.pedal = false;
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
        self.feedback_tick = t;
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

    /// At a page turn or a resume, pick up fingers already on the keys
    /// quietly. Never synthesize extra grading targets for held pitches.
    fn resume(&mut self, events: &mut Vec<Event>) {
        let mut held = [0u8; 128];
        self.pedal = false;
        for &(_, e) in &self.schedule[..self.queue] {
            if e.kind == DEMO_PEDAL {
                self.pedal = e.value > 0.;
            } else {
                held[e.key as usize] = e.value as u8;
            }
        }
        for &(tick, e) in &self.schedule[self.queue..] {
            if tick != self.current_tick() {
                break;
            }
            if e.kind == DEMO {
                held[e.key as usize] = 0;
            }
        }
        if self.pedal {
            events.push(Event::new(DEMO_PEDAL, 0, 1.));
        }
        for (key, v) in held.into_iter().enumerate().filter(|(_, v)| *v > 0) {
            self.sounding.push(key as u8);
            events.push(Event::demo(key as u8, (v - v / 4).max(1), 0.));
        }
    }

    /// All notes in a performance share one audio origin. Changing the tempo
    /// replaces the pending events in place, without restarting held notes.
    pub fn update(&mut self, delta: f64, bpm: u16, events: &mut Vec<Event>) {
        if !(self.running || self.listening) {
            return;
        }
        let speed = bpm as f64 * Q as f64 / 60.;
        let first = std::mem::take(&mut self.just_started);
        if self.listening {
            // The queue kept playing at the previous tempo between UI frames.
            // Advance to the instant of the edit on that same clock first.
            let (old_bpm, steady, _) = self.origin.unwrap_or((bpm, self.steady, 0.));
            let end = self.clock(f64::from(self.end), steady);
            let mut now = self.clock(self.tick, steady);
            if !first {
                now += delta * f64::from(old_bpm) * f64::from(Q) / 60.;
            }
            if now >= end {
                let overshoot = now - end;
                self.seek(self.start());
                self.listening = self.looping;
                events.push(Event::new(piano_engine::STOP_DEMO, 0, 0.));
                if !self.looping {
                    return;
                }
                let start = self.clock(self.tick, steady);
                now = start + overshoot % (end - start);
            }
            self.tick = self.score_tick(now, steady);
            if steady != self.steady {
                now = self.clock(self.tick, self.steady);
            }
            if !first && delta > LOOK_AHEAD {
                // A suspended tab outlived the queue. Recover the present
                // chord instead of replaying the missing passage at once.
                events.push(Event::new(piano_engine::STOP_DEMO, 0, 0.));
                self.origin = None;
                self.queue = self
                    .schedule
                    .partition_point(|e| f64::from(e.0) < self.tick);
                self.visible = self.queue;
                self.sounding.clear();
            }
            let origin = match self.origin {
                Some((tempo, steady, origin)) if tempo == bpm && steady == self.steady => origin,
                previous => {
                    if previous.is_some() {
                        let next = self
                            .schedule
                            .partition_point(|e| f64::from(e.0) <= self.tick);
                        events.push(Event::retime_demo(self.queue.saturating_sub(next)));
                        self.queue = next;
                    } else {
                        events.push(Event::new(DEMO_ORIGIN, 0, 0.));
                        self.resume(events);
                    }
                    self.origin = Some((bpm, self.steady, now));
                    now
                }
            };
            while let Some(&(t, e)) = self.schedule.get(self.queue) {
                let at = self.clock(f64::from(t), self.steady);
                if at > now + speed * LOOK_AHEAD {
                    break;
                }
                events.push(Event {
                    delay: ((at - origin) / speed).max(0.) as f32,
                    ..e
                });
                self.queue += 1;
            }
            while let Some(&(t, e)) = self.schedule.get(self.visible) {
                if t as f64 > self.tick {
                    break;
                }
                if e.kind == DEMO_PEDAL {
                    self.pedal = e.value > 0.;
                } else if e.kind == DEMO && e.value > 0. {
                    self.sounding.push(e.key);
                } else {
                    self.sounding.retain(|key| *key != e.key);
                }
                self.visible += 1;
            }
            self.index = self
                .goals
                .partition_point(|g| g.tick as f64 <= self.tick)
                .saturating_sub(1);
        } else {
            self.tick += delta * speed;
            while self.running && self.tick > self.goals[self.index].tick as f64 + 0.45 * Q as f64 {
                self.misses += (self.target().len() - self.pressed.len()) as u32;
                self.expected = self.target().to_vec();
                self.feedback_tick = self.goals[self.index].tick;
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
        assert_eq!(lib.len(), 16);
        let page = Page {
            bars: 4,
            systems: 2,
        };
        for song in lib {
            assert!(song.notes.iter().all(|n| (36..=96).contains(&n.key)));
            assert!(song.bars() >= 16);
            let mut released = [0; 128];
            for n in &song.notes {
                assert!(
                    n.start >= released[n.key as usize],
                    "overlap in {} on key {}",
                    song.title,
                    n.key
                );
                released[n.key as usize] = n.start + n.len;
            }
            for hands in [Hands::Both, Hands::Left, Hands::Right] {
                let mut p = Practice::new(&song, hands);
                assert_eq!(p.hands, hands);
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
    fn listening_matches_the_render_and_click_keeps_written_time() {
        for song in originals() {
            for steady in [false, true] {
                let mut p = Practice::new(&song, Hands::Both);
                p.steady = steady;
                let duration = p.clock(p.end as f64, steady) * 60. / f64::from(song.bpm * Q as u16);
                if steady {
                    assert_eq!(p.clock(p.end as f64, steady), p.end as f64);
                } else {
                    assert!((duration - f64::from(song.seconds())).abs() < 0.0001);
                }
                let expected: Vec<_> = p.performance(song.bpm).collect();
                let mut i = 0;
                let mut events = vec![];
                p.listen();
                let mut elapsed = 0.;
                for frame in 0..20_000 {
                    let dt = [0.009, 0.032, 0.017, 0.066][frame % 4];
                    if frame > 0 {
                        elapsed += dt;
                    }
                    p.update(dt, song.bpm, &mut events);
                    for e in events.drain(..) {
                        if matches!(e.kind, piano_engine::STOP_DEMO | DEMO_ORIGIN) {
                            continue;
                        }
                        let (time, event) = expected[i];
                        assert_eq!(event, Event { delay: 0., ..e });
                        assert!(
                            (time - f64::from(e.delay)).abs() < 0.00001,
                            "{} event {i}",
                            song.title
                        );
                        assert!(time + 1e-7 >= elapsed && time <= elapsed + LOOK_AHEAD + 1e-7);
                        i += 1;
                    }
                    if !p.listening {
                        break;
                    }
                }
                assert!(!p.listening && !p.pedal && p.sounding.is_empty());
                assert_eq!(i, expected.len());
                assert!((elapsed - duration).abs() < 0.067);
                assert!(p.accuracy().is_none());
            }
        }
    }
    #[test]
    fn tempo_changes_only_affect_time_after_the_control_moved() {
        let song = &originals()[0];
        let mut p = Practice::new(song, Hands::Both);
        let mut events = vec![];
        p.listen();
        p.update(0., 60, &mut events);
        p.update(0.9, 60, &mut events);
        events.clear();
        // 1.05 s to the second quarter in this phrase. The previous
        // 120 ms sounded at 60 BPM. Only the last 30 ms should halve.
        p.update(0.12, 120, &mut events);
        assert_eq!(p.sounding, [48, 64]);
        let attack = events
            .iter()
            .find(|e| e.kind == DEMO && e.value > 0.)
            .unwrap();
        assert_eq!(attack.key, 67);
        assert!((attack.delay - 0.015).abs() < 1e-6);
        let hold = p.tick;
        p.steady = true;
        events.clear();
        p.update(0., 120, &mut events);
        assert!((p.tick - hold).abs() < 1e-6);
        let attack = events
            .iter()
            .find(|e| e.kind == DEMO && e.value > 0.)
            .unwrap();
        assert_eq!(attack.key, 67);
        assert!((attack.delay - 0.015 / 1.05).abs() < 1e-6);
    }
    #[test]
    fn resuming_a_suspended_tab_restores_only_the_current_chord() {
        let song = &originals()[0];
        let mut events = vec![];
        let mut p = Practice::new(song, Hands::Both);
        p.listen();
        p.update(0., 60, &mut events);
        events.clear();
        p.update(4.45, 60, &mut events);
        let strikes: Vec<_> = events
            .iter()
            .filter(|e| e.kind == DEMO && e.value > 0. && e.delay == 0.)
            .map(|e| e.key)
            .collect();
        assert_eq!(events[0].kind, piano_engine::STOP_DEMO);
        assert_eq!(events[1].kind, DEMO_ORIGIN);
        assert_eq!(strikes, [47, 62]);
        assert_eq!(strikes, p.sounding);
        assert!(p.pedal);
    }
    #[test]
    fn seeking_into_a_tie_recovers_the_held_pitch_without_a_new_target() {
        let song = &originals()[0];
        let mut p = Practice::new(song, Hands::Both);
        p.seek(song.bar());
        assert_eq!(p.target(), [47]); // D4 is still tied to the preceding bar.
        let mut events = vec![];
        p.listen();
        p.update(0., song.bpm, &mut events);
        assert!(p.sounding.contains(&62) && p.sounding.contains(&47));
        assert_eq!(
            events
                .iter()
                .filter(|e| e.key == 62 && e.value > 0.)
                .count(),
            1
        );
        p.listen();
        p.seek(song.bar() + 12);
        p.listen();
        events.clear();
        p.update(0., song.bpm, &mut events);
        assert!(p.pedal);
        assert!(events.iter().any(|e| e.kind == DEMO_PEDAL && e.value == 1.));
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
        assert_eq!(events.len(), p.schedule.len() + 2);
    }
    #[test]
    fn demo_tracks_sustained_notes_and_skips_leading_empty_bars() {
        let lib = originals();
        let mut left = Practice::new(&lib[1], Hands::Left);
        assert_eq!(left.current_tick(), 8 * lib[1].bar());
        left.listen();
        let mut events = vec![];
        left.update(0.016, 60, &mut events);
        assert_eq!(events[0].kind, DEMO_ORIGIN);
        assert_eq!(events[1].kind, DEMO);
        assert_eq!(
            events[1].value as u8,
            lib[1].notes.iter().find(|n| n.bass).unwrap().velocity
        );
        assert_eq!(events[1].delay, 0.);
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
