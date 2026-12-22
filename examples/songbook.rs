//! Write the original repertoire in portable formats. Each hand is a separate
//! MIDI track and a separate staff in the engraved part.
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
use piano::music::{self, E, Q, Song};
use std::{fmt::Write, fs, path::PathBuf};

fn midi(song: &Song) -> Vec<u8> {
    let mut file = Smf::new(Header::new(
        Format::Parallel,
        Timing::Metrical((Q as u16).into()),
    ));
    let meta = |e| TrackEvent {
        delta: 0.into(),
        kind: TrackEventKind::Meta(e),
    };
    let [meter, den] = song.meter;
    file.tracks.push(vec![
        meta(MetaMessage::TrackName(song.title.as_bytes())),
        meta(MetaMessage::Tempo((60_000_000 / song.bpm as u32).into())),
        meta(MetaMessage::TimeSignature(meter, den.ilog2() as u8, 24, 8)),
        meta(MetaMessage::EndOfTrack),
    ]);
    for bass in [false, true] {
        let mut track = vec![meta(MetaMessage::TrackName(if bass {
            b"Left hand"
        } else {
            b"Right hand"
        }))];
        let mut events = vec![];
        for n in song.notes.iter().filter(|n| n.bass == bass) {
            events.push((n.start, n.velocity, n.key));
            events.push((n.start + n.len, 0, n.key));
        }
        events.sort_unstable();
        let mut last = 0;
        for (t, v, k) in events {
            let message = if v == 0 {
                MidiMessage::NoteOff {
                    key: k.into(),
                    vel: 0.into(),
                }
            } else {
                MidiMessage::NoteOn {
                    key: k.into(),
                    vel: v.into(),
                }
            };
            let kind = TrackEventKind::Midi {
                channel: (bass as u8).into(),
                message,
            };
            track.push(TrackEvent {
                delta: (t - last).into(),
                kind,
            });
            last = t;
        }
        track.push(meta(MetaMessage::EndOfTrack));
        file.tracks.push(track);
    }
    let mut bytes = vec![];
    file.write_std(&mut bytes).unwrap();
    bytes
}

