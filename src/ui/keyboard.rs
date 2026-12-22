use super::{draw::*, icons::Icon};
use crate::{
    control::{Action, Tab},
    music,
    session::Session,
};
use piano_engine::patch::VOLUME;

fn black(n: u8) -> bool {
    matches!(n % 12, 1 | 3 | 6 | 8 | 10)
}
const DECK: f32 = 47.;

#[derive(Clone, Copy)]
pub struct Keyboard {
    pub first: u8,
    pub last: u8,
    width: f32,
    height: f32,
}
impl Keyboard {
    pub fn new(s: &Session, w: f32, h: f32) -> Self {
        let (first, last) = if w < 700. {
            // Only extend the upper end for an original that needs it.
            // Keep the same keys under the fingers across all its pages.
            let first = (36i16 + s.octave as i16 * 12).clamp(21, 60) as u8;
            let mut last = first + 48;
            if s.octave == 0 && s.tab == Tab::Practice && !s.song().edition.measures.is_empty() {
                for n in &s.song().notes {
                    last = last.max(n.key);
                }
                last += u8::from(black(last));
            }
            (first, last)
        } else if s.full {
            (21, 108)
        } else {
            (36, 96)
        };
        let white = (first..=last).filter(|n| !black(*n)).count();
        Self {
            first,
            last,
            width: w / white as f32,
            height: h - DECK,
        }
    }
    pub fn keys(self, sharps: bool) -> impl Iterator<Item = (u8, Rect)> {
        let mut pos = 0;
        (self.first..=self.last).filter_map(move |n| {
            let offset = match n % 12 {
                1 | 6 => -0.065,
                3 | 10 => 0.065,
                _ => 0.,
            };
            let x = pos as f32 * self.width;
            let r = if black(n) {
                rect(
                    x + self.width * (offset - 0.31),
                    DECK,
                    self.width * 0.62,
                    self.height * 0.61,
                )
            } else {
                pos += 1;
                rect(x, DECK, self.width, self.height)
            };
            (sharps == black(n)).then_some((n, r))
        })
    }
    pub fn hit(self, x: f32, y: f32) -> Option<(u8, u8)> {
        for (n, r) in self.keys(true).chain(self.keys(false)) {
            if r.contains(x, y) {
                let v = ((y - r.y) / r.h * 53. + 56.) as u8;
                return Some((n, v));
            }
        }
        None
    }
}

fn tint(s: &Session, k: u8) -> Option<u32> {
    if s.tab != Tab::Practice || s.dialog.is_some() {
        return (s.keys[k as usize] != 0).then_some(ACCENT);
    }
    let p = &s.player;
    if p.listening {
        return if s.keys[k as usize] != 0 {
            Some(GREEN)
        } else {
            p.sounding.contains(&k).then_some(ACCENT)
        };
    }
    if s.keys[k as usize] != 0 {
        return Some(if p.bad && !p.expected.contains(&k) {
            RED
        } else {
            GREEN
        });
    }
    if p.pressed.contains(&k) {
        return Some(GREEN);
    }
    if p.target().contains(&k) {
        return Some(ACCENT);
    }
    None
}

