//! Grand staff engraved with SMuFL glyphs. Coordinates are in staff spaces.
use super::{draw::*, icons::Icon};
use crate::{
    control::{Action, Tab},
    music::{E, Note, Q, Spelling, notation::Group, practice::Grade},
    session::Session,
};
use tiny_skia::PathBuilder;

const CORRECT: u32 = 0x238463;
const WRONG: u32 = 0xbf4340;
const GUIDE: u32 = 0xdf652b;
const HAIR: u32 = 0xdcd7cd;

fn accidental(alter: i8) -> u32 {
    match alter {
        -1 => 0xe260,
        1 => 0xe262,
        _ => 0xe261,
    }
}
fn brace(c: &mut Canvas, x: f32, y: f32, h: f32) {
    for dir in [-1., 1.] {
        let k = h * dir;
        let mut p = PathBuilder::new();
        p.move_to(x, y);
        p.cubic_to(
            x + 0.11 * h,
            y + 0.09 * k,
            x - 0.036 * h,
            y + 0.345 * k,
            x + 0.076 * h,
            y + 0.50 * k,
        );
        p.cubic_to(
            x - 0.065 * h,
            y + 0.362 * k,
            x + 0.075 * h,
            y + 0.092 * k,
            x,
            y,
        );
        p.close();
        c.fill(p.finish(), INK);
    }
}
fn note_color(s: &Session, n: &Note) -> u32 {
    let p = &s.player;
    if !p.hands.includes(n.bass) {
        return 0xb7b2aa;
    }
    if p.listening {
        return if p.sounding.contains(&n.key)
            && (n.start..n.start + n.len).contains(&p.current_tick())
        {
            GUIDE
        } else {
            INK
        };
    }
    let Ok(index) = p.goals.binary_search_by_key(&n.start, |g| g.tick) else {
        return INK;
    };
    if index == p.index {
        return if p.pressed.contains(&n.key) {
            CORRECT
        } else if p.bad {
            WRONG
        } else {
            GUIDE
        };
    }
    match p.goals[index].grade {
        Grade::Pending => INK,
        Grade::Hit => CORRECT,
        Grade::Corrected => 0x976316,
        Grade::Missed => WRONG,
    }
}
fn ledger(c: &mut Canvas, x: f32, top: f32, y: f32, sp: f32) {
    for j in 1..=10 {
        let d = j as f32 * sp;
        if y < top - d + 0.1 {
            c.line(x - sp, top - d, x + sp, top - d, INK, 0.9);
        }
        if y > top + 4. * sp + d - 0.1 {
            c.line(
                x - sp,
                top + 4. * sp + d,
                x + sp,
                top + 4. * sp + d,
                INK,
                0.9,
            );
        }
    }
}

struct Staff {
    top: f32,
    sp: f32,
    bar_x: f32,
    bar_w: f32,
    start: u32,
    duration: u32,
}
impl Staff {
    fn x(&self, tick: u32) -> f32 {
        let inset = (self.sp * 1.90).min(self.bar_w * 0.13);
        self.bar_x
            + inset
            + (self.bar_w - inset - self.sp * 0.40) * (tick - self.start) as f32
                / self.duration as f32
    }

    fn y(&self, pitch: Spelling, bass: bool) -> f32 {
        let top_step = if bass { 26 } else { 38 };
        self.top + (top_step - pitch.position()) as f32 * self.sp * 0.5
    }

    fn rest(&self, c: &mut Canvas, g: &Group) {
        let sp = self.sp;
        if g.len == self.duration {
            c.glyph(
                self.bar_x + self.bar_w * 0.5 - 0.6 * sp,
                self.top + sp,
                0xe4e3,
                4. * sp,
                0x625f5a,
            );
            return;
        }
        let id = if g.len >= Q * 4 {
            0xe4e3
        } else if g.len >= Q * 2 {
            0xe4e4
        } else if g.len >= Q {
            0xe4e5
        } else if g.len >= E {
            0xe4e6
        } else {
            0xe4e7
        };
        let x = self.x(g.start);
        let y = self.top + if id == 0xe4e3 { sp } else { 2. * sp };
        c.glyph(x - 0.5 * sp, y, id, 4. * sp, 0x625f5a);
        if g.dotted() {
            c.dot(x + sp, y - 0.5 * sp, sp * 0.15, INK);
        }
    }

