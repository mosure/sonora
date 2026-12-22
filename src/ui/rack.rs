use super::{draw::*, icons::Icon};
use crate::{
    control::{Action, Tab},
    session::Session,
};
use piano_engine::patch::*;

pub fn transport(c: &mut Canvas, s: &Session) {
    let w = c.w;
    let y = c.h / 2.;
    let small = w < 740.;
    c.clear(BG);
    c.round(rect(0., 0., w, c.h), 13., PANEL);
    c.edge(rect(0.5, 0.5, w - 1., c.h - 1.), 13., 0x2b2f35, 1.);
    let x = if small { 25. } else { 32. };
    c.icon_button((x, y), Icon::Back, 18., MID, Action::Reset);
    c.dot(x + 46., y, 21., ACCENT);
    c.icon(
        if s.player.listening {
            Icon::Pause
        } else {
            Icon::Play
        },
        x + 46.,
        y,
        20.,
        DARK,
    );
    c.hit(rect(x + 25., y - 21., 42., 42.), Action::Listen);
    c.icon_button(
        (x + 91., y),
        Icon::Repeat,
        19.,
        if s.player.looping { ACCENT } else { MID },
        Action::Loop,
    );
    let x = if small { 145. } else { 164. };
    c.line(x, y - 13., x, y + 13., EDGE, 1.);
    let x = x + if small { 27. } else { 34. };
    c.icon_button(
        (x, y),
        Icon::Metro,
        22.,
        if s.metro { ACCENT } else { MID },
        Action::Metro,
    );
    if s.metro {
        for n in 0..s.song().meter[0].min(7) {
            c.dot(
                x + (n as f32 - (s.song().meter[0].min(7) - 1) as f32 * 0.5) * 5.,
                y + 16.,
                1.6,
                if n == s.beat { ACCENT } else { 0x53565d },
            );
        }
    }
    let x = x + if small { 33. } else { 40. };
    c.icon_button((x, y), Icon::Minus, 15., MID, Action::Tempo(-1));
    let bpm = &s.bpm.to_string();
    if small {
        c.center(x + 38., y, bpm, Bold, 16., TEXT);
        c.hit(rect(x + 17., y - 17., 44., 34.), Action::Tap);
    } else {
        c.right(x + 56., y, bpm, Bold, 16., TEXT);
        c.text(x + 62., y + 1., "BPM", Medium, 11., DIM);
        c.hit(rect(x + 18., y - 17., 78., 34.), Action::Tap);
    }
    c.icon_button(
        (x + if small { 76. } else { 111. }, y),
        Icon::Plus,
        15.,
        MID,
        Action::Tempo(1),
    );
    let right = w - if small { 15. } else { 22. };
    let width = if small { 83. } else { 166. };
    let x = right - width;
    let color = if s.player.timed { MID } else { ACCENT };
    if small {
        c.text(
            x,
            y,
            if s.player.timed { "Time" } else { "Wait" },
            Medium,
            13.,
            TEXT,
        );
    } else {
        c.text(
            x,
            y,
            if s.player.timed {
                "In time"
            } else {
                "Wait for notes"
            },
            Medium,
            13.5,
            TEXT,
        );
    }
    c.round(
        rect(right - 37., y - 10., 37., 20.),
        10.,
        if s.player.timed { 0x454952 } else { ACCENT },
    );
    c.dot(
        if s.player.timed {
            right - 27.
        } else {
            right - 10.
        },
        y,
        7.5,
        if s.player.timed { color } else { DARK },
    );
    c.hit(rect(x - 7., y - 18., width + 12., 36.), Action::Timed);
    let x = x - if small { 50. } else { 37. };
    if !small {
        c.line(x + 16., y - 13., x + 16., y + 13., EDGE, 1.);
        let left = x - 126.;
        c.icon(Icon::Hand, left, y, 18., MID);
        c.text(left + 18., y, s.player.hands.name(), Medium, 13.5, TEXT);
        c.icon(Icon::Down, x - 7., y, 13., MID);
        c.hit(rect(left - 13., y - 18., 145., 36.), Action::Hands);
    } else {
        let label = match s.player.hands {
            crate::music::practice::Hands::Both => "L+R",
            crate::music::practice::Hands::Right => "R",
            crate::music::practice::Hands::Left => "L",
        };
        c.icon(Icon::Hand, x - 10., y, 18., MID);
        c.text(
            x + 3.,
            y,
            label,
            Medium,
            11.,
            if label == "L+R" { MID } else { ACCENT },
        );
        c.hit(rect(x - 26., y - 18., 58., 36.), Action::Hands);
    }
}

pub fn knob(c: &mut Canvas, x: f32, y: f32, r: f32, value: f32) {
    let a = 2.28;
    let total = 4.86;
    let t = a + value * total;
    c.arc((x, y), r, (a, a + total), 0x454951, 3.);
    if value > 0.001 {
        c.arc((x, y), r, (a, t), ACCENT, 3.);
    }
    let ri = r - 5.0;
    c.dot(x, y + 2., ri + 1., 0x111216);
    c.gradient(
        rect(x - ri, y - ri, 2. * ri, 2. * ri),
        ri,
        &[(0., 0x51545c), (0.5, 0x393d44), (1., 0x2a2e34)],
        false,
    );
    c.ring(x, y, ri - 0.3, 0x575b62, 0.7);
    c.line(
        x + t.cos() * ri * 0.48,
        y + t.sin() * ri * 0.48,
        x + t.cos() * ri * 0.88,
        y + t.sin() * ri * 0.88,
        TEXT,
        2.,
    );
}

