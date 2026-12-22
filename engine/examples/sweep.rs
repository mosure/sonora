//! Exhaustive offline velocity sweep. Pass --all to cover the full preset list.
//! scripts/evaluate.py compares Concert Grand with takes outside the bank.
use piano_engine::{Bank, Engine, Event, Frame, PRESETS};
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Instant,
};
const RATE: usize = 48000;

fn main() {
    let all = std::env::args_os().skip(1).any(|s| s == "--all");
    let out = PathBuf::from(
        std::env::args_os()
            .skip(1)
            .find(|s| s != "--all")
            .unwrap_or_else(|| "target/measurements".into()),
    );
    fs::create_dir_all(&out).unwrap();
    #[cfg(feature = "samples")]
    let bank = Bank::decode(include_bytes!("../../assets/sounds/grand.bank")).unwrap();
    #[cfg(not(feature = "samples"))]
    let bank = Bank::model_only();

    let mut summary = BufWriter::new(fs::File::create(out.join("summary.csv")).unwrap());
    writeln!(
        summary,
        "preset,non_increasing,min_step_db,max_step_db,peak,latest_onset_ms"
    )
    .unwrap();
    for index in 0..if all { PRESETS.len() } else { 1 } {
        sweep(&bank, &out, index, &mut summary);
    }
}

fn sweep(bank: &Arc<Bank>, out: &Path, index: usize, summary: &mut impl Write) {
    let preset = &PRESETS[index];
    let start = Instant::now();
    let mut results = vec![vec![]; 88];
    thread::scope(|scope| {
        for (batch, group) in results.chunks_mut(11).enumerate() {
            let bank = bank.clone();
            scope.spawn(move || {
                let mut data = vec![Frame::default(); RATE * 2];
                for (offset, notes) in group.iter_mut().enumerate() {
                    let key = 21 + (batch * 11 + offset) as u8;
                    for velocity in 1..=127 {
                        let mut e = Engine::new(RATE as u32, bank.clone());
                        e.set_patch(preset.patch);
                        e.send(Event::note(key, velocity));
                        let reference = index == 0 && velocity == 59 && key.is_multiple_of(3);
                        let len = if reference { RATE * 2 } else { RATE / 4 };
                        e.render(&mut data[..len]);
                        if reference {
                            let mut file = hound::WavWriter::create(
                                out.join(format!("key-{key}.wav")),
                                hound::WavSpec {
                                    channels: 2,
                                    sample_rate: RATE as u32,
                                    bits_per_sample: 32,
                                    sample_format: hound::SampleFormat::Float,
                                },
                            )
                            .unwrap();
                            for &x in data.iter().flatten() {
                                file.write_sample(x).unwrap();
                            }
                            file.finalize().unwrap();
                        }
                        let part = &data[..RATE / 4];
                        let rms = (part
                            .iter()
                            .flatten()
                            .map(|&v| (v as f64).powi(2))
                            .sum::<f64>()
                            / (part.len() * 2) as f64)
                            .sqrt();
                        let peak = part.iter().flatten().map(|v| v.abs()).fold(0., f32::max);
                        let onset = part
                            .iter()
                            .position(|v| v[0].abs().max(v[1].abs()) >= peak * 0.04)
                            .unwrap();
                        let dx = part
                            .windows(2)
                            .map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs()))
                            .fold(0., f32::max);
                        assert!(rms.is_finite() && rms > 0. && peak < 0.98);
                        notes.push((key, velocity, rms, peak, onset, dx));
                    }
                }
            });
        }
    });
    let filename = if index == 0 {
        "velocity.csv".to_owned()
    } else {
        format!("velocity-{}.csv", index + 1)
    };
    let mut file = BufWriter::new(fs::File::create(out.join(filename)).unwrap());
    writeln!(file, "key,velocity,rms,peak,onset_ms,max_delta").unwrap();
    let mut worst = f64::INFINITY;
    let mut largest = 0_f64;
    let mut loudest = 0_f32;
    let mut latest = 0;
    let mut fall = 0;
    for notes in results {
        let mut last = 0.;
        for (k, v, rms, peak, onset, dx) in notes {
            if rms <= last {
                fall += 1;
            }
            latest = latest.max(onset);
            loudest = loudest.max(peak);
            if last > 0. {
                largest = largest.max(rms / last);
            }
            if rms / last < worst {
                worst = rms / last;
            }
            last = rms;
            writeln!(file, "{k},{v},{rms},{peak},{},{dx}", onset as f32 / 48.).unwrap();
        }
    }
    let min = 20. * worst.log10();
    let max = 20. * largest.log10();
    let onset = latest as f32 / 48.;
    println!(
        "{} · 11,176 strikes in {:.2?}, {fall} non-increasing steps, {min:.4} to {max:.4} dB",
        preset.name,
        start.elapsed()
    );
    writeln!(
        summary,
        "{},{fall},{min:.4},{max:.4},{loudest:.5},{onset:.3}",
        preset.name
    )
    .unwrap();
}