    fn tie(&self, c: &mut Canvas, a: f32, b: f32, y: f32, sign: f32, color: u32) {
        if b <= a {
            return;
        }
        let h = self.sp * sign;
        let y = y + 0.34 * h;
        let d = (b - a) * 0.25;
        let mut p = PathBuilder::new();
        p.move_to(a, y);
        p.cubic_to(a + d, y + h, b - d, y + h, b, y);
        p.cubic_to(b - d, y + 0.79 * h, a + d, y + 0.79 * h, a, y);
        c.fill(p.finish(), color);
    }

    fn voices(&self, c: &mut Canvas, s: &Session, bass: bool) {
        let sp = self.sp;
        let song = s.song();
        let mut alterations: [i8; 70] = std::array::from_fn(|i| song.key.alter(i % 7));
        let bar = self.start / self.duration;
        let groups = song.staff(bar, bass);
        let y = |n: &Note| self.y(song.spelling(n), bass);
        for run in groups.chunk_by(|a, _| a.right > 0) {
            if run[0].notes.is_empty() {
                self.rest(c, &run[0]);
                continue;
            }
            let first = &run[0];
            let last = run.last().unwrap();
            let low = |g: &Group| y(g.notes[0]);
            let high = |g: &Group| y(g.notes.last().unwrap());
            let mid = |g: &Group| (low(g) + high(g)) * 0.5;
            let up = run.iter().map(mid).sum::<f32>() / run.len() as f32 > self.top + 2. * sp;
            let sign = if up { 1. } else { -1. };
            // Fit a single shallow beam, lifting it as needed to clear
            // the inside notes of a broken chord or octave.
            let span = (self.x(last.start) - self.x(first.start)).max(1.);
            let rise = ((mid(last) - mid(first)) * 0.45).clamp(-0.84 * sp, 0.84 * sp);
            let offset = |g: &Group| (self.x(g.start) - self.x(first.start)) * rise / span;
            let base = run
                .iter()
                .map(|g| {
                    let edge = if up { high(g) } else { low(g) };
                    sign * (edge - offset(g)) - 3.25 * sp
                })
                .fold(f32::INFINITY, f32::min)
                * sign;
            for (index, g) in run.iter().enumerate() {
                let x = self.x(g.start);
                let sx = x + sign * 0.548 * sp;
                let sy = if up {
                    low(g) - 0.15 * sp
                } else {
                    high(g) + 0.15 * sp
                };
                let tip = base + offset(g);
                let col = note_color(s, g.notes[0]);
                if g.len < 4 * Q {
                    c.line(sx, sy, sx, tip, col, (sp * 0.13).max(0.95));
                }
                if run.len() > 1 {
                    let beam = |c: &mut Canvas, level: u8, dx: f32| {
                        let a = level as f32 * sign * sp * 0.77;
                        let b = a + sign * sp * 0.47;
                        let end = tip + dx * rise / span;
                        c.poly(
                            &[
                                (sx, tip + a),
                                (sx + dx, end + a),
                                (sx + dx, end + b),
                                (sx, tip + b),
                            ],
                            col,
                            0.,
                        );
                    };
                    if let Some(next) = run.get(index + 1) {
                        for level in 0..g.right {
                            beam(c, level, self.x(next.start) - x);
                        }
                    }
                    if g.flags() == 2 && g.left.max(g.right) == 1 {
                        beam(c, 1, if g.left == 0 { sp } else { -sp });
                    }
                } else if g.flags() > 0 {
                    let flag = 0xe240 + u32::from(!up) + if g.flags() == 2 { 2 } else { 0 };
                    c.glyph(sx, tip, flag, 4. * sp, col);
                }
                let mut previous: Option<usize> = None;
                let mut last_accidental: Option<usize> = None;
                for i in 0..g.notes.len() {
                    let j = if up { i } else { g.notes.len() - 1 - i };
                    let n = g.notes[j];
                    let p = song.spelling(n);
                    let step = p.position() as usize;
                    let y = self.y(p, bass);
                    let adjacent = previous.is_some_and(|v| v.abs_diff(step) == 1);
                    let x = x + if adjacent { sign * 1.05 * sp } else { 0. };
                    previous = (!adjacent).then_some(step);
                    let col = note_color(s, n);
                    ledger(c, x, self.top, y, sp);
                    if n.start == g.start && alterations[step] != p.alter {
                        let gap = if last_accidental.is_some_and(|v| v.abs_diff(step) < 6) {
                            2.86
                        } else {
                            1.86
                        };
                        c.glyph(x - gap * sp, y, accidental(p.alter), 3.72 * sp, col);
                        alterations[step] = p.alter;
                        last_accidental = Some(step);
                    }
                    let (head, w) = if g.len >= Q * 4 {
                        (0xe0a2, 0.85)
                    } else if g.len >= Q * 2 {
                        (0xe0a3, 0.59)
                    } else {
                        (0xe0a4, 0.59)
                    };
                    c.glyph(x - w * sp, y, head, sp * 4., col);
                    if g.dotted() {
                        let dy = if step.is_multiple_of(2) {
                            -sp * 0.5
                        } else {
                            0.
                        };
                        c.dot(x + 1.06 * sp, y + dy, sp * 0.16, col);
                    }
                    if !song.edition.measures.is_empty() {
                        let dir = if g.notes.len() == 1 {
                            sign
                        } else if j == 0 {
                            1.
                        } else {
                            -1.
                        };
                        let end = g.start + g.len;
                        if n.start + n.len > end {
                            let mut to = self.x(end) - 0.54 * sp;
                            if end == self.start + self.duration {
                                to = if (bar + 1).is_multiple_of(s.page.bars) {
                                    self.bar_x + self.bar_w - 0.14 * sp
                                } else {
                                    self.x(self.start) + self.bar_w - 0.54 * sp
                                };
                            }
                            self.tie(c, x + 0.52 * sp, to, y, dir, col);
                        }
                        if n.start < self.start
                            && g.start == self.start
                            && bar.is_multiple_of(s.page.bars)
                        {
                            self.tie(c, self.bar_x - 0.18 * sp, x - 0.48 * sp, y, dir, col);
                        }
                    }
                }
            }
        }
    }
}

