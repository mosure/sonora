use super::{draw::*, icons::Icon, rack};
use crate::{
    control::Action,
    music,
    session::{Dialog, Session},
};
use piano_engine::patch::*;

fn cover(c: &mut Canvas, r: Rect, id: usize) {
    let palette = [
        (0x843d36, 0xf2a167, 0xffe4ac, 0x4a2329),
        (0x365465, 0xb5d0ce, 0xfdf2c9, 0x1f424c),
        (0x383954, 0xc592b3, 0xf8e3c5, 0x28233c),
        (0x264340, 0xb0cba6, 0xf9e6a1, 0x1c3632),
        (0x644434, 0xe7ba87, 0xffe1b3, 0x4c322b),
        (0x24233a, 0x6878a7, 0xf2d5a1, 0x14172a),
        (0x642624, 0xe96539, 0xffc470, 0x421b1b),
        (0x1d3347, 0x65a0aa, 0xdae8d6, 0x142637),
        (0x062e3c, 0xd49d71, 0xffe19a, 0x143141),
        (0x3b435e, 0xe3a7ad, 0xfff4da, 0x252d4d),
        (0xd2825e, 0xf9dc8e, 0xffefbd, 0x655145),
        (0x3b4558, 0x99c6ce, 0xe4f6ff, 0x213649),
        (0x703449, 0xf4b97c, 0xfffee2, 0x753032),
        (0x53403e, 0xc8969a, 0xffdab6, 0x422f3c),
        (0x1b1d35, 0x53628c, 0xe3e2c7, 0x0d1524),
        (0x2f1e2b, 0xc6453b, 0xffae54, 0x200d11),
    ];
    let (sky, haze, sun, land) = palette[id % palette.len()];
    let Rect { x, y, w, h } = r;
    c.gradient(r, 7., &[(0., sky), (0.68, haze), (1., land)], false);
    let cx = x + w * (0.33 + 0.095 * (id % 5) as f32);
    let cy = y + h * 0.36;
    if id != 15 {
        c.dot(cx, cy, w * if id == 9 { 0.245 } else { 0.15 }, sun);
    }
    if id == 14 {
        c.dot(cx + w * 0.09, cy - h * 0.045, w * 0.14, 0x353d5b);
    }
    for i in 0..15 {
        let seed = (id + i) as f32;
        let mut points = vec![];
        for j in 0..=32 {
            let t = j as f32 / 32.;
            let f = 0.54
                + 0.022 * i as f32
                + 0.075 * (6. * t + id as f32 + 0.11 * seed).sin()
                + 0.027 * (14. * t + 1.7 * id as f32 - 0.04 * seed).cos();
            points.push((x + w * t, y + h * f));
        }
        if i == 0 {
            points.extend([(x + w, y + h * 0.93), (x, y + h * 0.93)]);
            c.poly(&points, alpha(land, 187), 0.);
        } else {
            c.poly(&points, alpha(sun, 116 - i as u8 * 5), 0.75);
        }
    }
    match id {
        8 => {
            // A narrow river opening out toward the foreground.
            let mut banks = vec![];
            for (index, j) in (0..=30).chain((0..=30).rev()).enumerate() {
                let t = j as f32 / 30.;
                let centre = 0.48 + (t * 8.).sin() * 0.17;
                let half = (0.012 + t * t * 0.16) * if index <= 30 { 1. } else { -1. };
                banks.push((x + w * (centre + half), y + h * (0.55 + 0.38 * t)));
            }
            c.poly(&banks, 0xe9bc89, 0.);
        }
        9 => {
            for j in 0..9 {
                let t = j as f32 / 9.;
                let a = (0.16 - t * 0.13) * w;
                let y = y + (0.60 + t * 0.34) * h;
                c.line(cx - a, y, cx + a, y, alpha(sun, 185), 1.);
            }
        }
        10 => {
            for (dx, dy) in [(0.55, 0.22), (0.75, 0.31), (0.62, 0.40)] {
                let (u, v) = (x + w * dx, y + h * dy);
                c.poly(
                    &[
                        (u - 0.06 * w, v - 0.03 * h),
                        (u, v),
                        (u + 0.06 * w, v - 0.04 * h),
                    ],
                    land,
                    1.4,
                );
            }
        }
        11 | 15 => {
            for j in 0..21 {
                let u = x + w * (0.1 + (j * 37 % 83) as f32 / 100.);
                let v = y + h * (0.09 + (j * j * 19 % 71) as f32 / 100.);
                c.dot(u, v, 0.65 + (j % 3) as f32 * 0.34, alpha(sun, 208));
            }
        }
        _ => {}
    }
}