pub fn keyboard(c: &mut Canvas, s: &Session) {
    let (w, h) = (c.w, c.h);
    let board = Keyboard::new(s, w, h);
    let y = 20.;
    c.clear(BG);
    c.icon(Icon::Piano, 12., y, 21., MID);
    c.text(31., y, "Keyboard", Medium, 14., TEXT);
    if w >= 700. {
        c.text(
            121.,
            y,
            if s.full { "88 keys" } else { "61 keys" },
            Medium,
            13.,
            MID,
        );
        c.icon(Icon::Down, 184., y, 13., DIM);
        c.hit(rect(109., y - 16., 91., 32.), Action::ToggleRange);
    }
    if w > 990. && s.tab == Tab::Practice {
        let mut x = w * 0.5 - 183.;
        for (text, col) in [
            ("Next note", ACCENT),
            ("Correct", GREEN),
            ("Incorrect", RED),
        ] {
            c.dot(x, y, 4., col);
            c.text(x + 13., y, text, Sans, 12.5, MID);
            x += measure(text, Sans, 12.5) + 42.;
        }
    }
    let x = w - 160.;
    c.text(x - 164., y, "Octave", Medium, 13., MID);
    c.icon_button((x - 88., y), Icon::Minus, 15., MID, Action::Octave(-1));
    c.center(x - 58., y, &s.octave.to_string(), Medium, 14., TEXT);
    c.icon_button((x - 28., y), Icon::Plus, 15., MID, Action::Octave(1));
    c.line(x, y - 9., x, y + 9., EDGE, 1.);
    let sustained = s.pedal > 0. || (s.player.listening && s.player.pedal);
    let col = if sustained { ACCENT } else { MID };
    c.icon(Icon::Pedal, x + 29., y, 18., col);
    c.text(x + 46., y, "Sustain", Medium, 13., col);
    c.round(
        rect(w - 52., y - 11., 51., 22.),
        5.,
        if sustained { 0x64402d } else { PANEL_2 },
    );
    c.edge(
        rect(w - 52., y - 11., 51., 22.),
        5.,
        if sustained { ACCENT } else { EDGE },
        1.,
    );
    c.center(
        w - 26.,
        y,
        if sustained { "On" } else { "Space" },
        Medium,
        11.5,
        col,
    );
    c.hit(rect(x + 10., y - 16., 150., 32.), Action::Pedal);

    // Each key has a shaded bevel, a playing surface and a separate lip.
    c.round(rect(0., DECK - 4., w, h - DECK + 4.), 6., 0x090a0c);
    c.block(rect(1., DECK - 3., w - 2., 3.), 0x823329);
    for (k, b) in board.keys(false) {
        let Rect { x, y, w, h } = b;
        let active = tint(s, k);
        let down = s.keys[k as usize] > 0 || s.player.sounding.contains(&k);
        let r = rect(x + 0.58, y, w - 1.16, h);
        c.round(r, 4., 0xa7a59f);
        let front = rect(r.x, r.y, r.w, r.h - if down { 1. } else { 5. });
        c.gradient(
            front,
            3.4,
            &[
                (0., 0xaaa9a8),
                (0.11, 0xe2e1de),
                (0.52, 0xf4f3f0),
                (0.85, 0xfdfbf6),
                (1., 0xeae8e2),
            ],
            false,
        );
        c.gradient(
            front,
            3.4,
            &[
                (0., 0x30000000),
                (0.12, 0x01000000),
                (0.90, 0x01ffffff),
                (1., 0x19000000),
            ],
            true,
        );
        if let Some(col) = active {
            let a = if down { 243 } else { 185 };
            c.gradient(
                front,
                3.4,
                &[
                    (0., alpha(col, 61)),
                    (0.60, alpha(col, a - 60)),
                    (1., alpha(col, a)),
                ],
                false,
            );
            c.round(rect(r.x + 0.4, y + h - 5., r.w - 0.8, 4.5), 2., col);
            c.dot(
                x + w / 2.,
                y + h - 39.,
                3.5,
                if col == ACCENT { RUST } else { INK },
            );
        }
        if k.is_multiple_of(12) || active.is_some() {
            c.center(
                x + w / 2.,
                y + h - 20.,
                &music::name(k),
                Medium,
                (w * 0.46).clamp(9., 12.5),
                if active.is_some() { INK } else { 0x888884 },
            );
        }
    }
    for (k, b) in board.keys(true) {
        let r = b;
        let down = s.keys[k as usize] != 0 || s.player.sounding.contains(&k);
        c.round(rect(r.x - 1.8, r.y, r.w + 4., r.h + 3.), 4., 0x40000000);
        c.round(rect(r.x + 1., r.y, r.w + 1., r.h + 1.5), 3.5, 0x55000000);
        c.round(r, 3.5, 0x08090c);
        let top = rect(r.x + 1., r.y, r.w - 2., r.h - if down { 3. } else { 7. });
        c.gradient(
            top,
            2.5,
            &[(0., 0x090a0c), (0.65, 0x1a1b1f), (1., 0x303137)],
            false,
        );
        c.gradient(
            top,
            2.5,
            &[
                (0., 0x39ffffff),
                (0.1, 0x01ffffff),
                (0.9, 0x01000000),
                (1., 0x44000000),
            ],
            true,
        );
        c.line(
            top.x + 1.,
            top.y + top.h - 0.7,
            top.x + top.w - 1.,
            top.y + top.h - 0.7,
            0x56575a,
            1.,
        );
        if let Some(col) = tint(s, k) {
            c.gradient(
                top,
                2.,
                &[(0., alpha(col, 30)), (1., alpha(col, 202))],
                false,
            );
            c.dot(top.mid().0, top.y + top.h - 8., 3., col);
        }
    }
}

