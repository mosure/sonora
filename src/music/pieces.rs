//! Original piano miniatures. Each token is an eighth note, a colon gives a
//! length in eighths, + stacks pitches, and - is a rest. The bass figures are
//! voiced from written chord tones rather than a transposition of the melody.
use super::*;

fn key(s: &str) -> u8 {
    pitch(
        &s[..1],
        s[s.len() - 1..].parse().unwrap(),
        i16::from(s.contains('#')),
    )
    .unwrap()
}
fn line(song: &mut Song, bar: u32, text: &str, bass: bool, dynamic: u8) {
    let mut t = 0;
    for tok in text.split_whitespace() {
        let (chord, d) = tok.split_once(':').unwrap_or((tok, "1"));
        let len = d.parse::<u32>().unwrap() * E;
        if chord != "-" {
            for n in chord.split('+') {
                let accent = if t == 0 {
                    6
                } else if t % Q == 0 {
                    2
                } else {
                    0
                };
                song.notes.push(Note {
                    key: key(n),
                    start: bar * song.bar() + t,
                    len,
                    bass,
                    velocity: dynamic + accent,
                });
            }
        }
        t += len;
    }
    assert_eq!(t, song.bar(), "{} bar {}: {}", song.title, bar + 1, text);
}

#[derive(Clone, Copy)]
enum Bass {
    None,
    Root,
    Fifth,
    Waltz,
    Flow,
    Tide,
    Pulse,
    Octave,
}

fn accompaniment(chord: &str, pattern: Bass, beats: u8) -> String {
    // root, fifth, tenth and octave. Leave the central register to the melody.
    let (r, f, t, o) = match chord {
        "C" => ("C3", "G3", "E4", "C4"),
        "D" => ("D3", "A3", "F4", "D4"),
        "E" => ("E3", "B3", "G4", "E4"),
        "F" => ("F2", "C3", "A3", "F3"),
        "G" => ("G2", "D3", "B3", "G3"),
        "A" => ("A2", "E3", "C4", "A3"),
        "B" => ("B2", "F3", "D4", "B3"),
        "H" => ("E2", "B2", "G#3", "E3"),
        _ => unreachable!(),
    };
    let n = beats * 2;
    match pattern {
        Bass::None => format!("-:{n}"),
        Bass::Root => format!("{r}:{n}"),
        Bass::Fifth => format!("{r}:4 {f}:4"),
        Bass::Waltz => format!("{r}:2 {f}+{o}:2 {f}+{o}:2"),
        Bass::Flow => format!("{r}:2 {f}:2 {o}:2 {f}:2"),
        Bass::Tide => format!("{r} {f} {o} {t} {o} {f}"),
        Bass::Pulse => format!("{r} {f} {o} {f} {r} {f} {t} {f}"),
        Bass::Octave => format!("{r}+{o}:2 {f} {f} {r}+{o}:2 {f} {o}"),
    }
}

type Phrase<'a> = (Bass, &'a str, &'a str, u8);
fn piece(title: &str, style: &str, level: u8, bpm: u16, beats: u8, phrases: &[Phrase]) -> Song {
    let mut song = Song {
        title: title.into(),
        composer: "Sonora Originals".into(),
        style: style.into(),
        level,
        bpm,
        meter: [beats, 4],
        notes: vec![],
    };
    let mut bar = 0;
    for &(bass, chords, melody, dynamic) in phrases {
        let bars = melody.split('|').collect::<Vec<_>>();
        assert_eq!(bars.len(), chords.len());
        for (chord, right) in chords.chars().zip(bars) {
            let left = accompaniment(&chord.to_string(), bass, beats);
            line(&mut song, bar, right, false, dynamic);
            line(&mut song, bar, &left, true, dynamic.saturating_sub(18));
            bar += 1;
        }
    }
    song.normalize().unwrap();
    song
}