pub fn library(c: &mut Canvas, s: &Session, mobile: bool) {
    let (w, h) = (c.w, c.h);
    c.clear(BG);
    let top = if mobile { 5. } else { 18. };
    let size = if mobile { 29. } else { 37. };
    c.text(1., top + 22., "Sheet music", Serif, size, TEXT);
    let book = if mobile { 100. } else { 170. };
    c.button(
        rect(w - 172. - book, top, book, 43.),
        if mobile { "PDF" } else { "Songbook PDF" },
        Some(Icon::Books),
        false,
        Action::Songbook,
    );
    c.button(
        rect(w - 160., top, 160., 43.),
        "Import score",
        Some(Icon::Upload),
        true,
        Action::Import,
    );
    c.text(
        1.,
        top + 66.,
        if mobile {
            "Press play to listen or tap a title to practice."
        } else {
            "Press play to listen with your current piano. Choose a title to open the score for practice."
        },
        Sans,
        14.,
        MID,
    );
    let mut x = 0.;
    let y = top + 115.;
    for (id, text) in [
        "All pieces",
        "Beginner",
        "Easy",
        "Intermediate",
        "Advanced",
        "My scores",
    ]
    .into_iter()
    .enumerate()
    {
        let active = id as u8 == s.filter;
        let size = if mobile { 12.5 } else { 14. };
        let width = measure(text, Medium, size) + if mobile { 16. } else { 37. };
        let r = rect(x, y - 17., width, 35.);
        c.round(r, 17.5, if active { 0x493128 } else { PANEL });
        c.edge(r, 17.5, if active { 0x865439 } else { EDGE }, 1.);
        c.center(
            x + width / 2.,
            y,
            text,
            Medium,
            size,
            if active { ACCENT } else { MID },
        );
        c.hit(r, Action::Filter(id as u8));
        x += width + if mobile { 6. } else { 9. };
    }
    let list = s.filtered();
    let pages = list.len().div_ceil(s.per_page).max(1);
    let mut footer = 28.;
    if !mobile {
        footer = y;
    } else {
        footer = h - footer;
    }
    if pages > 1 {
        c.icon_button(
            (w - 118., footer),
            Icon::Left,
            16.,
            MID,
            Action::LibraryPage(-1),
        );
        c.center(
            w - 67.,
            footer,
            &format!("{} / {pages}", s.library_page + 1),
            Medium,
            14.,
            TEXT,
        );
        c.icon_button(
            (w - 16., footer),
            Icon::Right,
            16.,
            MID,
            Action::LibraryPage(1),
        );
    } else {
        c.right(
            w - 4.,
            footer,
            &format!("{} pieces", list.len()),
            Medium,
            13.,
            MID,
        );
    }
    let top = y + 43.;
    if list.is_empty() {
        c.icon(Icon::Books, w * 0.5, h * 0.48, 30., ACCENT);
        c.center(
            w * 0.5,
            h * 0.48 + 45.,
            "Add a score of your own",
            Serif,
            24.,
            TEXT,
        );
        c.center(
            w * 0.5,
            h * 0.48 + 82.,
            "Import a MIDI or MusicXML file to practice it here.",
            Sans,
            14.,
            MID,
        );
        c.button(
            rect(w * 0.5 - 80., h * 0.48 + 114., 160., 44.),
            "Import score",
            Some(Icon::Upload),
            true,
            Action::Import,
        );
    }
    let cols = if mobile { 1 } else { 2 };
    let rows = s.per_page / cols;
    let gap = if mobile { 10. } else { 16. };
    let width = (w - gap * (cols - 1) as f32) / cols as f32;
    let rh = ((h - top - if mobile { 52. } else { 12. } + gap) / rows as f32 - gap).min(174.);
    for (index, id) in list
        .into_iter()
        .skip(s.library_page * s.per_page)
        .take(s.per_page)
        .enumerate()
    {
        let song = &s.library[id];
        let selected = s.selected == id;
        let playing = s.previewing() == Some(id);
        let x = (index % cols) as f32 * (width + gap);
        let y = top + (index / cols) as f32 * (rh + gap);
        let r = rect(x, y, width, rh);
        c.round(
            r,
            13.,
            if playing {
                0x322620
            } else if selected {
                0x272321
            } else {
                PANEL
            },
        );
        c.edge(
            r.inset(0.65),
            13.,
            if playing {
                ACCENT
            } else if selected {
                0xb06c45
            } else {
                0x2c3036
            },
            1.25,
        );
        let side = (rh - 28.).min(120.);
        let mid = y + rh / 2.;
        cover(c, rect(x + 14., mid - side / 2., side, side), id);
        let left = x + side + if mobile { 30. } else { 39. };
        let end = if s.imported(id) { 107. } else { 70. };
        let title = shorten(&song.title, Serif, 22., width - (left - x) - end);
        c.text(left, mid - 22., &title, Serif, 22., TEXT);
        let description = if s.imported(id) {
            &song.composer
        } else {
            &song.style
        };
        let composer = shorten(
            &format!(
                "{}   ·   {}   ·   {}/{}",
                description,
                song.key.label(),
                song.meter[0],
                song.meter[1]
            ),
            Sans,
            13.,
            width - (left - x) - end,
        );
        c.text(left, mid + 5., &composer, Sans, 13., MID);
        for i in 0..4 {
            let ht = 4. + i as f32 * 2.6;
            c.round(
                rect(left + i as f32 * 4.4, mid + 37. - ht, 2.7, ht),
                0.9,
                if song.level > i { ACCENT } else { 0x56595e },
            );
        }
        c.text(left + 25., mid + 31., song.difficulty(), Medium, 12., TEXT);
        let secs = song.seconds().round() as u32;
        c.text(
            left + 135.,
            mid + 31.,
            &format!("{} BPM    ·    {}:{:02}", song.bpm, secs / 60, secs % 60),
            Medium,
            12.,
            DIM,
        );
        let right = x + width - end + 29.;
        c.dot(right, mid, 21., if playing { ACCENT } else { 0x34363c });
        if playing {
            c.round(rect(right - 6., mid - 6., 12., 12.), 2., INK);
        } else {
            c.icon(Icon::Play, right, mid, 21., TEXT);
        }
        c.hit(rect(x, y, width - end, rh), Action::Choose(id));
        c.hit(rect(right - 28., mid - 28., 56., 56.), Action::Preview(id));
        if s.imported(id) {
            c.icon_button(
                (x + width - 24., mid),
                Icon::Close,
                16.,
                DIM,
                Action::Remove(id),
            );
        }
    }
}

