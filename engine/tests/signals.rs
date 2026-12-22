use piano_engine::{patch::*, *};
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::Arc;
const RATE: usize = 48000;

fn bank() -> Arc<Bank> {
    #[cfg(feature = "samples")]
    {
        static BANK: std::sync::OnceLock<Arc<Bank>> = std::sync::OnceLock::new();
        BANK.get_or_init(|| Bank::decode(include_bytes!("../../assets/sounds/grand.bank")).unwrap())
            .clone()
    }
    #[cfg(not(feature = "samples"))]
    Bank::model_only()
}
fn piano(patch: Patch) -> Engine {
    let mut engine = Engine::new(RATE as u32, bank());
    engine.set_patch(patch);
    engine
}
fn note(patch: Patch, key: u8, v: u8, len: usize) -> Vec<Frame> {
    let mut engine = piano(patch);
    engine.send(Event::note(key, v));
    let mut samples = vec![[0.; 2]; len];
    engine.render(&mut samples);
    samples
}
fn rms(x: &[Frame]) -> f32 {
    (x.iter().flatten().map(|s| s * s).sum::<f32>() / (x.len() * 2) as f32).sqrt()
}
fn channel(x: &[Frame], c: usize) -> f32 {
    x.iter().map(|s| s[c].powi(2)).sum::<f32>() / x.len() as f32
}
fn spectrum(x: &[Frame]) -> Vec<f32> {
    let mut fft: Vec<_> = x
        .iter()
        .enumerate()
        .map(|(i, s)| {
            Complex::new(
                (s[0] + s[1])
                    * (std::f32::consts::PI * i as f32 / x.len() as f32)
                        .sin()
                        .powi(2),
                0.,
            )
        })
        .collect();
    FftPlanner::new()
        .plan_fft_forward(x.len())
        .process(&mut fft);
    fft[..x.len() / 2].iter().map(|c| c.norm_sqr()).collect()
}
fn strongest(s: &[f32], lo: usize, hi: usize) -> usize {
    (lo..=hi).max_by(|&i, &j| s[i].total_cmp(&s[j])).unwrap()
}
fn flat() -> Patch {
    let mut p = Patch::default();
    for i in [REVERB, BOARD, RESONANCE] {
        p.0[i] = 0.;
    }
    p
}

#[test]
fn playback_pedal_does_not_latch_the_pianist_or_leak_into_next_song() {
    let tail = |demo, live_pedal, playback_pedal, stop| {
        let mut e = piano(flat());
        if live_pedal {
            e.send(Event::new(PEDAL, 0, 1.));
        }
        if playback_pedal {
            e.send(Event::new(DEMO_PEDAL, 0, 1.));
            e.send(Event {
                delay: 0.12,
                ..Event::new(DEMO_PEDAL, 0, 1.)
            });
        }
        if stop {
            e.send(Event::new(STOP_DEMO, 0, 0.));
        }
        let key = |v| {
            if demo {
                Event::demo(53, v, 0.)
            } else {
                Event::note(53, v)
            }
        };
        e.send(key(80));
        let mut frames = vec![[0.; 2]; RATE / 4];
        e.render(&mut frames);
        e.send(key(0));
        e.render(&mut frames);
        e.render(&mut frames);
        rms(&frames)
    };
    let dry = tail(true, false, false, false);
    let wet = tail(true, false, true, false);
    assert!(wet > dry * 3.);
    assert_eq!(tail(false, false, true, false), dry);
    assert_eq!(tail(true, false, true, true), dry);
    assert_eq!(tail(false, true, true, true), wet);
}

#[test]
fn staggered_score_batches_share_the_same_audio_origin() {
    for rate in [44100, 48000, 96000] {
        let render = |staggered: bool| {
            let mut p = Engine::new(rate, bank());
            let mut out = vec![[0.; 2]; rate as usize];
            let mut at = 0;
            p.send(Event::new(DEMO_ORIGIN, 0, 0.));
            for (block, event) in [
                (0, Event::demo(50, 62, 0.)),
                (
                    1,
                    Event {
                        delay: 0.0625,
                        ..Event::new(DEMO_PEDAL, 0, 1.)
                    },
                ),
                (6, Event::demo(62, 84, 0.25)),
                (20, Event::demo(69, 60, 0.25)),
                (32, Event::demo(74, 73, 0.25)),
                (38, Event::demo(50, 0, 0.375)),
                (40, Event::demo(62, 0, 0.5)),
                (
                    51,
                    Event {
                        delay: 0.75,
                        ..Event::new(DEMO_PEDAL, 0, 0.)
                    },
                ),
            ] {
                let end = if staggered { block * 128 } else { 0 };
                p.render(&mut out[at..end]);
                at = end;
                p.send(event);
            }
            p.render(&mut out[at..]);
            out
        };
        let control = render(false);
        assert!(rms(&control) > 0.001);
        assert!(control == render(true), "different playback at {rate} Hz");
    }
}

