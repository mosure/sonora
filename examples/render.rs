//! Export an original from the library, or a local MIDI/MusicXML score, to
//! stereo PCM. Index numbers for both scores and presets start at 1.
use piano::music::{
    self, Q,
    practice::{Hands, Practice},
};
use piano_engine::{Bank, Engine, Event, PRESETS};
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        eprintln!(
            "Usage: cargo run --release --example render -- <score number or file> <preset number> <output.wav>"
        );
        for (i, s) in music::originals().iter().enumerate() {
            eprintln!("Score {}  {}", i + 1, s.title);
        }
        for (i, p) in PRESETS.iter().enumerate() {
            eprintln!("Piano {}  {}", i + 1, p.name);
        }
        return Ok(());
    }
    let song = if let Ok(id) = args[0].parse::<usize>() {
        music::originals()
            .into_iter()
            .nth(id.checked_sub(1).ok_or("Score numbers start at 1")?)
            .ok_or("Unknown score")?
    } else {
        let path = std::path::Path::new(&args[0]);
        if path.metadata()?.len() > music::import::MAX_BYTES as u64 {
            return Err("Score exceeds 8 MiB".into());
        }
        music::import::load(&args[0], &std::fs::read(path)?)?
    };
    let preset = PRESETS
        .get(
            args[1]
                .parse::<usize>()?
                .checked_sub(1)
                .ok_or("Preset numbers start at 1")?,
        )
        .ok_or("Unknown preset")?;
    let rate = 48000;
    let player = Practice::new(&song, Hands::Both);
    let mut engine = Engine::new(
        rate,
        Bank::decode(include_bytes!("../assets/sounds/grand.bank"))?,
    );
    engine.set_patch(preset.patch);
    let time = |tick: u32| (rate as u64 * tick as u64 * 60) / (song.bpm as u64 * Q as u64);
    let frames = time(song.bar() * song.bars()) + rate as u64 * 3;
    if frames >= u32::MAX as u64 / 6 {
        return Err("Too long for a WAV file".into());
    }
    let mut file = hound::WavWriter::create(
        &args[2],
        hound::WavSpec {
            channels: 2,
            sample_rate: rate,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    let mut performance = player.performance().iter().copied().peekable();
    let mut peak = 0_f32;
    for pos in 0..frames {
        while let Some(&(_, key, vel)) = performance.peek().filter(|(t, _, _)| time(*t) <= pos) {
            engine.send(Event::note(key, vel));
            performance.next();
        }
        for x in engine.next_frame() {
            peak = peak.max(x.abs());
            file.write_sample((x * 8_388_607.).round() as i32)?;
        }
    }
    file.finalize()?;
    println!(
        "{} · {} · {:.1}s · peak {:.2} dBFS",
        song.title,
        preset.name,
        frames as f64 / rate as f64,
        20. * peak.log10()
    );
    Ok(())
}