pub fn portrait(c: &mut Canvas, s: &Session, r: Rect) {
    c.portrait(r, 13., matches!(s.preset, 1 | 3 | 6));
    c.gradient(
        r,
        13.,
        &[(0., 0x24000000), (0.4, 0x01000000), (1., 0xe809090b)],
        false,
    );
    let x = r.x + 20.;
    let y = r.y + r.h - 32.;
    c.label(x, y - 30., "INSTRUMENT", 0xe6cbb8);
    c.text(
        x,
        y,
        PRESETS[s.preset].name,
        Serif,
        if r.w > 280. { 25. } else { 21. },
        TEXT,
    );
    c.dot(r.x + r.w - 33., y - 1., 15., 0x9a363638);
    c.icon(Icon::Down, r.x + r.w - 33., y - 1., 15., TEXT);
    c.hit(r, Action::Presets);
}

pub fn wave_bounds(w: f32, h: f32) -> Rect {
    let wh = (h * 0.26).clamp(112., 214.);
    rect(0., h - wh, w, wh)
}

pub fn rack(c: &mut Canvas, s: &Session) {
    let (w, h) = (c.w, c.h);
    let wh = wave_bounds(w, h).h;
    let ph = (h * 0.38).min(w * 0.67);
    c.clear(BG);
    c.round(rect(0., 0., w, h - wh - 14.), 14., PANEL);
    c.edge(rect(0.5, 0.5, w - 1., h - wh - 15.), 14., 0x2b2f35, 1.);
    portrait(c, s, rect(0., 0., w, ph));
    let space = h - wh - ph - 14.;
    let y = ph + space * 0.17;
    c.text(20., y, "Sound controls", Medium, 14., TEXT);
    c.right(w - 39., y, "Studio", Medium, 12.5, ACCENT);
    c.icon(Icon::Arrow, w - 25., y, 15., ACCENT);
    c.hit(rect(w - 95., y - 16., 82., 32.), Action::Tab(Tab::Studio));
    let step = (w - 22.) / 4.;
    let r = (step * 0.333).min(space * 0.158).min(30.);
    for (i, title) in ["Reverb", "Resonance", "Tone", "Touch"]
        .into_iter()
        .enumerate()
    {
        let x = 11. + (i as f32 + 0.5) * step;
        let y = ph + space * 0.494;
        knob(c, x, y, r, s.patch.0[i]);
        c.center(
            x,
            ph + space * 0.738,
            title,
            Medium,
            if step < 75. { 11.3 } else { 12.1 },
            MID,
        );
        c.center(x, ph + space * 0.865, &s.patch.value(i), Medium, 13., TEXT);
        c.hit(
            rect(x - step / 2., y - r - 6., step, space * 0.63),
            Action::Param(i),
        );
    }
}

pub fn waveform(c: &mut Canvas, s: &Session) {
    let (w, h) = (c.w, c.h);
    c.clear(BG);
    c.round(rect(0., 0., w, h), 14., PANEL);
    c.edge(rect(0.5, 0.5, w - 1., h - 1.), 14., 0x2b2f35, 1.);
    c.text(20., 25., "Waveform", Medium, 14., TEXT);
    let label = if s.live { "Live" } else { "Preview" };
    let color = if s.live { GREEN } else { DIM };
    c.dot(w - 29. - measure(label, Sans, 12.), 25., 3., color);
    c.right(w - 19., 25., label, Sans, 12., color);
    let y = h * 0.565 + 10.;
    let height = (h - 58.) * 0.44;
    let len = w - 40.;
    let peak = s.waveform.iter().map(|x| x.abs()).fold(0.016, f32::max);
    for i in 0..5 {
        let dy = (i as f32 - 2.) * height * 0.52;
        c.line(
            20.,
            y + dy,
            w - 20.,
            y + dy,
            if i == 2 { 0x4c3c39 } else { 0x2a2d33 },
            0.8,
        );
    }
    for i in 0..=8 {
        let x = 20. + i as f32 * len / 8.;
        c.line(x, y - height, x, y + height, 0x2a2d33, 0.7);
    }
    if s.live {
        let curve: Vec<_> = s
            .waveform
            .iter()
            .enumerate()
            .map(|(i, v)| (20. + i as f32 / 511. * len, y - v * height / peak))
            .collect();
        c.poly(&curve, 0x25ff9966, 4.);
        c.poly(&curve, ACCENT, 1.35);
    } else {
        let res = (len / 2.6).round() as usize;
        for i in 0..res {
            let v = s.waveform[i * 512 / res..(i + 1) * 512 / res]
                .iter()
                .copied()
                .fold(0., f32::max);
            let x = 20. + i as f32 * len / res as f32;
            let dy = (height * v / peak).max(0.5);
            c.line(x, y - dy, x, y + dy, ACCENT, 1.35);
        }
    }
}