#[rustfmt::skip]
pub fn originals() -> Vec<Song> {
    use Bass::*;
    vec![
        piece("First Light","Contemporary",2,84,4,&[
            (Fifth,"CAFG","E4:2 G4 A4 G4:2 D4:2 | E4:2 A4:2 C5:2 B4 A4 | G4:2 E4 F4 A4:2 C5:2 | B4:4 A4:2 G4:2",74),
            (Fifth,"CAFG","E4:2 G4 A4 G4:2 E4:2 | C5:2 B4 A4 E4:2 G4:2 | A4:2 C5:2 E5 D5 C5:2 | D5:4 G4:4",80),
            (Flow,"AFCD","A4:2 C5 D5 E5:2 C5:2 | A4:2 G4 A4 C5:4 | G4:2 E5:2 D5:2 C5 B4 | A4:4 F4:2 A4:2",85),
            (Flow,"AFGG","C5:2 E5:2 A5:2 G5 E5 | D5:2 C5 A4 F4:2 A4:2 | B4:2 D5 E5 D5:2 B4:2 | A4:4 G4:4",88),
            (Fifth,"CAFG","E4:2 G4 A4 G4:2 D4:2 | E4:2 A4:2 C5:2 B4 A4 | G4:2 E4 F4 A4:2 C5:2 | B4:4 A4:2 G4:2",74),
            (Root,"AFGC","C5:4 B4 A4 G4:2 | A4:2 C5:2 A4:4 | G4:2 E4:2 D4:4 | C4:8",63),
        ]),
        piece("Paper Boats","Quiet study",1,68,4,&[
            (None,"CCAF","C4:2 E4:2 G4:4 | E4:2 D4:2 C4:4 | E4:2 G4:2 A4:2 G4:2 | F4:4 E4:4",68),
            (None,"DGCC","D4:2 F4:2 A4:4 | G4:2 F4:2 D4:4 | E4:2 D4:2 C4:2 D4:2 | E4:8",72),
            (Root,"AFGC","E4:2 G4:2 A4:4 | A4:2 G4:2 F4:4 | D4:2 G4:2 F4:2 D4:2 | E4:4 G4:4",75),
            (Root,"DFGC","F4:2 A4:2 G4:4 | F4:2 E4:2 C4:4 | D4:2 E4:2 D4:4 | C4:8",63),
        ]),
        piece("A Small Orbit","Minimalist",1,76,3,&[
            (None,"ACFG","A4:2 E4:2 G4:2 | C5:4 G4:2 | A4:2 F4:2 E4:2 | D4:6",64),
            (None,"ACFG","A4:2 E4:2 G4:2 | C5:2 B4:2 G4:2 | A4:2 F4:2 A4:2 | G4:6",71),
            (Root,"DAFG","F4:2 A4:2 C5:2 | E5:4 C5:2 | D5:2 C5:2 A4:2 | B4:6",79),
            (Root,"ACFA","A4:2 E4:2 G4:2 | C5:4 G4:2 | A4:2 F4:2 E4:2 | A4:6",62),
        ]),
        piece("The Old Pier","Waltz",2,93,3,&[
            (Root,"CFGC","G4:4 E4:2 | F4:2 A4:2 C5:2 | B4:2 A4:2 D5:2 | C5:6",72),
            (Waltz,"AFGC","C5:2 E5 D5 C5:2 | A4:2 C5:2 F5:2 | E5 D5 B4:2 D5:2 | C5:4 G4:2",75),
            (Waltz,"DGAH","F5:2 E5:2 D5:2 | B4:2 D5:2 G5:2 | E5:2 C5 B4 A4:2 | G#4:4 E4:2",85),
            (Waltz,"AFDG","A4:2 B4 C5 E5:2 | D5:2 C5:2 A4:2 | F4:2 A4:2 D5:2 | B4:4 D5:2",80),
            (Waltz,"CFGC","G4:4 E4:2 | F4:2 A4:2 C5:2 | B4:2 A4:2 D5:2 | C5:6",65),
        ]),
        piece("Driftwood","Minimalist",3,90,3,&[
            (Tide,"AFAF","E5:3 C5 B4 A4 | G4:2 A4:4 | E5:3 C5 B4 A4 | C5:6",70),
            (Tide,"CDGH","G4:2 C5 E5 D5 C5 | A4:3 D5 E5 F5 | G5:2 F5:2 D5:2 | E5:6",80),
            (Tide,"AFCD","A4+C5:4 E5:2 | F4+A4:2 C5:2 F5:2 | G4+C5:3 D5 C5 G4 | A4+D5:6",84),
            (Tide,"AFGH","E5:2 C5 A4 B4 C5 | D5:2 C5 A4 G4 F4 | G4+B4:2 D5:2 G5:2 | G#4+E5:6",90),
            (Tide,"AFCD","E5:3 C5 B4 A4 | G4:2 A4:4 | D5:3 C5 B4 G4 | F4:4 A4:2",70),
            (Root,"FHAA","C5:4 A4:2 | B4:4 G#4:2 | E4+A4:6 | A4:6",60),
        ]),
        piece("Night Train","Cinematic",3,112,4,&[
            (Flow,"AFCD","E4 A4 E4 A4 C5:4 | F4 A4 F4 A4 C5:4 | E4 G4 E4 G4 D5:2 C5:2 | D5:4 A4:4",74),
            (Pulse,"AFCD","A4:2 E5:2 C5:2 E5:2 | A4:2 F5:2 E5:2 C5:2 | G4:2 E5:2 D5:2 C5:2 | A4:2 F5:2 D5:4",82),
            (Pulse,"FGAF","A4+C5:4 F5:2 E5:2 | B4+D5:4 G5:2 F5:2 | C5+E5:2 A5:2 G5:2 E5:2 | F5:4 C5:4",92),
            (Pulse,"DGHH","A4+D5:4 F5:2 E5:2 | G4+D5:4 B4:2 D5:2 | G#4+E5:4 B4:2 D5:2 | E5:8",98),
            (Flow,"AFCD","E4 A4 E4 A4 C5:4 | F4 A4 F4 A4 C5:4 | E4 G4 E4 G4 D5:2 C5:2 | D5:4 A4:4",77),
            (Root,"FHAA","A4:4 G4:2 F4:2 | E4:4 G#4:4 | A4+C5:8 | A4:8",66),
        ]),
        rising(), horizon(),
    ]
}

