//! Local, bounded import of common piano scores. No file leaves the device.
use super::*;
use roxmltree::Node;
use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

pub const MAX_BYTES: usize = 8 * 1024 * 1024;

pub fn load(filename: &str, bytes: &[u8]) -> Result<Song, String> {
    if bytes.len() > MAX_BYTES {
        return Err("Score exceeds 8 MiB".into());
    }
    let mut song = Song {
        title: filename
            .rsplit_once('.')
            .map_or(filename, |p| p.0)
            .chars()
            .take(80)
            .collect(),
        composer: "My scores".into(),
        style: "Imported".into(),
        level: 0,
        bpm: 90,
        meter: [4, 4],
        key: KeySignature::default(),
        edition: Edition::default(),
        notes: vec![],
    };
    if bytes.starts_with(b"MThd") {
        midi(&mut song, bytes)?;
    } else {
        let data;
        let xml = if bytes.starts_with(b"PK") {
            data = extract(bytes)?;
            data.as_slice()
        } else {
            bytes
        };
        music_xml(
            &mut song,
            std::str::from_utf8(xml).map_err(|_| "Choose a MIDI or UTF-8 MusicXML file")?,
        )?;
    }
    song.normalize()?;
    Ok(song)
}

fn extract(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid MXL archive")?;
    if archive.len() > 1024 {
        return Err("Too many MXL entries".into());
    }
    let read =
        |archive: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str| -> Result<Vec<u8>, String> {
            let mut data = vec![];
            archive
                .by_name(name)
                .map_err(|_| "MXL score missing")?
                .take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut data)
                .map_err(|_| "Cannot unpack score")?;
            if data.len() > MAX_BYTES {
                return Err("Unpacked music exceeds 8 MiB".into());
            }
            Ok(data)
        };
    let container = read(&mut archive, "META-INF/container.xml")?;
    let doc =
        roxmltree::Document::parse(std::str::from_utf8(&container).map_err(|_| "Bad container")?)
            .map_err(|_| "Bad MXL container")?;
    let path = doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or("Missing rootfile")?;
    read(&mut archive, path)
}

fn midi(song: &mut Song, data: &[u8]) -> Result<(), String> {
    use midly::{MetaMessage as Meta, MidiMessage as Msg, Smf, Timing, TrackEventKind as Kind};
    let file = Smf::parse(data).map_err(|_| "Invalid MIDI file")?;
    let Timing::Metrical(ppq) = file.header.timing else {
        return Err("SMPTE MIDI files require a beat grid".into());
    };
    let ppq = ppq.as_int() as u64;
    if ppq == 0 {
        return Err("Bad MIDI resolution".into());
    }
    let mut tempo = None;
    let mut meter = None;
    for (index, track) in file.tracks.into_iter().enumerate() {
        let label = track
            .iter()
            .find_map(|e| match e.kind {
                Kind::Meta(Meta::TrackName(name)) => std::str::from_utf8(name).ok().map(str::trim),
                _ => None,
            })
            .filter(|s| !s.is_empty());
        if index == 0
            && !track.iter().any(|e| matches!(e.kind, Kind::Midi { .. }))
            && let Some(title) = label
        {
            song.title = title.chars().take(80).collect();
        }
        // Scores exported as one track per hand retain cross-staff pitches.
        // Unlabelled performances use middle C as their default split.
        let hand = label.and_then(|name| match name.to_ascii_lowercase().as_str() {
            "left" | "left hand" | "lh" | "l.h." => Some(true),
            "right" | "right hand" | "rh" | "r.h." => Some(false),
            _ => None,
        });
        let mut time = 0u64;
        let mut held = HashMap::new();
        for event in track {
            time += event.delta.as_int() as u64;
            // Quantize a performance onto a sixteenth-note grid.
            let tick = (((time * 4 + ppq / 2) / ppq).min(200_000) as u32) * (Q / 4);
            match event.kind {
                Kind::Meta(Meta::Tempo(us)) if us.as_int() != 0 => {
                    if tempo.is_none_or(|t| time < t) {
                        tempo = Some(time);
                        song.bpm = (60_000_000. / us.as_int() as f32).round() as u16;
                    }
                }
                Kind::Meta(Meta::TimeSignature(num, den, _, _)) if den < 5 => {
                    if meter.is_none_or(|t| time < t) {
                        meter = Some(time);
                        song.meter = [num, 1 << den];
                    }
                }
                Kind::Meta(Meta::KeySignature(fifths, minor)) if time == 0 => {
                    song.key = KeySignature::new(fifths, minor);
                }
                Kind::Midi { channel, message } if channel.as_int() != 9 => {
                    let (key, v) = match message {
                        Msg::NoteOn { key, vel } => (key.as_int(), vel.as_int()),
                        Msg::NoteOff { key, .. } => (key.as_int(), 0),
                        _ => continue,
                    };
                    let id = (channel, key);
                    if let Some(i) = held.remove(&id) {
                        let note: &mut Note = &mut song.notes[i];
                        note.len = (tick - note.start).max(Q / 4);
                    }
                    if v != 0 && (21..=108).contains(&key) {
                        held.insert(id, song.notes.len());
                        song.notes.push(Note {
                            key,
                            start: tick,
                            len: Q,
                            bass: hand.unwrap_or(key < 60),
                            velocity: v,
                        });
                    }
                }
                _ => {}
            }
            if song.notes.len() > 60000 {
                return Err("MIDI file too long".into());
            }
        }
    }
    if let Some(first) = song.notes.iter().map(|n| n.start).min() {
        let skip = first / song.bar().max(1) * song.bar();
        for n in &mut song.notes {
            n.start -= skip;
        }
    }
    Ok(())
}

