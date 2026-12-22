//! Render a diagnostic phrase, and report the measured cost of dense sustain.
use piano_engine::*;
use std::time::Instant;

fn main() {
    let now = Instant::now();
    #[cfg(feature = "samples")]
    let bank = Bank::decode(include_bytes!("../../assets/sounds/grand.bank")).unwrap();
    #[cfg(not(feature = "samples"))]
    let bank = Bank::model_only();
    println!("Loaded bank in {:.2?}", now.elapsed());
    let mut piano = Engine::new(48000, bank);
    let args: Vec<_> = std::env::args().collect();
    piano.set_patch(PRESETS[args.get(2).map_or(0, |s| s.parse().unwrap())].patch);
    let filename = args.get(1).map_or("phrase.wav", String::as_str);
    let mut wav = hound::WavWriter::create(
        filename,
        hound::WavSpec {
            channels: 2,
            sample_rate: 48000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    piano.send(Event::new(PEDAL, 0, 1.));
    for (bar, chord) in [
        [45, 52, 60, 64, 71, 72, 76, 71],
        [41, 48, 57, 60, 67, 69, 72, 64],
        [36, 43, 52, 55, 62, 64, 67, 72],
        [43, 50, 59, 62, 69, 71, 74, 79],
    ]
    .iter()
    .enumerate()
    {
        if bar > 0 {
            piano.send(Event::new(PEDAL, 0, 0.));
        }
        for (i, key) in chord.iter().enumerate() {
            if i == 1 {
                piano.send(Event::new(PEDAL, 0, 1.));
            }
            piano.send(Event::note(*key, [89, 63, 66, 75, 81, 93, 75, 54][i]));
            for _ in 0..14400 {
                for v in piano.next_frame() {
                    wav.write_sample((v * 32767.) as i16).unwrap();
                }
            }
            piano.send(Event::note(*key, 0));
        }
    }
    for i in 0..120000 {
        if i == 60000 {
            piano.send(Event::new(PEDAL, 0, 0.));
        }
        for v in piano.next_frame() {
            wav.write_sample((v * 32767.) as i16).unwrap();
        }
    }
    wav.finalize().unwrap();
    for n in [8, 16, 32, 64] {
        for i in 0..n {
            piano.send(Event::note(i + 26, 92));
        }
        let now = Instant::now();
        for _ in 0..48000 {
            std::hint::black_box(piano.next_frame());
        }
        println!(
            "{:>2} voices: {:.1} ms / audio second",
            piano.voice_count(),
            now.elapsed().as_secs_f64() * 1000.
        );
    }
}