fn system(c: &mut Canvas, s: &Session, first: u32, mid: f32, sp: f32) {
    let song = s.song();
    if first >= song.bars() {
        return;
    }
    let n = s.page.bars;
    let x = if c.w < 630. { 28. } else { 43. };
    let right = c.w - x * 0.80;
    let gap = 9.35 * sp;
    let top = mid - (gap + 4. * sp) / 2.;
    let bottom = top + gap + 4. * sp;
    let fifths = song.key.fifths.clamp(-7, 7);
    let key_width = f32::from(fifths.unsigned_abs()) * 1.02;
    let digits = if song.meter[0].max(song.meter[1]) >= 10 {
        2.
    } else {
        1.
    };
    let meter_width = if first == 0 { 1.48 * digits + 0.65 } else { 0. };
    let prefix = sp * (4.55 + key_width + meter_width);
    let measure_w = (right - x - prefix) / n as f32;
    let last = right - measure_w * ((first + n).saturating_sub(song.bars())) as f32;
    brace(c, x - 1.42 * sp, mid, bottom - top);
    for y in [top, top + gap] {
        for line in 0..=4 {
            let y = y + line as f32 * sp;
            c.line(x, y, last, y, 0x797773, (sp * 0.086).max(0.7));
        }
    }
    c.line(x, top, x, bottom, INK, 1.35);
    c.glyph(x + 0.78 * sp, top + 3. * sp, 0xe050, 4. * sp, INK);
    c.glyph(x + 0.78 * sp, top + gap + sp, 0xe062, 4. * sp, INK);
    let order = if fifths < 0 {
        [2., 0.5, 2.5, 1., 3., 1.5, 3.5]
    } else {
        [0., 1.5, -0.5, 1., 2.5, 0.5, 2.]
    };
    for i in 0..fifths.unsigned_abs() {
        let x = x + (4.05 + f32::from(i) * 1.02) * sp;
        let y = top + order[i as usize] * sp;
        for y in [y, y + gap + sp] {
            c.glyph(x, y, accidental(fifths.signum()), 3.8 * sp, INK);
        }
    }
    if first == 0 {
        for y in [top, top + gap] {
            for (i, num) in song.meter.iter().enumerate() {
                for (j, ch) in num.to_string().chars().enumerate() {
                    c.glyph(
                        x + (4.2
                            + key_width
                            + (digits - num.to_string().len() as f32) * 0.74
                            + j as f32 * 1.48)
                            * sp,
                        y + (1. + 2. * i as f32) * sp,
                        0xe080 + ch.to_digit(10).unwrap(),
                        sp * 3.85,
                        INK,
                    );
                }
            }
        }
    }
    for i in 0..n {
        let bar = first + i;
        if bar >= song.bars() {
            break;
        }
        let left = x + prefix + i as f32 * measure_w;
        let end = left + measure_w;
        let duration = song.bar();
        let start = bar * duration;
        let staff = Staff {
            top,
            sp,
            bar_x: left,
            bar_w: measure_w,
            start,
            duration,
        };
        let tick = s.player.current_tick();
        let current = (start..start + duration).contains(&tick) && !s.player.finished();
        let bar_color = if current { RUST } else { 0x89847b };
        c.center(
            if i == 0 { x } else { left - 0.30 * sp },
            top - sp * 1.90,
            &(bar + 1).to_string(),
            Medium,
            10.5,
            bar_color,
        );
        if current {
            let t = if s.player.listening {
                s.player
                    .goals
                    .get(s.player.index)
                    .map_or(tick, |g| g.tick.max(start))
            } else if s.player.running {
                tick
            } else {
                s.player.current_tick()
            };
            let at = staff.x(t.min(start + duration - 1));
            let width = (sp * 2.74).min(measure_w * 0.25);
            let color = if s.player.bad && !s.player.listening {
                0xee514a
            } else {
                0xff8741
            };
            c.round(
                rect(
                    at - width / 2.,
                    top - sp * 1.1,
                    width,
                    bottom - top + sp * 2.2,
                ),
                5.,
                alpha(color, 50),
            );
            c.line(
                at,
                top - 1.15 * sp,
                at,
                bottom + sp * 1.15,
                alpha(color, 135),
                1.55,
            );
            let high = song
                .at_bar(bar)
                .iter()
                .any(|n| !n.bass && n.start == t && n.key >= 79);
            if !high {
                c.dot(at, top - 1.15 * sp, 3.1, color);
            }
        }
        staff.voices(c, s, false);
        Staff {
            top: top + gap,
            ..staff
        }
        .voices(c, s, true);
        if let Some(m) = song.edition.measures.get(bar as usize) {
            for &(a, b) in &m.pedal {
                let x1 = staff.x(start + a) - sp * 0.4;
                let x2 = if b == duration {
                    end - sp * 0.65
                } else {
                    staff.x(start + b) - sp * 0.70
                };
                let y = bottom + sp * 3.05;
                c.poly(
                    &[(x1, y - sp * 0.54), (x1, y), (x2, y), (x2, y - sp * 0.54)],
                    0x938c80,
                    0.88,
                );
            }
        }
        if bar == song.bars() - 1 {
            c.line(end - sp * 0.65, top, end - sp * 0.65, bottom, INK, 1.);
            c.block(rect(end - sp * 0.31, top, sp * 0.36, bottom - top), INK);
        } else {
            c.line(end, top, end, bottom, 0x53514c, 0.95);
        }
        let goals = &s.player.goals;
        let a = goals.partition_point(|g| g.tick < start);
        let b = goals.partition_point(|g| g.tick < start + duration);
        for j in a..b {
            let t = goals[j].tick;
            let x = staff.x(t);
            let x1 = if j == a {
                left
            } else {
                (x + staff.x(goals[j - 1].tick)) * 0.5
            };
            let x2 = if j + 1 == b {
                end
            } else {
                (x + staff.x(goals[j + 1].tick)) * 0.5
            };
            c.hit(
                rect(x1, top - sp, x2 - x1, bottom - top + 2. * sp),
                Action::Seek(t),
            );
        }
    }
}