#[test]
fn replacing_the_tempo_cancels_only_future_playback_events() {
    let play = |retime: bool| {
        let mut e = piano(flat());
        let mut out = vec![[0.; 2]; RATE];
        e.send(Event::new(DEMO_ORIGIN, 0, 0.));
        e.send(Event::demo(55, 70, 0.));
        e.send(Event {
            delay: 0.375,
            ..Event::note(62, 80)
        });
        if retime {
            e.send(Event::demo(72, 95, 0.5));
            e.send(Event {
                delay: 0.5,
                ..Event::new(DEMO_PEDAL, 0, 1.)
            });
        }
        e.render(&mut out[..RATE / 4]);
        if retime {
            e.send(Event::new(DEMO_ORIGIN, 0, 0.));
        }
        e.send(Event::demo(55, 0, if retime { 0.375 } else { 0.625 }));
        e.render(&mut out[RATE / 4..]);
        out
    };
    assert!(play(false) == play(true));
}

#[test]
fn tempo_edits_across_an_audio_block_never_skip_or_repeat_a_chord() {
    for rate in [44100, 48000, 96000] {
        let beat = rate / 2;
        let play = |edit: usize, replace: bool| {
            let mut engine = Engine::new(rate as u32, bank());
            let mut out = vec![[0.; 2]; rate];
            let send = |engine: &mut Engine, delay: f32| {
                engine.send(Event::demo(55, 0, delay));
                engine.send(Event::demo(62, 81, delay));
                engine.send(Event::demo(66, 72, delay));
                engine.send(Event {
                    delay,
                    ..Event::new(DEMO_PEDAL, 0, 1.)
                });
            };
            engine.send(Event::new(DEMO_ORIGIN, 0, 0.));
            engine.send(Event::demo(55, 70, 0.));
            send(&mut engine, 0.5);
            engine.send(Event {
                delay: 0.625,
                ..Event::note(79, 53)
            });
            if replace {
                engine.send(Event::demo(74, 89, 0.75));
            }
            engine.render(&mut out[..edit]);
            if replace {
                if edit > beat {
                    // The display is still just before the chord. Audio has
                    // already rendered it, so its replacement must be silent.
                    engine.send(Event::retime_demo(5));
                    send(&mut engine, 0.002);
                } else {
                    // The display already crossed the chord, which is still
                    // in the queue. Only the later D needs to move.
                    engine.send(Event::retime_demo(1));
                }
                engine.send(Event::demo(74, 89, 0.375));
            } else {
                engine.send(Event::demo(
                    74,
                    89,
                    edit.max(beat) as f32 / rate as f32 + 0.375,
                ));
            }
            engine.render(&mut out[edit..]);
            out
        };
        for edit in [beat - 128, beat, beat + 128] {
            assert!(
                play(edit, true) == play(edit, false),
                "{rate} Hz at sample {edit}"
            );
        }
    }
}

#[test]
fn velocity_ramp_is_continuous() {
    for k in [36, 60, 69, 84] {
        let curve: Vec<_> = (1..=127)
            .step_by(3)
            .map(|v| rms(&note(Patch::default(), k, v, 12000)))
            .collect();
        let worst = curve
            .windows(2)
            .map(|r| r[1] / r[0])
            .reduce(f32::min)
            .unwrap();
        println!(
            "MIDI {k}: RMS {:.5}–{:.5}, min step ratio {worst:.4}",
            curve[0], curve[42]
        );
        assert!(curve[42] > curve[0] * 10. && worst > 0.965);
    }
}