pub fn studio(c: &mut Canvas, s: &Session, mobile: bool) {
    let (w, h) = (c.w, c.h);
    c.clear(BG);
    let side = if mobile { 0. } else { (w * 0.26).min(440.) };
    let top = if mobile { 118. } else { 73. };
    if !mobile {
        let ph = (h * 0.385).min(side * 0.72);
        rack::portrait(c, s, rect(0., 0., side, ph));
        let x = 20.;
        let y = ph + 16.;
        c.round(rect(0., y, side, h - y), 13., PANEL);
        c.label(x, y + 27., "LIVE INPUT", DIM);
        let keys = (21..=108)
            .filter(|&k| s.keys[k as usize] > 0)
            .map(|k| k as u8)
            .collect::<Vec<_>>();
        let text = if keys.is_empty() {
            "Play a note".into()
        } else {
            music::chord(&keys)
        };
        c.text(
            x,
            y + 63.,
            &shorten(&text, Serif, 24., side - 40.),
            Serif,
            24.,
            TEXT,
        );
        c.text(
            x,
            y + 98.,
            &format!("Sustain  {:.0}%", s.pedal * 100.),
            Medium,
            13.,
            MID,
        );
        c.right(
            side - 20.,
            y + 98.,
            &format!("{} keys down", keys.len()),
            Medium,
            13.,
            MID,
        );
        c.line(20., y + 124., side - 20., y + 124., EDGE, 1.);
        c.icon(Icon::Midi, 31., y + 155., 18., ACCENT);
        c.text(51., y + 155., "MIDI Learn", Medium, 15., TEXT);
        c.text(x, y + 188., "Choose a CC label, then move", Sans, 13.5, MID);
        c.text(
            x,
            y + 209.,
            "a knob or fader on your controller.",
            Sans,
            13.5,
            MID,
        );
        c.button(
            rect(18., h - 60., side - 36., 40.),
            "Restore MIDI map",
            Some(Icon::Refresh),
            false,
            Action::Restore,
        );
    } else {
        c.button(
            rect(0., 2., 213., 42.),
            PRESETS[s.preset].name,
            Some(Icon::Down),
            false,
            Action::Presets,
        );
        c.button(
            rect(w - 172., 2., 172., 42.),
            "Restore MIDI",
            Some(Icon::Refresh),
            false,
            Action::Restore,
        );
    }
    let start = if mobile { 0. } else { side + 24. };
    let cols = if mobile { 2 } else { 4 };
    let gap = if mobile { 9. } else { 12. };
    let cw = (w - start - (cols - 1) as f32 * gap) / cols as f32;
    let rows = 16 / cols;
    let rh = ((h - top + gap) / rows as f32 - gap).min(145.);
    let y = if mobile { 83. } else { 31. };
    let label = if let Some(i) = s.learn {
        format!("Move control · {}", NAMES[i])
    } else if mobile {
        "Piano settings".into()
    } else {
        "Piano studio".into()
    };
    c.text(
        start,
        y,
        &label,
        Serif,
        if mobile { 19. } else { 30. },
        if s.learn.is_some() { ACCENT } else { TEXT },
    );
    if s.learn.is_none() {
        let tip = s
            .hint
            .or(s.recent)
            .map_or("Drag a dial to adjust it. Double-click to reset.", |i| {
                TIPS[i]
            });
        let offset = if mobile { 0. } else { 215. };
        let maxw = if mobile { w } else { w - start - offset - 150. };
        let line = shorten(tip, Sans, 13., maxw);
        c.text(
            start + offset,
            y + if mobile { 22. } else { 2. },
            &line,
            Sans,
            13.,
            DIM,
        );
    }
    c.button(
        rect(w - 131., y - 18., 131., 36.),
        "Reset tone",
        Some(Icon::Reset),
        false,
        Action::ResetSound,
    );
    for (i, label) in NAMES[..16].iter().enumerate() {
        let (x, y) = (
            start + (i % cols) as f32 * (cw + gap),
            top + (i / cols) as f32 * (rh + gap),
        );
        let r = rect(x, y, cw, rh);
        let active = s.recent == Some(i) || s.learn == Some(i);
        c.round(r, 12., PANEL);
        c.edge(
            r.inset(0.5),
            12.,
            if active { 0xb56f47 } else { 0x2b3036 },
            1.,
        );
        let center = y + rh * 0.5;
        let radius = (rh * 0.264).min(cw * 0.129).min(29.);
        let ox = x + radius + 15.;
        rack::knob(c, ox, center, radius, s.patch.0[i]);
        let left = ox + radius + 13.;
        let size = if cw < 204. { 12. } else { 13.5 };
        c.text(left, center - rh * 0.21, label, Medium, size, TEXT);
        c.text(
            left,
            center,
            &s.patch.value(i),
            Bold,
            size,
            if active { ACCENT } else { MID },
        );
        c.hit(r, Action::Param(i));
        let map = s.mapping.assignments(s.devices.surface);
        let tag = if s.learn == Some(i) {
            "Listening…".into()
        } else {
            format!("CC {}", map[i])
        };
        let chip = rect(
            left - 2.,
            center + rh * 0.22 - 10.,
            measure(&tag, Medium, 11.) + 13.,
            20.,
        );
        c.round(
            chip,
            4.,
            if s.learn == Some(i) {
                0x584033
            } else {
                0x30333a
            },
        );
        c.center(
            chip.mid().0,
            chip.mid().1,
            &tag,
            Medium,
            11.,
            if s.learn == Some(i) { ACCENT } else { MID },
        );
        c.hit(chip.inset(-3.), Action::Learn(i));
    }
}

