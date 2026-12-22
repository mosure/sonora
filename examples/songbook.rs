//! Write the original repertoire in portable formats. Each hand is a separate
//! MIDI track and a separate staff in the engraved part.
use midly::{
    Format, Header, MetaMessage as Meta, MidiMessage as Msg, Smf, Timing, TrackEvent,
    TrackEventKind as Kind,
};
use piano::music::{self, E, Q, Song, notation::Group};
use std::{fmt::Write, fs, path::PathBuf};

fn midi(song: &Song) -> Vec<u8> {
    let mut file = Smf::new(Header::new(
        Format::Parallel,
        Timing::Metrical((Q as u16).into()),
    ));
    let meta = |e| TrackEvent {
        delta: 0.into(),
        kind: Kind::Meta(e),
    };
    let [meter, den] = song.meter;
    let tempo =
        |percent: u16| Meta::Tempo((600_000 * u32::from(percent) / u32::from(song.bpm)).into());
    let mut track = vec![
        meta(Meta::TrackName(song.title.as_bytes())),
        meta(Meta::TimeSignature(
            meter,
            den.ilog2() as u8,
            (song.pulse() / 2) as u8,
            8,
        )),
        meta(Meta::KeySignature(song.key.fifths, song.key.minor)),
        // The marked tempo first, then the actual pacing of the performance.
        meta(tempo(100)),
    ];
    let mut last = 0;
    let mut stretch = 100;
    for (i, m) in song.edition.measures.iter().enumerate() {
        let t = i as u32 * song.bar();
        if !m.words.is_empty() {
            track.push(TrackEvent {
                delta: (t - last).into(),
                kind: Kind::Meta(Meta::Marker(m.words.as_bytes())),
            });
            last = t;
        }
        for (beat, &pct) in m.pacing.iter().enumerate() {
            if pct != stretch {
                stretch = pct;
                let at = t + beat as u32 * song.pulse();
                track.push(TrackEvent {
                    delta: (at - last).into(),
                    kind: Kind::Meta(tempo(stretch)),
                });
                last = at;
            }
        }
    }
    track.push(TrackEvent {
        delta: (song.bars() * song.bar() - last).into(),
        kind: Kind::Meta(Meta::EndOfTrack),
    });
    file.tracks.push(track);
    for bass in [false, true] {
        let mut track = vec![meta(Meta::TrackName(if bass {
            b"Left hand"
        } else {
            b"Right hand"
        }))];
        let mut events = vec![];
        for n in song.notes.iter().filter(|n| n.bass == bass) {
            events.push((
                n.start,
                n.velocity,
                Msg::NoteOn {
                    key: n.key.into(),
                    vel: n.velocity.into(),
                },
            ));
            events.push((
                n.start + n.len,
                0,
                Msg::NoteOff {
                    key: n.key.into(),
                    vel: 0.into(),
                },
            ));
        }
        for (down, up) in song.pedals() {
            for (t, value) in [(down, 127u8), (up, 0)] {
                events.push((
                    t,
                    value,
                    Msg::Controller {
                        controller: 64.into(),
                        value: value.into(),
                    },
                ));
            }
        }
        events.sort_by_key(|&(t, v, _)| (t, v != 0));
        let mut last = 0;
        for (t, _, message) in events {
            let kind = Kind::Midi {
                channel: (bass as u8).into(),
                message,
            };
            track.push(TrackEvent {
                delta: (t - last).into(),
                kind,
            });
            last = t;
        }
        track.push(TrackEvent {
            delta: (song.bars() * song.bar() - last).into(),
            kind: Kind::Meta(Meta::EndOfTrack),
        });
        file.tracks.push(track);
    }
    let mut bytes = vec![];
    file.write_std(&mut bytes).unwrap();
    bytes
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn write_group(out: &mut String, song: &Song, g: &Group, staff: u8) {
    let len = g.len;
    if g.notes.is_empty() && len == song.bar() {
        writeln!(out,r#"      <note><rest measure="yes"/><duration>{len}</duration><voice>{staff}</voice><staff>{staff}</staff></note>"#).unwrap();
        return;
    }
    let typ = match len {
        l if l == E / 2 => "16th",
        l if l == E || l == 3 * E / 2 => "eighth",
        l if l == Q || l == 3 * E => "quarter",
        l if l == 2 * Q || l == 3 * Q => "half",
        l if l == 4 * Q || l == 6 * Q => "whole",
        _ => panic!("{}: cannot engrave {len} ticks", song.title),
    };
    let dot = if g.dotted() { "<dot/>" } else { "" };
    let value = format!("<voice>{staff}</voice><type>{typ}</type>{dot}<staff>{staff}</staff>");
    if g.notes.is_empty() {
        writeln!(
            out,
            "      <note><rest/><duration>{len}</duration>{value}</note>"
        )
        .unwrap();
    }
    for (i, n) in g.notes.iter().enumerate() {
        let p = song.spelling(n);
        let step = p.letter();
        let octave = p.octave;
        let alter = match p.alter {
            0 => String::new(),
            v => format!("<alter>{v}</alter>"),
        };
        let stacked = if i == 0 { "" } else { "<chord/>" };
        // MusicXML expresses dynamics as a percentage of MIDI velocity 90.
        let dynamics = n.velocity as f32 / 0.9;
        write!(out,r#"      <note dynamics="{dynamics:.2}">{stacked}<pitch><step>{step}</step>{alter}<octave>{octave}</octave></pitch><duration>{len}</duration>"#).unwrap();
        let ties = [
            (n.start < g.start, "stop"),
            (n.start + n.len > g.start + len, "start"),
        ];
        for (tied, kind) in ties {
            if tied {
                write!(out, r#"<tie type="{kind}"/>"#).unwrap();
            }
        }
        out.push_str(&value);
        if i == 0 && g.left + g.right > 0 {
            for level in 1..=g.flags() {
                let kind = match (g.left >= level, g.right >= level) {
                    (true, true) => "continue",
                    (true, false) => "end",
                    (false, true) => "begin",
                    _ if g.left > 0 => "backward hook",
                    _ => "forward hook",
                };
                write!(out, r#"<beam number="{level}">{kind}</beam>"#).unwrap();
            }
        }
        if ties.iter().any(|t| t.0) {
            out.push_str("<notations>");
            for (tied, kind) in ties {
                if tied {
                    write!(out, r#"<tied type="{kind}"/>"#).unwrap();
                }
            }
            out.push_str("</notations>");
        }
        out.push_str("</note>\n");
    }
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
      <miscellaneous-field name="tonic">{}</miscellaneous-field>
      <miscellaneous-field name="tip">{}</miscellaneous-field>
    </miscellaneous>
  </identification>
  <part-list>
    <score-part id="P1"><part-name>Piano</part-name></score-part>
  </part-list>
  <part id="P1">
"#,
        escape(&song.title),
        escape(&song.composer),
        escape(&song.style),
        song.difficulty(),
        song.key.name(),
        escape(song.edition.tip),
    );
    let mut stretch = 100;
    for bar in 0..song.bars() {
        let m = &song.edition.measures[bar as usize];
        writeln!(out, r#"    <measure number="{}">"#, bar + 1).unwrap();
        if bar == 0 {
            let mode = if song.key.minor { "minor" } else { "major" };
            writeln!(out,r#"      <attributes>
        <divisions>{Q}</divisions>
        <key><fifths>{}</fifths><mode>{mode}</mode></key>
        <time><beats>{}</beats><beat-type>{}</beat-type></time>
        <staves>2</staves>
        <part-symbol>brace</part-symbol>
        <clef number="1"><sign>G</sign><line>2</line></clef>
        <clef number="2"><sign>F</sign><line>4</line></clef>
      </attributes>
      <direction placement="above">
        <direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>{}</per-minute></metronome></direction-type>
        <staff>1</staff><sound tempo="{}"/>
      </direction>"#,song.key.fifths,song.meter[0],song.meter[1],song.bpm,song.bpm).unwrap();
        }
        for (beat, &pct) in m.pacing.iter().enumerate() {
            if stretch != pct {
                stretch = pct;
                let tempo = 100. * f32::from(song.bpm) / f32::from(stretch);
                let offset = beat as u32 * song.pulse();
                writeln!(
                    out,
                    r#"      <sound tempo="{tempo:.3}"><offset>{offset}</offset></sound>"#
                )
                .unwrap();
            }
        }
        if !m.words.is_empty() {
            writeln!(out,r#"      <direction placement="above"><direction-type><words font-style="italic">{}</words></direction-type><staff>1</staff></direction>"#, escape(m.words)).unwrap();
        }
        if let Some(mark) = song.dynamic(bar) {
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
                let mut pedal = |at, kind| {
                    writeln!(out,r#"      <direction placement="below"><direction-type><pedal type="{kind}" line="yes"/></direction-type><offset>{at}</offset><staff>2</staff></direction>"#).unwrap();
                };
                for (i, &(a, b)) in m.pedal.iter().enumerate() {
                    if i == 0 || m.pedal[i - 1].1 != a {
                        pedal(a, "start");
                    }
                    pedal(
                        b,
                        if m.pedal.get(i + 1).is_some_and(|next| next.0 == b) {
                            "change"
                        } else {
                            "stop"
                        },
                    );
                }
            }
            for g in song.staff(bar, staff == 2) {
                write_group(&mut out, song, &g, staff);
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

fn score_name(index: usize, song: &Song) -> String {
    format!(
        "{:02}-{}",
        index + 1,
        song.title.to_lowercase().replace(' ', "-")
    )
}

fn main() {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .unwrap_or_else(|| "scores".into()),
    );
    fs::create_dir_all(&dir).unwrap();
    for (n, song) in music::originals().iter().enumerate() {
        let path = dir.join(score_name(n, song));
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
            assert_eq!(s.key, t.key);
            assert_eq!(s.notes, t.notes);
        }
    }
}

#[test]
fn files_match_edition_and_midi_preserves_pacing_and_pedal() {
    let scores = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scores");
    for (i, song) in music::originals().iter().enumerate() {
        let path = scores.join(score_name(i, song));
        let bytes = fs::read(path.with_extension("mid")).unwrap();
        let xml = fs::read_to_string(path.with_extension("musicxml")).unwrap();
        assert!(bytes == midi(song), "stale MIDI for {}", song.title);
        assert!(
            xml.lines().eq(music_xml(song).lines()),
            "stale MusicXML for {}",
            song.title
        );

        let file = Smf::parse(&bytes).unwrap();
        let mut tick = 0;
        let mut elapsed = 0.;
        let mut us = 0u32;
        let mut cues = vec![];
        for e in &file.tracks[0] {
            let delta = e.delta.as_int();
            elapsed += f64::from(delta) * f64::from(us) / f64::from(Q) / 1e6;
            tick += delta;
            match e.kind {
                Kind::Meta(Meta::Tempo(t)) => us = t.as_int(),
                Kind::Meta(Meta::Marker(cue)) => {
                    cues.push((tick, std::str::from_utf8(cue).unwrap()))
                }
                _ => {}
            }
        }
        assert!((elapsed - f64::from(song.seconds())).abs() < 0.001);
        assert_eq!(
            cues,
            song.sections()
                .map(|(bar, words)| (bar * song.bar(), words))
                .collect::<Vec<_>>()
        );
        let pedal = song
            .pedals()
            .flat_map(|(down, up)| [(down, 127), (up, 0)])
            .collect::<Vec<_>>();
        for hand in &file.tracks[1..] {
            let mut tick = 0;
            let mut controllers = vec![];
            for e in hand {
                tick += e.delta.as_int();
                if let Kind::Midi {
                    message: Msg::Controller { controller, value },
                    ..
                } = e.kind
                {
                    assert_eq!(controller.as_int(), 64);
                    controllers.push((tick, value.as_int()));
                }
            }
            assert_eq!(controllers, pedal);
            assert_eq!(tick, song.bar() * song.bars());
        }
    }
}