#[test]
fn tuning_stretch_and_spectral_balance() {
    let a = note(Patch::default(), 69, 100, RATE);
    let s = spectrum(&a);
    let pitch = strongest(&s, 400, 470);
    let treble = s[8000..].iter().sum::<f32>() / s.iter().sum::<f32>();
    println!("A4 peak {pitch} Hz, energy >8kHz {treble:.6}");
    assert!((438..=442).contains(&pitch));
    assert!(treble < 0.012);
    let mut p = flat();
    p.0[MODEL] = 1.;
    p.0[CHOIR] = 0.;
    p.0[STIFFNESS] = 1.;
    let s = spectrum(&note(p, 69, 110, RATE));
    assert_eq!(strongest(&s, 420, 460), 440);
    assert!(strongest(&s, 2190, 2270) > 2202);
}

#[test]
fn stereo_image_and_mono_fold() {
    for (k, side) in [(36, 0), (87, 1)] {
        let x = note(Patch::default(), k, 97, RATE / 2);
        assert!(channel(&x, side) > 1.45 * channel(&x, 1 - side));
    }
    let mut p = Patch::default();
    p.0[WIDTH] = 0.;
    assert!(note(p, 45, 81, RATE).iter().all(|s| s[0] == s[1]));
}

#[test]
fn release_pedals_and_repedal_are_continuous() {
    let take = |pedal: f32, latch: bool| {
        let mut e = piano(flat());
        e.send(Event::note(60, 89));
        let mut v = vec![[0.; 2]; RATE];
        e.render(&mut v[..10000]);
        e.send(Event::new(PEDAL, 0, pedal));
        if latch {
            e.send(Event::new(SOSTENUTO, 0, 1.));
        }
        e.send(Event::note(60, 0));
        e.render(&mut v[10000..31000]);
        e.send(Event::new(PEDAL, 0, 0.));
        e.send(Event::new(SOSTENUTO, 0, 0.));
        e.render(&mut v[31000..]);
        assert!(v[..24].iter().flatten().all(|s| *s == 0.));
        assert!(v.windows(2).all(|s| (s[1][0] - s[0][0]).abs() < 0.055));
        assert!(rms(&v[46000..]) < 0.0015);
        rms(&v[27000..30000])
    };
    let (lift, half, held, latched) = (
        take(0., false),
        take(0.5, false),
        take(1., false),
        take(0., true),
    );
    println!("Key up + 350ms RMS {lift:.6}, half {half:.6}, sustained {held:.6}");
    assert!(lift * 2. < half && half * 3. < held && (latched - held).abs() < 1e-7);
}

#[test]
fn choir_beating_and_board_change_the_decay() {
    let mut p = flat();
    p.0[MODEL] = 1.;
    p.0[DETUNE] = 0.90;
    p.0[CHOIR] = 0.;
    let one = note(p, 69, 100, RATE * 2);
    p.0[CHOIR] = 1.;
    let three = note(p, 69, 100, RATE * 2);
    let ratios: Vec<_> = three
        .as_chunks::<2400>()
        .0
        .iter()
        .zip(one.as_chunks::<2400>().0)
        .map(|(a, b)| rms(a) / rms(b))
        .collect();
    let min = ratios.iter().copied().reduce(f32::min).unwrap();
    let max = ratios.iter().copied().reduce(f32::max).unwrap();
    assert!(max > 2. * min);
    p.0[BOARD] = 1.;
    let wood = note(p, 69, 100, RATE);
    assert!(
        wood.iter()
            .zip(three)
            .any(|(l, r)| (l[0] - r[0]).abs() > 0.002)
    );
}

#[test]
fn clock_and_queued_notes_are_sample_accurate() {
    let mut e = piano(flat());
    e.send(Event::new(CLOCK, 3, 120.));
    let mut v = vec![[0.; 2]; RATE * 2];
    e.render(&mut v);
    for beat in 0..4 {
        let t = beat * RATE / 2;
        assert!(v[t + 1][0].abs() > 0. && rms(&v[t + 3000..t + RATE / 2]) == 0.);
    }
    assert_eq!(&v[..200], &v[72000..72200]);
    assert_ne!(&v[..200], &v[24000..24200]);
    e.send(Event::new(CLOCK, 0, 0.));
    e.send(Event::demo(60, 88, 0.25));
    e.render(&mut v[..12000]);
    assert_eq!(e.voice_count(), 0);
    e.next_frame();
    assert_eq!(e.voice_count(), 1);
}