fn feedback(c: &mut Canvas, s: &Session, h: f32) {
    let p = &s.player;
    let small = c.w < 655.;
    let y = c.h - h / 2.;
    let pad = if small { 16. } else { 30. };
    c.line(pad, c.h - h, c.w - pad, c.h - h, HAIR, 1.);
    if p.finished() {
        c.icon(Icon::Check, pad + 10., y, 22., CORRECT);
        c.text(pad + 30., y, "Piece complete", Bold, 16., INK);
        c.text(
            pad + 167.,
            y,
            &format!("{}% accuracy", p.accuracy().unwrap_or(0)),
            Medium,
            14.,
            CORRECT,
        );
        c.button(
            rect(c.w - 143., y - 18., 124., 36.),
            "Play again",
            Some(Icon::Reset),
            true,
            Action::Reset,
        );
        return;
    }
    let expected = if p.bad || !p.pressed.is_empty() {
        &p.expected
    } else {
        p.target()
    };
    let mut x = pad;
    let y = if small && !p.listening { y - 15. } else { y };
    let (title, keys, accent) = if p.listening {
        ("Listening", p.sounding.as_slice(), RUST)
    } else if p.bad {
        ("Expected", expected, WRONG)
    } else {
        ("Play next", expected, RUST)
    };
    c.text(x, y, title, Medium, 13.5, MUTED);
    x += measure(title, Medium, 13.5) + 13.;
    let count = if small {
        6
    } else if p.listening {
        8
    } else {
        5
    };
    for &k in keys.iter().take(count) {
        let col = if p.pressed.contains(&k) {
            CORRECT
        } else {
            accent
        };
        let tick = p.goals.get(p.index).map_or(p.current_tick(), |g| g.tick);
        let txt = s.song().note_name(tick, k);
        let width = measure(&txt, Bold, 14.) + if small { 10. } else { 18. };
        c.round(rect(x, y - 14., width, 28.), 6., alpha(col, 29));
        c.center(x + width / 2., y, &txt, Bold, 14., col);
        x += width + 6.;
    }
    if keys.len() > count {
        c.text(
            x,
            y,
            &format!("+{}", keys.len() - count),
            Medium,
            12.,
            accent,
        );
        x += 24.;
    }
    if !p.listening {
        let y = if small {
            x = pad;
            y + 31.
        } else {
            x = (x + 18.).max(c.w * 0.32);
            c.line(x, y - 9., x, y + 9., HAIR, 1.);
            x += 25.;
            y
        };
        c.text(x, y, "Played", Medium, 13.5, MUTED);
        let played = if p.played.is_empty() {
            "—".into()
        } else {
            p.played
                .iter()
                .map(|k| s.song().note_name(p.feedback_tick, *k))
                .collect::<Vec<_>>()
                .join("  ")
        };
        let col = if p.played.is_empty() {
            MUTED
        } else if p.bad {
            WRONG
        } else {
            CORRECT
        };
        let maxw = c.w - x - 243.;
        c.text(
            x + 57.,
            y,
            &shorten(&played, Bold, 14., maxw.max(44.)),
            Bold,
            14.,
            col,
        );
        let acc = p.accuracy().map_or_else(|| "—".into(), |v| format!("{v}%"));
        if let Some(offset) = p.timing {
            let ms = (offset * 60000. / (Q as f64 * s.bpm as f64)).round() as i32;
            let timing = if ms.abs() <= 35 {
                "On time".into()
            } else {
                format!("{} ms {}", ms.abs(), if ms < 0 { "early" } else { "late" })
            };
            c.right(
                c.w - pad - 68.,
                y,
                &timing,
                Medium,
                13.5,
                if ms.abs() <= 35 { CORRECT } else { MUTED },
            );
        } else {
            c.icon(Icon::Target, c.w - pad - 129., y, 17., MUTED);
            c.text(c.w - pad - 113., y, "Accuracy", Medium, 13.5, MUTED);
        }
        c.right(c.w - pad, y, &acc, Bold, 15., INK);
    } else {
        c.right(
            c.w - pad,
            y,
            &format!(
                "Bar {} of {}",
                p.current_tick() / s.song().bar() + 1,
                s.song().bars()
            ),
            Medium,
            14.,
            MUTED,
        );
    }
}