fn selector(c: &mut Canvas, r: Rect, label: &str, prev: Action, next: Action) {
    let (x, y) = r.mid();
    c.round(r, 8., PANEL_2);
    c.edge(r, 8., EDGE, 1.);
    c.icon_button((r.x + 22., y), Icon::Left, 17., MID, prev);
    c.icon_button((r.x + r.w - 22., y), Icon::Right, 17., MID, next);
    c.center(
        x,
        y,
        &shorten(label, Medium, 14., r.w - 88.),
        Medium,
        14.,
        TEXT,
    );
}

pub fn modal(c: &mut Canvas, s: &Session, dialog: Dialog) {
    let width = 580_f32.min(c.w - 32.);
    let height = match dialog {
        Dialog::Presets => 595.,
        Dialog::Guide => 570.,
        Dialog::Sections => 157. + s.song().sections().count() as f32 * 48.,
        Dialog::Settings => 616.,
        Dialog::Remove(_) => 232.,
    };
    let x = (c.w - width) / 2.;
    let y = (c.h - height) / 2.;
    c.clear(0xb5080a0d);
    c.round(rect(x, y, width, height), 16., PANEL);
    c.edge(rect(x, y, width, height), 16., 0x43464c, 1.);
    for r in [
        rect(0., 0., x, c.h),
        rect(x + width, 0., x, c.h),
        rect(x, 0., width, y),
        rect(x, y + height, width, y),
    ] {
        c.hit(r, Action::Close);
    }
    let title = match dialog {
        Dialog::Presets => "Piano presets",
        Dialog::Guide => "Playing Sonora",
        Dialog::Sections => "Jump to a passage",
        Dialog::Settings => "Audio & MIDI",
        Dialog::Remove(_) => "Remove score?",
    };
    c.text(x + 27., y + 37., title, Serif, 26., TEXT);
    c.icon_button(
        (x + width - 35., y + 37.),
        Icon::Close,
        19.,
        MID,
        Action::Close,
    );
    c.line(x, y + 72., x + width, y + 72., EDGE, 1.);
    let (x, w) = (x + 26., width - 52.);
    match dialog {
        Dialog::Sections => {
            let song = s.song();
            let mut line = String::new();
            let mut tip_y = y + 96.;
            for word in song.edition.tip.split_whitespace() {
                let next = format!("{line} {word}");
                if measure(next.trim(), Sans, 14.) > w {
                    c.text(x, tip_y, &line, Sans, 14., MID);
                    tip_y += 20.;
                    line = word.into();
                } else {
                    line = next.trim().to_owned();
                }
            }
            c.text(x, tip_y, &line, Sans, 14., MID);
            let at = s.player.current_tick() / song.bar();
            let active = song.sections().rev().find(|&(i, _)| i <= at);
            for (i, (bar, words)) in song.sections().enumerate() {
                let mid = y + 161. + i as f32 * 48.;
                let selected = active == Some((bar, words));
                let col = if selected { ACCENT } else { TEXT };
                if selected {
                    c.round(rect(x - 6., mid - 22., w + 12., 44.), 9., 0x47332b);
                }
                c.text(
                    x + 8.,
                    mid,
                    &format!("Bar {}", bar + 1),
                    Medium,
                    13.,
                    if selected { ACCENT } else { MID },
                );
                c.text(x + 89., mid, words, Serif, 18., col);
                c.right(
                    x + w - 64.,
                    mid,
                    song.dynamic(bar).unwrap_or(""),
                    Medium,
                    14.,
                    MID,
                );
                c.hit(
                    rect(x - 6., mid - 22., w - 39., 44.),
                    Action::Passage { bar, listen: false },
                );
                c.dot(x + w - 20., mid, 16., 0x34363c);
                c.icon(Icon::Play, x + w - 20., mid, 16., col);
                c.hit(
                    rect(x + w - 42., mid - 22., 44., 44.),
                    Action::Passage { bar, listen: true },
                );
            }
        }
        Dialog::Remove(id) => {
            c.text(
                x,
                y + 101.,
                &shorten(&s.library[id].title, Medium, 16., w),
                Medium,
                16.,
                TEXT,
            );
            c.text(
                x,
                y + 133.,
                "Only this library copy will be removed. Your file stays on disk.",
                Sans,
                13.,
                MID,
            );
            c.button(
                rect(x, y + 166., w * 0.48, 42.),
                "Cancel",
                None,
                false,
                Action::Close,
            );
            c.button(
                rect(x + w * 0.52, y + 166., w * 0.48, 42.),
                "Remove",
                None,
                true,
                Action::ConfirmRemove,
            );
        }
        Dialog::Presets => {
            for (i, p) in PRESETS.iter().enumerate() {
                let selected = i == s.preset;
                let top = y + 89. + 60. * i as f32;
                let r = rect(x - 6., top, w + 12., 54.);
                if selected {
                    c.round(r, 9., 0x47332b);
                }
                c.portrait(rect(x + 4., top + 7., 76., 40.), 5., matches!(i, 1 | 3 | 6));
                c.text(
                    x + 96.,
                    top + 17.,
                    p.name,
                    Medium,
                    15.,
                    if selected { ACCENT } else { TEXT },
                );
                c.text(x + 96., top + 37., p.kind, Sans, 12.5, MID);
                c.right(
                    x + w - 42.,
                    top + 27.,
                    &format!("Pad {}", i + 1),
                    Medium,
                    12.,
                    DIM,
                );
                if selected {
                    c.icon(Icon::Check, x + w - 16., top + 27., 18., ACCENT);
                }
                c.hit(r, Action::Preset(i));
            }
        }
        Dialog::Settings => {
            c.icon(Icon::Audio, x + 10., y + 102., 20., ACCENT);
            c.text(x + 31., y + 102., "Audio output", Medium, 15., TEXT);
            let volume = s.patch.0[VOLUME];
            let left = x + w - 129.;
            c.icon_button(
                (left - 27., y + 102.),
                if volume > 0. {
                    Icon::Volume
                } else {
                    Icon::Muted
                },
                18.,
                MID,
                Action::Mute,
            );
            c.round(rect(left, y + 100., 82., 4.), 2., 0x454950);
            if volume > 0. {
                c.round(rect(left, y + 100., 82. * volume, 4.), 2., ACCENT);
            }
            c.dot(left + 82. * volume, y + 102., 5., TEXT);
            c.hit(rect(left, y + 88., 82., 28.), Action::Param(VOLUME));
            c.right(x + w, y + 102., &s.patch.value(VOLUME), Medium, 12., TEXT);
            selector(
                c,
                rect(x, y + 126., w, 46.),
                &s.devices.output,
                Action::Output(-1),
                Action::Output(1),
            );
            let status = if s.devices.underrun {
                "Audio underrun · Increase buffer"
            } else {
                &s.devices.audio
            };
            c.text(
                x,
                y + 193.,
                &shorten(
                    status,
                    Medium,
                    13.,
                    if cfg!(target_arch = "wasm32") {
                        w
                    } else {
                        w - 179.
                    },
                ),
                Medium,
                13.,
                if s.devices.active && !s.devices.underrun {
                    MID
                } else {
                    ACCENT
                },
            );
            #[cfg(not(target_arch = "wasm32"))]
            {
                let bx = x + w;
                let label = if s.buffer_frames == 0 {
                    "Auto".to_string()
                } else {
                    s.buffer_frames.to_string()
                };
                c.right(bx - 118., y + 193., "Buffer", Medium, 13., MID);
                c.icon_button(
                    (bx - 94., y + 193.),
                    Icon::Minus,
                    14.,
                    MID,
                    Action::Buffer(-1),
                );
                c.center(bx - 53., y + 193., &label, Medium, 13., TEXT);
                c.icon_button(
                    (bx - 12., y + 193.),
                    Icon::Plus,
                    14.,
                    MID,
                    Action::Buffer(1),
                );
            }
            c.icon(Icon::Midi, x + 10., y + 240., 20., ACCENT);
            c.text(x + 31., y + 240., "MIDI input", Medium, 15., TEXT);
            if s.devices.pad_output {
                let left = x + w * 0.4;
                c.text(
                    left,
                    y + 240.,
                    if s.lights {
                        "Pad lights on"
                    } else {
                        "Pad lights off"
                    },
                    Medium,
                    13.,
                    if s.lights { ACCENT } else { DIM },
                );
                c.hit(rect(left - 9., y + 222., 108., 36.), Action::PadLights);
            }
            c.right(
                x + w,
                y + 240.,
                if s.devices.connected {
                    "Connected"
                } else {
                    "Offline"
                },
                Medium,
                13.,
                if s.devices.connected { GREEN } else { DIM },
            );
            selector(
                c,
                rect(x, y + 264., w, 46.),
                &s.devices.midi,
                Action::Midi(-1),
                Action::Midi(1),
            );
            c.text(
                x,
                y + 334.,
                "Launchkey 61 MK2  ·  Use Basic Mapping with InControl off.",
                Sans,
                13.,
                MID,
            );
            c.text(
                x,
                y + 358.,
                "MK3 / MK4  ·  Choose Auto to use both USB ports.",
                Sans,
                13.,
                MID,
            );
            c.button(
                rect(x, y + 391., w * 0.48, 41.),
                if cfg!(target_arch = "wasm32") {
                    "Connect MIDI"
                } else {
                    "Refresh devices"
                },
                Some(Icon::Refresh),
                true,
                Action::Refresh,
            );
            c.button(
                rect(x + w * 0.52, y + 391., w * 0.48, 41.),
                "Silence all",
                Some(Icon::Muted),
                false,
                Action::Panic,
            );
            c.line(x, y + 453., x + w, y + 453., EDGE, 1.);
            c.icon(
                Icon::Metro,
                x + 10.,
                y + 481.,
                20.,
                if s.metro { ACCENT } else { MID },
            );
            c.text(x + 30., y + 481., "Metronome", Medium, 15., TEXT);
            c.text(
                x + 128.,
                y + 481.,
                if s.metro { "On" } else { "Off" },
                Medium,
                13.,
                if s.metro { ACCENT } else { DIM },
            );
            c.hit(rect(x, y + 463., 162., 35.), Action::Metro);
            c.text(x + w - 191., y + 481., "Level", Medium, 13., MID);
            c.icon_button(
                (x + w - 129., y + 481.),
                Icon::Minus,
                16.,
                MID,
                Action::ClickVolume(-5),
            );
            c.center(
                x + w - 70.,
                y + 481.,
                &format!("{}%", s.click_volume),
                Medium,
                14.,
                TEXT,
            );
            c.icon_button(
                (x + w - 12., y + 481.),
                Icon::Plus,
                16.,
                MID,
                Action::ClickVolume(5),
            );
            c.text(
                x + 30.,
                y + 517.,
                "Accent the first beat of each bar",
                Sans,
                13.,
                MID,
            );
            c.round(
                rect(x + w - 37., y + 507., 37., 20.),
                10.,
                if s.accent { ACCENT } else { 0x454952 },
            );
            c.dot(
                if s.accent { x + w - 10. } else { x + w - 27. },
                y + 517.,
                7.5,
                if s.accent { DARK } else { MID },
            );
            c.hit(rect(x, y + 501., w, 33.), Action::Accent);
            c.line(x, y + 545., x + w, y + 545., EDGE, 1.);
            c.icon(Icon::Help, x + 10., y + 576., 18., MID);
            c.text(
                x + 30.,
                y + 576.,
                "Keyboard shortcuts & controls",
                Medium,
                14.,
                TEXT,
            );
            c.icon(Icon::Right, x + w - 12., y + 576., 16., MID);
            c.hit(rect(x - 5., y + 556., w + 10., 40.), Action::Guide);
        }
        Dialog::Guide => {
            c.label(x, y + 104., "COMPUTER KEYBOARD", ACCENT);
            for (i, (left, right)) in [
                ("C4 to F5", "A S D F G H J K L ; '"),
                ("Black keys", "W E   T Y U   O P"),
                (
                    "C3 to B3   /   C2 to B2",
                    "Z X C V B N M    /    1 2 3 4 5 6 7",
                ),
                ("Octave   /   Sustain", "[   ]    /    Space"),
                ("Listen   /   Metronome", "Enter    /    \\"),
                ("Turn page   /   Restart", "Left   Right    /    Home"),
                ("Silence all   /   This guide", "Esc    /    F1"),
            ]
            .into_iter()
            .enumerate()
            {
                let top = y + 140. + i as f32 * 30.;
                c.text(x, top, left, Sans, 13.5, MID);
                c.right(x + w, top, right, Medium, 13.5, TEXT);
            }
            c.line(x, y + 351., x + w, y + 351., EDGE, 1.);
            c.label(x, y + 382., "LAUNCHKEY 61 MK2", ACCENT);
            for (i, line) in [
                "Top pads select pianos. The lower row controls practice.",
                "Drag knobs vertically. Click a CC in Studio to reassign it.",
                "Select a note in the score to jump there. Tap BPM to set tempo.",
            ]
            .into_iter()
            .enumerate()
            {
                c.text(x, y + 414. + i as f32 * 25., line, Sans, 13., MID);
            }
            c.text(
                x,
                y + 510.,
                "Salamander Grand Piano v3 · Alexander Holm · CC BY 3.0",
                Sans,
                12.,
                DIM,
            );
            c.text(
                x,
                y + 531.,
                "Bravura, Lora and Inter · SIL Open Font License",
                Sans,
                12.,
                DIM,
            );
        }
    }
}