#[test]
fn staggered_chord_packets_render_like_one_strike() {
    for rate in [44100, 48000, 96000] {
        let mut scheduled = Engine::new(rate, bank());
        let mut together = Engine::new(rate, bank());
        let start = (rate as f32 * 0.012).round() as usize;
        let mut silence = vec![[0.; 2]; start];
        let mut cursor = 0;
        for key in [48, 60, 64, 67] {
            let mut note = Event::note(key, 82);
            note.delay = (start - cursor) as f32 / rate as f32;
            scheduled.send(note);
            scheduled.render(&mut silence[cursor..cursor + 128]);
            cursor += 128;
        }
        scheduled.render(&mut silence[cursor..]);
        assert_eq!(scheduled.voice_count(), 0);
        together.render(&mut silence);
        for key in [48, 60, 64, 67] {
            together.send(Event::note(key, 82));
        }
        let mut actual = vec![[0.; 2]; 4096];
        let mut expected = actual.clone();
        scheduled.render(&mut actual);
        together.render(&mut expected);
        assert!(rms(&actual) > 0.001);
        assert!(actual == expected, "chord split at {rate} Hz");
    }
}

#[test]
fn all_notes_extreme_automation_and_voice_stealing() {
    for rate in [32000, 44100, 48000, 96000] {
        let mut e = Engine::new(rate, bank());
        for (i, preset) in PRESETS.iter().enumerate() {
            e.set_patch(preset.patch);
            e.send(Event::new(PEDAL, 0, 1.));
            for key in 21..=108 {
                e.send(Event::note(key, 127));
                e.send(Event::param(VOLUME, if i % 2 == 0 { 1. } else { 0.52 }));
                for _ in 0..140 {
                    let f = e.next_frame();
                    assert!(f.iter().all(|s| s.is_finite() && s.abs() < 0.981));
                }
            }
        }
        assert!(e.voice_count() <= POLYPHONY);
        e.send(Event::new(PANIC, 0, 0.));
        for _ in 0..rate * 2 {
            e.next_frame();
        }
        assert_eq!(e.voice_count(), 0);
    }
}

#[test]
fn full_keyboard_onsets_velocity_and_spectral_outliers() {
    let mut latest = 0;
    let mut peak = 0f32;
    let mut min_ratio = f32::INFINITY;
    let mut jump = 0f32;
    let mut high = 0f32;
    let mut worst_key = 0;
    let mut darkest = 0;
    let mut loudest = 0;
    let mut slowest = 0;
    let mut largest = 0;
    let mut prev_level = 0.;
    let mut step = 0f32;
    for k in 21..=108 {
        let mut soft = 0.;
        for v in [18, 50, 82, 112, 127] {
            let data = note(Patch::default(), k, v, 12000);
            let p = data.iter().flatten().map(|x| x.abs()).fold(0., f32::max);
            let first = data
                .iter()
                .position(|x| x[0].abs().max(x[1].abs()) >= p * 0.04)
                .unwrap();
            let level = rms(&data);
            if v > 18 {
                let ratio = level / soft;
                if ratio < min_ratio {
                    min_ratio = ratio;
                    darkest = k;
                }
            }
            soft = level;
            if first > latest {
                latest = first;
                slowest = k;
            }
            if peak < p {
                peak = p;
                loudest = k;
            }
            let d = data
                .windows(2)
                .map(|s| (s[1][0] - s[0][0]).abs().max((s[1][1] - s[0][1]).abs()))
                .fold(0., f32::max);
            if jump < d {
                jump = d;
                largest = k;
            }
            if v == 127 {
                let spec = spectrum(&data);
                let ratio = spec[3500..].iter().sum::<f32>() / spec.iter().sum::<f32>();
                if high < ratio {
                    high = ratio;
                    worst_key = k;
                }
                if prev_level > 0. {
                    let db = (20. * (level / prev_level).log10()).abs();
                    step = step.max(db);
                }
                prev_level = level;
            }
            assert!(level.is_finite() && level > 0.0001, "inaudible {k} / {v}");
        }
    }
    println!(
        "88 keys x 5 dynamics: max onset {:.2} ms ({slowest}), peak {peak:.4} ({loudest}), min velocity ratio {min_ratio:.4} ({darkest}), max delta {jump:.4} ({largest}), >14kHz {high:.6} ({worst_key}), largest adjacent dB {step:.2}",
        latest as f32 / 48.
    );
    assert!(latest < 1200 && peak < 0.98 && min_ratio > 1. && high < 0.01 && step < 6.);
}