pub fn header(c: &mut Canvas, s: &Session, pad: f32) {
    let (w, h) = (c.w, c.h);
    let y = h / 2.;
    let small = w < 800.;
    c.clear(BG);
    c.block(rect(0., h - 1., w, 1.), 0x292c32);
    for (i, (offset, height)) in [(0., 20.), (-6., 28.), (-1., 23.), (-5., 18.)]
        .into_iter()
        .enumerate()
    {
        let x = pad + i as f32 * 7.5;
        c.round(rect(x, y - 8. + offset, 5.2, height), 1.5, ACCENT);
    }
    if !small {
        c.text(pad + 41., y - 0.6, "Sonora", Serif, 26., TEXT);
    }
    let cx = if small { w / 2. - 6. } else { w * 0.45 };
    let stride = if small { 101. } else { 135. };
    for (i, (t, label, icon)) in [
        (Tab::Practice, "Practice", Icon::Practice),
        (Tab::Library, "Library", Icon::Books),
        (Tab::Studio, "Studio", Icon::Sliders),
    ]
    .into_iter()
    .enumerate()
    {
        let x = cx + (i as f32 - 1.) * stride;
        let active = t == s.tab;
        let col = if active { ACCENT } else { MID };
        if !small {
            c.icon(icon, x - 34., y, 18., col);
        }
        c.center(
            x + if small { 0. } else { 12. },
            y,
            label,
            if active { Bold } else { Medium },
            14.5,
            col,
        );
        if active {
            c.round(rect(x - stride * 0.37, h - 3., stride * 0.74, 3.), 1.5, col);
        }
        c.hit(
            rect(x - stride * 0.46, y - 20., stride * 0.92, 40.),
            Action::Tab(t),
        );
    }
    let end = w - pad - 11.;
    c.icon_button((end, y), Icon::Settings, 21., MID, Action::Settings);
    if small {
        return;
    }
    c.line(end - 32., y - 10., end - 32., y + 10., EDGE, 1.);
    let volume = s.patch.0[VOLUME];
    let x = end - 137.;
    c.icon_button(
        (x - 24., y),
        if volume > 0. {
            Icon::Volume
        } else {
            Icon::Muted
        },
        19.,
        MID,
        Action::Mute,
    );
    c.round(rect(x, y - 2., 82., 4.), 2., 0x454950);
    if volume > 0. {
        c.round(rect(x, y - 2., 82. * volume, 4.), 2., ACCENT);
    }
    c.dot(x + 82. * volume, y, 5.5, TEXT);
    c.hit(rect(x, y - 12., 82., 24.), Action::Param(VOLUME));
    if w >= 1000. {
        let midi = if s.devices.connected {
            if s.devices.midi.to_lowercase().contains("launchkey") {
                "Launchkey 61"
            } else {
                "MIDI online"
            }
        } else if cfg!(target_arch = "wasm32") {
            "Connect MIDI"
        } else {
            "MIDI devices"
        };
        let x = x - 201.;
        let color = if s.devices.connected { GREEN } else { MID };
        c.round(rect(x, y - 17., 145., 34.), 17., PANEL);
        c.edge(rect(x, y - 17., 145., 34.), 17., EDGE, 1.);
        c.icon(Icon::Midi, x + 19., y, 17., color);
        c.text(x + 35., y, midi, Medium, 12.5, TEXT);
        c.dot(
            x + 129.,
            y,
            3.6,
            if s.devices.connected { GREEN } else { 0x757b84 },
        );
        c.hit(rect(x, y - 18., 145., 36.), Action::Settings);
    }
}