fn music_xml(song: &Song) -> String {
    let mut out = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">
  <work><work-title>{}</work-title></work>
  <identification>
    <creator type="composer">{}</creator>
    <miscellaneous>
      <miscellaneous-field name="style">{}</miscellaneous-field>
      <miscellaneous-field name="difficulty">{}</miscellaneous-field>
    </miscellaneous>
  </identification>
  <part-list>
    <score-part id="P1"><part-name>Piano</part-name></score-part>
  </part-list>
  <part id="P1">
"#,
        song.title,
        song.composer,
        song.style,
        song.difficulty()
    );
    let mut dynamic = "";
    for bar in 0..song.bars() {
        writeln!(out, r#"    <measure number="{}">"#, bar + 1).unwrap();
        if bar == 0 {
            writeln!(out,r#"      <attributes>
        <divisions>{Q}</divisions>
        <key><fifths>0</fifths></key>
        <time><beats>{}</beats><beat-type>{}</beat-type></time>
        <staves>2</staves>
        <part-symbol>brace</part-symbol>
        <clef number="1"><sign>G</sign><line>2</line></clef>
        <clef number="2"><sign>F</sign><line>4</line></clef>
      </attributes>
      <direction placement="above">
        <direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>{}</per-minute></metronome></direction-type>
        <staff>1</staff><sound tempo="{}"/>
      </direction>"#,song.meter[0],song.meter[1],song.bpm,song.bpm).unwrap();
        }
        let v = song
            .at_bar(bar)
            .iter()
            .find(|n| !n.bass)
            .expect("right-hand melody")
            .velocity;
        let mark = match v {
            0..=72 => "p",
            73..=84 => "mp",
            85..=97 => "mf",
            98..=109 => "f",
            _ => "ff",
        };
        if dynamic != mark {
            dynamic = mark;
            writeln!(out,r#"      <direction placement="below"><direction-type><dynamics><{mark}/></dynamics></direction-type><staff>1</staff></direction>"#).unwrap();
        }
        for staff in [1, 2] {
            if staff == 2 {
                writeln!(
                    out,
                    "      <backup><duration>{}</duration></backup>",
                    song.bar()
                )
                .unwrap();
            }
            let mut cursor = bar * song.bar();
            let mut previous = None;
            let hand = song
                .at_bar(bar)
                .iter()
                .filter(|n| n.bass == (staff == 2))
                .collect::<Vec<_>>();
            for (index, n) in hand.iter().enumerate() {
                let chord = previous == Some(n.start);
                if !chord {
                    assert_eq!(cursor, n.start);
                    cursor += n.len;
                }
                previous = Some(n.start);
                let name = music::name(n.key);
                let step = &name[..1];
                let alter = if name.contains('#') {
                    "<alter>1</alter>"
                } else {
                    ""
                };
                let octave = n.key / 12 - 1;
                let typ = match n.len / E {
                    1 => "eighth",
                    2 | 3 => "quarter",
                    4 | 6 => "half",
                    8 => "whole",
                    _ => unreachable!(),
                };
                let dotted = if n.len == 3 * E || n.len == 3 * Q {
                    "<dot/>"
                } else {
                    ""
                };
                // Beam consecutive eighths in one beat. Secondary chord
                // heads inherit the beam of their common stem.
                let beam = if chord || n.len != E {
                    ""
                } else if n.start % Q == 0
                    && hand
                        .iter()
                        .skip(index + 1)
                        .any(|p| p.start == n.start + E && p.len == E)
                {
                    "<beam number=\"1\">begin</beam>"
                } else if n.start % Q == E && index > 0 && hand[index - 1].len == E {
                    "<beam number=\"1\">end</beam>"
                } else {
                    ""
                };
                let stacked = if chord { "<chord/>" } else { "" };
                // MusicXML expresses dynamics as a percentage of MIDI velocity 90.
                let dynamics = n.velocity as f32 / 0.9;
                writeln!(out,"      <note dynamics=\"{dynamics:.2}\">{stacked}<pitch><step>{step}</step>{alter}<octave>{octave}</octave></pitch><duration>{}</duration><voice>{staff}</voice><type>{typ}</type>{dotted}<staff>{staff}</staff>{beam}</note>",n.len).unwrap();
            }
            if previous.is_none() {
                writeln!(out,r#"      <note><rest measure="yes"/><duration>{}</duration><voice>{staff}</voice><staff>{staff}</staff></note>"#,song.bar()).unwrap();
            } else {
                assert_eq!(cursor, (bar + 1) * song.bar());
            }
        }
        if bar + 1 == song.bars() {
            out.push_str(
                "      <barline location=\"right\"><bar-style>light-heavy</bar-style></barline>\n",
            );
        }
        out.push_str("    </measure>\n");
    }
    out.push_str("  </part>\n</score-partwise>\n");
    out
}

fn main() {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .unwrap_or_else(|| "scores".into()),
    );
    fs::create_dir_all(&dir).unwrap();
    for (n, song) in music::originals().iter().enumerate() {
        let path = dir.join(format!(
            "{:02}-{}",
            n + 1,
            song.title.to_lowercase().replace(' ', "-")
        ));
        fs::write(path.with_extension("mid"), midi(song)).unwrap();
        fs::write(path.with_extension("musicxml"), music_xml(song)).unwrap();
    }
}

#[test]
fn round_trip_repertoire() {
    for s in music::originals() {
        let xml = music::import::load("piano.musicxml", music_xml(&s).as_bytes()).unwrap();
        let mid = music::import::load("piano.mid", &midi(&s)).unwrap();
        for t in [&xml, &mid] {
            assert_eq!((s.bpm, s.meter, s.bars()), (t.bpm, t.meter, t.bars()));
            assert_eq!(s.title, t.title);
            assert_eq!(s.notes, t.notes);
        }
    }
}