#[test]
fn low_register_is_warmer_at_pianissimo() {
    let centroid = |v| {
        let s = spectrum(&note(Patch::default(), 48, v, RATE / 2));
        s.iter()
            .enumerate()
            .map(|(i, x)| i as f32 * 2. * x)
            .sum::<f32>()
            / s.iter().sum::<f32>()
    };
    let (p, f) = (centroid(23), centroid(118));
    println!("C3 spectral centroid {p:.2} -> {f:.2} Hz");
    assert!(p * 1.05 < f);
}

#[test]
fn sostenuto_releases_later_notes_and_pedal_can_catch_decay() {
    let mut e = piano(flat());
    e.send(Event::note(60, 100));
    e.send(Event::new(SOSTENUTO, 0, 1.));
    e.send(Event::note(69, 100));
    e.send(Event::note(60, 0));
    e.send(Event::note(69, 0));
    let mut data = vec![[0.; 2]; RATE];
    e.render(&mut data);
    assert_eq!(e.voice_count(), 1);
    let mut e = piano(flat());
    e.send(Event::note(60, 95));
    e.render(&mut data[..8600]);
    e.send(Event::note(60, 0));
    e.render(&mut data[8600..10300]);
    e.send(Event::new(PEDAL, 0, 1.));
    e.render(&mut data[10300..]);
    assert!(rms(&data[36000..]) > 0.002);
}

#[test]
fn tail_energy_room_and_sympathetic_coupling() {
    let energy = |board: f32, room: f32, resonance: f32| {
        let mut p = flat();
        p.0[BOARD] = board;
        p.0[REVERB] = room;
        p.0[RESONANCE] = resonance;
        let mut e = piano(p);
        e.send(Event::note(53, 112));
        e.send(Event::new(PEDAL, 0, 1.));
        let mut data = vec![[0.; 2]; RATE * 2];
        e.render(&mut data[..12000]);
        e.send(Event::note(53, 0));
        e.send(Event::new(PEDAL, 0, 0.));
        e.render(&mut data[12000..]);
        (rms(&data[40000..55000]), rms(&data[84000..]), data)
    };
    let dry = energy(0., 0., 0.);
    let room = energy(0., 1., 0.);
    let strings = energy(0., 0., 1.);
    assert!(room.0 > dry.0 * 5. && room.1 < room.0 * 0.3);
    let difference = strings
        .2
        .iter()
        .zip(&dry.2)
        .map(|(a, b)| (a[0] - b[0]).abs())
        .fold(0., f32::max);
    assert!(difference > 0.002);
}

#[test]
fn panic_fades_room_and_preserves_new_strikes() {
    let mut e = piano(PRESETS[5].patch);
    let mut data = vec![[0.; 2]; RATE / 2];
    e.send(Event::new(PEDAL, 0, 1.));
    e.send(Event::new(CLOCK, 4, 120.));
    e.send(Event::note(48, 112));
    e.send(Event::demo(59, 101, 0.35));
    e.render(&mut data[..9000]);
    e.send(Event::new(PANIC, 0, 0.));
    e.render(&mut data[9000..]);
    assert!(rms(&data[8400..9000]) > 0.005);
    assert!(
        data[8999..9250]
            .windows(2)
            .all(|x| (x[0][0] - x[1][0]).abs() < 0.065)
    );
    assert!(data[9200..].iter().flatten().all(|x| *x == 0.));
    assert_eq!(e.voice_count(), 0);
    e.send(Event::new(PANIC, 0, 0.));
    e.send(Event::note(75, 88));
    e.render(&mut data);
    assert!(rms(&data[1200..]) > 0.005);
    assert_eq!(e.voice_count(), 1);
}

#[test]
fn pitch_bend_and_expression_are_smoothed() {
    let mut e = piano(flat());
    let mut data = vec![[0.; 2]; RATE * 2];
    e.send(Event::note(69, 114));
    e.render(&mut data[..12000]);
    e.send(Event::new(BEND, 0, 1.));
    e.render(&mut data[12000..72000]);
    let bent = strongest(&spectrum(&data[24000..72000]), 430, 510);
    println!("A4 at full wheel {bent} Hz");
    assert!((492..=496).contains(&bent));
    e.send(Event::new(EXPRESSION, 0, 0.));
    e.render(&mut data[72000..]);
    assert!(rms(&data[74000..]) < 0.0001);
    for start in [12000, 72000] {
        assert!(
            data[start - 1..start + 128]
                .windows(2)
                .all(|x| (x[0][0] - x[1][0]).abs() < 0.04)
        );
    }
}