fn child<'a>(node: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|c| c.has_tag_name(tag))
}
fn text<'a>(node: Node<'a, 'a>, tag: &str) -> &'a str {
    child(node, tag).and_then(|n| n.text()).unwrap_or("").trim()
}
fn number(node: Node, tag: &str) -> u32 {
    text(node, tag).parse().unwrap_or(0)
}

fn music_xml(song: &mut Song, xml: &str) -> Result<(), String> {
    // Standard MusicXML exports include a DOCTYPE. roxmltree performs no
    // network or filesystem access. Reject custom entity declarations.
    if xml.contains("<!ENTITY") {
        return Err("Custom XML entities are unsupported".into());
    }
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: 480000,
        },
    )
    .map_err(|_| "Invalid MusicXML")?;
    let root = doc.root_element();
    if !root.has_tag_name("score-partwise") {
        return Err("Use partwise MusicXML or MIDI".into());
    }
    for (tag, field) in [
        ("work-title", &mut song.title),
        ("creator", &mut song.composer),
    ] {
        if let Some(s) = root
            .descendants()
            .find(|n| {
                n.has_tag_name(tag) && (tag != "creator" || n.attribute("type") == Some("composer"))
            })
            .and_then(|n| n.text())
            .filter(|t| !t.trim().is_empty())
        {
            *field = s.trim().chars().take(80).collect();
        }
    }
    if let Some(bpm) = root
        .descendants()
        .find_map(|n| n.attribute("tempo"))
        .and_then(|t| t.parse::<f32>().ok())
    {
        song.bpm = bpm.round() as u16;
    }
    if let Some(key) = root.descendants().find(|n| n.has_tag_name("key")) {
        song.key = KeySignature::new(
            text(key, "fifths").parse().unwrap_or(0),
            text(key, "mode") == "minor",
        );
    }
    if let Some(time) = root.descendants().find(|n| n.has_tag_name("time")) {
        song.meter = [
            number(time, "beats").clamp(1, 32) as u8,
            number(time, "beat-type").clamp(1, 16) as u8,
        ];
    }
    for part in root.children().filter(|n| n.has_tag_name("part")) {
        let mut div = 1;
        let mut tied = HashMap::new();
        for (bar, measure) in part
            .children()
            .filter(|n| n.has_tag_name("measure"))
            .enumerate()
        {
            let base = bar as u32 * song.bar();
            let (mut t, mut prev) = (base, base);
            for item in measure.children().filter(Node::is_element) {
                let length = ((number(item, "duration") as u64 * Q as u64 + div / 2) / div)
                    .min((Q * 256) as u64) as u32;
                match item.tag_name().name() {
                    "attributes" => {
                        let divisions = number(item, "divisions");
                        if divisions > 0 {
                            div = divisions as u64;
                        }
                    }
                    "backup" => t = t.saturating_sub(length).max(base),
                    "forward" => t = t.saturating_add(length),
                    "note" if length > 0 => {
                        let start = if child(item, "chord").is_some() {
                            prev
                        } else {
                            prev = t;
                            t = t.saturating_add(length);
                            prev
                        };
                        let Some(p) = child(item, "pitch") else {
                            continue;
                        };
                        let Some(key) = pitch(
                            text(p, "step"),
                            text(p, "octave").parse().unwrap_or(-9),
                            text(p, "alter").parse().unwrap_or(0),
                        ) else {
                            continue;
                        };
                        let bass = match number(item, "staff") {
                            1 => false,
                            2 => true,
                            _ => key < 60,
                        };
                        let tie = |kind| {
                            item.children()
                                .any(|n| n.has_tag_name("tie") && n.attribute("type") == Some(kind))
                        };
                        let id = (key, bass);
                        let index = if let Some(i) = tied.remove(&id).filter(|_| tie("stop")) {
                            let note: &mut Note = &mut song.notes[i];
                            note.len = start.saturating_sub(note.start).saturating_add(length);
                            i
                        } else {
                            let velocity = item
                                .attribute("dynamics")
                                .and_then(|v| v.parse::<f32>().ok())
                                .filter(|v| v.is_finite())
                                .map(|v| (0.9 * v).round().clamp(1., 127.) as u8)
                                .unwrap_or(if bass { 61 } else { 78 });
                            song.notes.push(Note {
                                start,
                                len: length,
                                key,
                                bass,
                                velocity,
                            });
                            song.notes.len() - 1
                        };
                        if tie("start") {
                            tied.insert(id, index);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grand_staff_chords_rests_and_ties() {
        let data=br#"<?xml version="1.0"?>
        <!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">
        <score-partwise><work><work-title>No. 2</work-title></work><part>
        <measure><attributes><divisions>2</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration><tie type="start"/></note>
        <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>8</duration></note>
        <backup><duration>8</duration></backup>
        <note><rest/><duration>2</duration></note>
        <note><pitch><step>F</step><alter>1</alter><octave>2</octave></pitch><duration>2</duration><staff>2</staff></note></measure>
        <measure><note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><tie type="stop"/></note></measure>
        </part></score-partwise>"#;
        let s = load("import.xml", data).unwrap();
        assert_eq!(s.title, "No. 2");
        assert_eq!(s.notes.len(), 3);
        assert_eq!(s.notes[0].len, 5 * Q);
        assert_eq!(s.notes[1].start, 0);
        assert_eq!((s.notes[2].start, s.notes[2].key), (Q, 42));
        assert!(load("test", b"garbage").is_err());
    }
    #[test]
    fn midi_velocity_zero_and_quantization() {
        let data =
            b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0c\0\x90\x3c\x55\x5f\x90\x3c\0\0\xff\x2f\0";
        let s = load("Study.mid", data).unwrap();
        assert_eq!(
            s.notes[0],
            Note {
                key: 60,
                start: 0,
                len: Q,
                bass: false,
                velocity: 85
            }
        );
    }
    #[test]
    fn compressed_musicxml_uses_the_declared_rootfile() {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("META-INF/container.xml", opts).unwrap();
        zip.write_all(br#"<container><rootfiles><rootfile full-path="piano/song.xml"/></rootfiles></container>"#).unwrap();
        zip.start_file("piano/song.xml", opts).unwrap();
        zip.write_all(include_bytes!("../../scores/05-driftwood.musicxml"))
            .unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let loaded = load("Study.mxl", &bytes).unwrap();
        assert_eq!(loaded.title, "Driftwood");
        assert_eq!(loaded.bars(), originals()[4].bars());
        assert_eq!(loaded.notes, originals()[4].notes);
        assert!(load("bad.mxl", &bytes[..100]).is_err());
    }

    #[test]
    fn reject_invalid_or_unplayable_imports() {
        for bytes in [
            b"PK".as_slice(),
            b"MThd",
            b"<score-partwise/>",
            b"<!ENTITY incomplete",
            b"<score-timewise/>",
            b"<score-partwise><part><measure/></part></score-partwise>",
        ] {
            assert!(load("score", bytes).is_err());
        }
        assert!(load("oversized.mid", &vec![0; MAX_BYTES + 1]).is_err());
    }
}
