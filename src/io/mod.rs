//! Platform boundary. Only the platform backend talks to devices or the OS.
use crate::{control::Midi, music::Song};
use bevy::platform::time::Instant;
use serde::{Deserialize, Serialize};

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::*;

#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Devices {
    pub midi: String,
    pub connected: bool,
    pub surface: crate::control::Port,
    pub pad_output: bool,
    pub output: String,
    pub audio: String,
    pub active: bool,
    #[serde(default)]
    pub underrun: bool,
}

pub enum Input {
    Midi(Midi, Instant),
    Import(Result<Song, String>),
    Notice(String),
}

pub const SCOPE: usize = 512;
pub type Wave = [f32; SCOPE];