#[test]
fn retrigger_and_stolen_voice_preserve_the_waveform() {
    // Drop the least energetic voice on the 65th attack. The first samples
    // must be close to a control run with no event, even under the pedal.
    let mut e = piano(flat());
    let mut reference = piano(flat());
    for piano in [&mut e, &mut reference] {
        piano.send(Event::new(PEDAL, 0, 1.));
        for k in 21..85 {
            piano.send(Event::note(k, if k == 45 { 77 } else { 103 }));
            for _ in 0..48 {
                piano.next_frame();
            }
        }
        piano.send(Event::note(45, 0));
        for _ in 0..1300 {
            piano.next_frame();
        }
    }
    e.send(Event::note(91, 100));
    assert_eq!(e.voice_count(), POLYPHONY);
    for i in 0..20 {
        let (frame, control) = (e.next_frame(), reference.next_frame());
        assert!(
            (frame[0] - control[0]).abs() < 0.006,
            "sample {i}: {frame:?} vs {control:?}"
        );
    }
    let mut e = piano(flat());
    let mut data = vec![[0.; 2]; RATE];
    for chunk in data.chunks_mut(2300) {
        e.send(Event::note(57, 95));
        e.render(chunk);
    }
    assert!(data.windows(2).all(|x| (x[0][0] - x[1][0]).abs() < 0.07));
}

#[test]
fn metronome_level_meter_and_toggle_are_independent_of_notes() {
    let mut p = piano(flat());
    let mut buf = vec![[0.; 2]; RATE];
    p.send(Event::new(CLICK_MIX, 0, 0.3));
    p.send(Event::new(CLOCK, 3, 240.));
    p.render(&mut buf);
    for i in 1..4 {
        assert_eq!(&buf[..2048], &buf[12000 * i..12000 * i + 2048]);
    }
    let low = rms(&buf);
    p.send(Event::new(CLICK_MIX, 0, 0.6));
    p.render(&mut buf);
    assert!((rms(&buf) / low - 2.).abs() < 0.001);
    p.send(Event::new(CLICK_MIX, 1, 0.));
    p.render(&mut buf);
    assert_eq!(rms(&buf), 0.);
    p.send(Event::note(60, 100));
    p.render(&mut buf);
    assert!(rms(&buf) > 0.01);
}

#[test]
fn resuming_between_beats_preserves_the_next_downbeat() {
    let mut p = piano(flat());
    let mut output = vec![[0.; 2]; RATE];
    p.send(Event::new(CLOCK, 3, 120.));
    p.send(Event::new(CLOCK_POSITION, 0, 1.5));
    p.render(&mut output);
    assert_eq!(rms(&output[..RATE / 4]), 0.);
    let mut reference = piano(flat());
    reference.send(Event::new(CLOCK, 3, 120.));
    let mut beats = vec![[0.; 2]; RATE];
    reference.render(&mut beats);
    assert_eq!(
        &output[RATE / 4..RATE / 4 + 2400],
        &beats[RATE / 2..RATE / 2 + 2400]
    );
    assert_eq!(&output[3 * RATE / 4..3 * RATE / 4 + 2400], &beats[..2400]);
}

#[cfg(feature = "samples")]
#[test]
fn treble_uses_the_same_stretch_in_both_layers() {
    let mut sample = flat();
    sample.0[MODEL] = 0.;
    let mut model = flat();
    model.0[MODEL] = 1.;
    assert_eq!(concert_frequency(69), 440.);
    for k in [69, 78, 84, 90, 96, 99, 102, 105, 108] {
        let hz = concert_frequency(k);
        let dominant = |p| {
            let s = spectrum(&note(p, k, 59, RATE));
            strongest(&s, (hz * 0.94) as usize, (hz * 1.06) as usize) as f32
        };
        let (a, b) = (dominant(sample), dominant(model));
        println!("MIDI {k}, target {hz:.1} Hz, acoustic {a}, modal {b}");
        assert!((1200. * (a / b).log2()).abs() < 8.);
    }
}

#[test]
fn silent_treble_returns_to_voice_pool_under_pedal() {
    let mut e = piano(flat());
    e.send(Event::new(PEDAL, 0, 1.));
    e.send(Event::note(108, 96));
    e.send(Event::note(108, 0));
    for _ in 0..RATE * 6 {
        e.next_frame();
    }
    assert_eq!(e.voice_count(), 0);
}
