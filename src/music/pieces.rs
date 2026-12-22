//! One written line per measure. Each row gives the two velocity contours,
//! pedal spans, duration in percent (one value or one per pulse, separated
//! by commas), then the two staves and an optional cue.
//! Durations are in eighths (default 1), s = sixteenth, d = dotted eighth.
//! Use `+` to stack a chord, `-` for a rest, `~` to continue a tie
//! and `/` to adjust attack velocity.
//!
//! Only the bundled scores use this format. Validate them at source.
use super::*;

fn key(s: &str) -> (u8, Spelling) {
    let alter = match &s[1..s.len() - 1] {
        "" => 0,
        "#" => 1,
        "b" => -1,
        _ => panic!("unknown pitch {s}"),
    };
    let step = "CDEFGAB".find(&s[..1]).unwrap();
    let octave = s[s.len() - 1..].parse().unwrap();
    let n = pitch(&s[..1], octave, alter).unwrap();
    (
        n,
        Spelling {
            step,
            octave: i32::from(octave),
            alter: alter as i8,
        },
    )
}

#[derive(Clone, Copy)]
struct Curve(i16, i16);
impl Curve {
    fn read(text: &str) -> Self {
        let (start, end) = text.split_once('>').unwrap_or((text, text));
        Self(start.parse().unwrap(), end.parse().unwrap())
    }
    fn at(self, t: u32, bar: u32) -> i16 {
        self.0 + ((self.1 - self.0) as f32 * t as f32 / (bar - E) as f32).round() as i16
    }
}

fn staff(song: &mut Song, base: u32, line: &str, bass: bool, curve: Curve) {
    if line == "-" {
        return;
    }
    let bar = song.bar();
    let beat = song.pulse();
    let mut t = 0u32;
    for token in line.split_whitespace() {
        let (token, accent) = token.split_once('/').unwrap_or((token, "0"));
        let (pitches, length) = token.split_once(':').unwrap_or((token, "1"));
        let len = match length {
            "s" => S,
            "d" => S * 3,
            _ => length.parse::<u32>().unwrap() * E,
        };
        assert!(len > 0);
        if pitches != "-" {
            let tied = pitches.starts_with('~');
            let chord = pitches.trim_start_matches('~').split('+');
            let count = chord.clone().count();
            // Voice the outer parts. Inside chord tones and returning
            // arpeggio notes should support the line without competing.
            let weight = if t == 0 {
                3
            } else if t.is_multiple_of(beat) {
                1
            } else {
                -2
            };
            let level = curve.at(t, bar) + weight + accent.parse::<i16>().unwrap();
            for (i, name) in chord.enumerate() {
                let (key, spelling) = key(name);
                let start = base + t;
                if tied {
                    let prev = song
                        .notes
                        .iter_mut()
                        .rev()
                        .find(|n| n.key == key && n.bass == bass && n.start + n.len == start)
                        .unwrap_or_else(|| {
                            panic!(
                                "unmatched tie {name} in {} at {}",
                                song.title,
                                base / bar + 1
                            )
                        });
                    prev.len += len;
                } else {
                    if spelling != song.key.spell(key) {
                        song.edition.spellings.insert((start, key), spelling);
                    }
                    let inside = if bass { i != 0 } else { i != count - 1 };
                    let velocity = level - if inside { 9 } else { 0 };
                    assert!((1..=127).contains(&velocity));
                    song.notes.push(Note {
                        key,
                        start,
                        len,
                        bass,
                        velocity: velocity as u8,
                    });
                }
            }
        }
        t += len;
    }
    assert_eq!(
        t,
        bar,
        "{} bar {} {} ({t} ticks, expected {bar})",
        song.title,
        base / bar + 1,
        line
    );
}

fn read(text: &'static str) -> Song {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    let mut header = lines.next().unwrap().split('|').map(str::trim);
    let title = header.next().unwrap();
    let style = header.next().unwrap();
    let level = header.next().unwrap().parse().unwrap();
    let tonic = header.next().unwrap();
    let key = (-7..=7)
        .map(|f| KeySignature::new(f, tonic.ends_with('m')))
        .find(|k| k.name() == tonic)
        .unwrap();
    let (n, d) = header.next().unwrap().split_once('/').unwrap();
    let bpm = header.next().unwrap().parse().unwrap();
    let mut song = Song {
        title: title.into(),
        composer: "Sonora Originals".into(),
        style: style.into(),
        level,
        bpm,
        key,
        meter: [n.parse().unwrap(), d.parse().unwrap()],
        notes: vec![],
        edition: Edition {
            tip: lines.next().unwrap(),
            ..Edition::default()
        },
    };
    for (i, line) in lines.enumerate() {
        let base = song.bar() * i as u32;
        let mut columns = line.split('|').map(str::trim);
        let mut settings = columns.next().unwrap().split_whitespace();
        let rh = Curve::read(settings.next().unwrap());
        let lh = Curve::read(settings.next().unwrap());
        let strokes = settings.next().unwrap();
        let mut pacing: Vec<u16> = settings
            .next()
            .unwrap()
            .split(',')
            .map(|v| v.parse().unwrap())
            .collect();
        let beats = usize::from(song.beats());
        if pacing.len() == 1 {
            pacing.resize(beats, pacing[0]);
        }
        assert_eq!(pacing.len(), beats, "{title} bar {} pulses", i + 1);
        assert!(settings.next().is_none() && pacing.iter().all(|x| (70..=200).contains(x)));
        let mut pedal = vec![];
        if strokes != "-" {
            let mut at = 0;
            for segment in strokes.split('+') {
                let duration = segment.parse::<i32>().unwrap();
                let end = at + duration.unsigned_abs() * E;
                if duration > 0 {
                    pedal.push((at, end));
                }
                at = end;
            }
            assert_eq!(at, song.bar(), "{title} bar {} pedal", i + 1);
        }
        staff(&mut song, base, columns.next().unwrap(), false, rh);
        staff(&mut song, base, columns.next().unwrap(), true, lh);
        let words = columns.next().unwrap_or("");
        assert!(columns.next().is_none());
        song.edition.measures.push(Measure {
            dynamic: rh.0.max(lh.0) as u8,
            pacing,
            words,
            pedal,
        });
    }
    let count = song.notes.len();
    song.normalize().unwrap();
    assert_eq!(
        song.notes.len(),
        count,
        "{title} contains duplicate strikes"
    );
    song
}

pub fn originals() -> Vec<Song> {
    [
        // Library order also defines the stable numbering of exported scores.
        include_str!("repertoire/01-first-light.piano"),
        include_str!("repertoire/02-paper-boats.piano"),
        include_str!("repertoire/03-a-small-orbit.piano"),
        include_str!("repertoire/04-the-old-pier.piano"),
        include_str!("repertoire/05-driftwood.piano"),
        include_str!("repertoire/06-night-train.piano"),
        include_str!("repertoire/07-an-ember-rises.piano"),
        include_str!("repertoire/08-beyond-the-sound.piano"),
        include_str!("repertoire/09-where-the-river-turns.piano"),
        include_str!("repertoire/10-the-quiet-between.piano"),
        include_str!("repertoire/11-postcard-from-june.piano"),
        include_str!("repertoire/12-winter-window.piano"),
        include_str!("repertoire/13-barefoot.piano"),
        include_str!("repertoire/14-a-letter-unsent.piano"),
        include_str!("repertoire/15-half-a-moon.piano"),
        include_str!("repertoire/16-cinders.piano"),
    ]
    .into_iter()
    .map(read)
    .collect()
}