pub fn sheet(c: &mut Canvas, s: &Session) {
    let (w, h) = (c.w, c.h);
    c.clear(BG);
    c.round(rect(0., 0., w, h), 15., PAPER);
    let small = w < 655.;
    let pad = if small { 16. } else { 30. };
    let header = (h * 0.175).clamp(61., 87.);
    let footer = if small {
        77.
    } else {
        (h * 0.122).clamp(48., 67.)
    };
    let size = if small {
        24.
    } else {
        (header * 0.386).min(32.)
    };
    let y = header * 0.42;
    let song = s.song();
    let title = shorten(&song.title, Serif, size, w - 220.);
    let tw = measure(&title, Serif, size);
    c.text(pad, y, &title, Serif, size, INK);
    c.icon(Icon::Down, pad + tw + 18., y + 1.5, 16., MUTED);
    c.hit(
        rect(pad - 8., header * 0.10, tw + 44., header * 0.53),
        Action::Tab(Tab::Library),
    );
    let bar = (s.player.current_tick() / song.bar()) as usize;
    let subtitle = if song.edition.measures.is_empty() {
        shorten(&song.composer, Sans, 13., w - 240.)
    } else {
        format!("{}   ·   {}", song.difficulty(), song.key.label())
    };
    c.text(pad, header * 0.80, &subtitle, Sans, 13., MUTED);
    if let Some((_, phrase)) = song.sections().rev().find(|&(i, _)| i <= bar as u32) {
        let x = pad + measure(&subtitle, Sans, 13.) + 13.;
        c.dot(x, header * 0.80, 1.7, 0xaca69e);
        let level = (0..=bar as u32)
            .rev()
            .find_map(|i| song.dynamic(i))
            .unwrap_or("");
        let cue = shorten(
            &format!("{level}   {phrase}"),
            Medium,
            13.,
            w - x - if w > 735. { 336. } else { 208. },
        );
        let width = measure(&cue, Medium, 13.);
        c.text(x + 13., header * 0.80, &cue, Medium, 13., RUST);
        c.icon(Icon::Down, x + width + 24., header * 0.80, 13., RUST);
        c.hit(
            rect(x + 3., header * 0.64, width + 34., header * 0.35),
            Action::Sections,
        );
    }
    let page = s.player.page(s.page);
    let count = s.player.pages(s.page);
    let y = header * 0.575;
    let x = w - pad - 15.;
    c.icon_button(
        (x - 116., y),
        Icon::Left,
        17.,
        if page == 0 { 0xbeb8ae } else { INK },
        Action::Page(-1),
    );
    c.icon_button(
        (x, y),
        Icon::Right,
        17.,
        if page + 1 >= count { 0xbeb8ae } else { INK },
        Action::Page(1),
    );
    c.center(
        x - 58.,
        y,
        &format!("Page {} / {}", page + 1, count),
        Medium,
        13.,
        0x5a5651,
    );
    if w > 735. {
        c.line(x - 153., y - 10., x - 153., y + 10., HAIR, 1.);
        c.right(
            x - 177.,
            y,
            &format!(
                "Bar {} / {}",
                s.player.current_tick() / song.bar() + 1,
                song.bars()
            ),
            Medium,
            13.,
            MUTED,
        );
    }
    let band = (h - header - footer - 6.) / s.page.systems as f32;
    let sp = (band / 21.0)
        .min(12.4)
        .min((w - 95.) / (s.page.bars as f32 * 17. + 6.));
    for i in 0..s.page.systems {
        let first = page * s.page.size() + s.page.bars * i;
        system(c, s, first, header + (i as f32 + 0.51) * band, sp);
    }
    feedback(c, s, footer);
}