fn rising() -> Song {
    use Bass::*;
    let bloom = "C5+E5:2 A5 E5 C5+E5:2 B4 C5 | A4+C5:2 F5 C5 A4+C5:2 G4 A4 | G4+B4:2 D5 B4 G4+B4:2 A4 B4 | G#4+B4:2 E5 B4 D5:2 B4 G#4";
    piece(
        "An Ember Rises",
        "Cinematic",
        4,
        116,
        4,
        &[
            (
                Pulse,
                "AFGH",
                "E5:4 A4 C5 B4 A4 | C5:4 A4 C5 D5 E5 | D5:2 B4:2 G4 B4 D5 G5 | E5:8",
                73,
            ),
            (Pulse, "AFGH", bloom, 85),
            (
                Octave,
                "DAFG",
                "F5:2 E5 D5 A4+D5:2 C5 D5 | E5:2 A5 E5 C5+E5:2 B4 C5 | A4+C5:2 C5 D5 A4+F5:2 E5 D5 | G4+B4:2 D5 G5 B4+D5:4",
                95,
            ),
            (Octave, "AFGH", bloom, 104),
            (
                Pulse,
                "CFDG",
                "C5+G5:4 E5 D5 C5 G4 | A4+F5:4 E5 D5 C5 A4 | A4+D5:2 F5 A5 G5 F5 E5 D5 | B4+G5:4 D5 B4 G4 D5",
                102,
            ),
            (Octave, "AFGH", bloom, 108),
            (
                Flow,
                "AFGH",
                "E5:4 A4 C5 B4 A4 | C5:4 A4 C5 D5 E5 | D5:2 B4:2 G4 B4 D5 G5 | E5:8",
                78,
            ),
            (
                Root,
                "AFAA",
                "C5+E5:4 C5:4 | A4+C5:4 A4:4 | E4+A4:8 | A4:8",
                60,
            ),
        ],
    )
}
fn horizon() -> Song {
    use Bass::*;
    let arc = "D5 F5 A5 F5 E5 D5 | C5 E5 G5 E5 D5 C5 | A4 C5 F5 C5 A4 G4 | B4 D5 G5 D5 B4 A4";
    let answer =
        "A4+D5:2 E5 F5 D5+F5:2 | G4+C5:2 D5 E5 C5+E5:2 | A4+C5:2 F5 E5 C5 A4 | B4+D5:4 G4+B4:2";
    piece(
        "Beyond the Sound",
        "Cinematic",
        4,
        132,
        3,
        &[
            (Root, "DCFG", arc, 73),
            (Tide, "DCFG", answer, 80),
            (Tide, "DCFG", arc, 90),
            (
                Tide,
                "AFGH",
                "A4+C5:2 E5 A5 G5 E5 | A4+C5:2 F5 E5 D5 C5 | G4+B4:2 D5 G5 F5 D5 | G#4+B4:2 E5:2 B4:2",
                98,
            ),
            (Tide, "DCFG", answer, 102),
            (Tide, "DCFG", arc, 110),
            (
                Waltz,
                "DCAF",
                "A4+D5:4 E5:2 | G4+C5:4 D5:2 | E4+A4:2 C5 D5 E5:2 | F4+A4:6",
                84,
            ),
            (
                Root,
                "GCDD",
                "B4:2 D5 G5 F5 D5 | E5:2 C5 G4 E4:2 | F4+A4+D5:6 | D5:6",
                62,
            ),
        ],
    )
}
