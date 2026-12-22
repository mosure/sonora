//! Common timeline for engraving, listening and practice. All times are
//! integer ticks so a chord has exactly one target even after many pages.
pub mod import;
mod pieces;
pub mod practice;

pub use pieces::originals;
use serde::{Deserialize, Serialize};

pub const Q: u32 = 48;
pub const E: u32 = Q / 2;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub key: u8,
    pub start: u32,
    pub len: u32,
    pub velocity: u8,
    pub bass: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub composer: String,
    pub style: String,
    pub level: u8,
    pub bpm: u16,
    pub meter: [u8; 2],
    pub notes: Vec<Note>,
}

impl Song {
    pub fn bar(&self) -> u32 {
        self.meter[0] as u32 * Q * 4 / self.meter[1] as u32
    }
    pub fn bars(&self) -> u32 {
        self.notes
            .iter()
            .map(|n| n.start + n.len)
            .max()
            .unwrap_or(1)
            .div_ceil(self.bar())
    }
    pub fn seconds(&self) -> f32 {
        (self.bar() * self.bars()) as f32 / Q as f32 * 60. / self.bpm as f32
    }
    pub fn normalize(&mut self) -> Result<(), String> {
        if self.meter[0] == 0 || self.meter[0] > 32 || ![1, 2, 4, 8, 16].contains(&self.meter[1]) {
            return Err("Unsupported time signature".into());
        }
        self.bpm = self.bpm.clamp(30, 240);
        self.notes.retain(|n| {
            (21..=108).contains(&n.key) && n.start <= Q * 50000 && n.len > 0 && n.len <= Q * 256
        });
        if self.notes.is_empty() {
            return Err("No playable piano notes".into());
        }
        if self.notes.len() > 60000 {
            return Err("Please use a shorter score (60,000 notes or fewer)".into());
        }
        self.notes
            .sort_by_key(|n| (n.start, n.key, std::cmp::Reverse(n.len)));
        self.notes.dedup_by_key(|n| (n.start, n.key));
        Ok(())
    }
    pub fn at_bar(&self, bar: u32) -> &[Note] {
        let a = self.notes.partition_point(|n| n.start < bar * self.bar());
        let b = self
            .notes
            .partition_point(|n| n.start < (bar + 1) * self.bar());
        &self.notes[a..b]
    }
    pub fn difficulty(&self) -> &'static str {
        match self.level {
            1 => "Beginner",
            2 => "Easy",
            3 => "Intermediate",
            4 => "Advanced",
            _ => "Imported",
        }
    }
}

pub fn name(key: u8) -> String {
    let letter = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ][key as usize % 12];
    format!("{letter}{}", key as i16 / 12 - 1)
}
pub fn chord(keys: &[u8]) -> String {
    keys.iter().map(|k| name(*k)).collect::<Vec<_>>().join("  ")
}

pub fn pitch(step: &str, octave: i16, alter: i16) -> Option<u8> {
    let n = match step {
        "C" => 0,
        "D" => 2,
        "E" => 4,
        "F" => 5,
        "G" => 7,
        "A" => 9,
        "B" => 11,
        _ => return None,
    };
    let key = (octave as i32 + 1) * 12 + n + alter as i32;
    (21..=108).contains(&key).then_some(key as u8)
}
