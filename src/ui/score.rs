//! Grand staff engraved with SMuFL glyphs. Coordinates are in staff spaces.
use super::{draw::*, icons::Icon};
use crate::{
    control::{Action, Tab},
    music::{self, E, Note, Q, practice::Grade},
    session::Session,
};
use tiny_skia::PathBuilder;

const CORRECT: u32 = 0x238463;
const WRONG: u32 = 0xbf4340;
const GUIDE: u32 = 0xdf652b;
const HAIR: u32 = 0xdcd7cd;

fn diatonic(key: u8) -> i32 {
    (i32::from(key) / 12 - 1) * 7 + [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6][key as usize % 12]
}
fn sharp(key: u8) -> bool {
    matches!(key % 12, 1 | 3 | 6 | 8 | 10)
}
fn note_y(n: &Note, top: f32, sp: f32) -> f32 {
    let step = if n.bass { 26 } else { 38 };
    top + (step - diatonic(n.key)) as f32 * sp / 2.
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

    fn voices(&self, c: &mut Canvas, s: &Session, notes: &[Note], bass: bool) {
        let sp = self.sp;
        let top = self.top;
        let bottom = top + 4. * sp;
        let hand: Vec<_> = notes.iter().filter(|n| n.bass == bass).collect();
        if hand.is_empty() {
            c.glyph(
                self.bar_x + self.bar_w * 0.5 - 0.6 * sp,
                top + sp,
                0xe4e3,
                4. * sp,
                0x625f5a,
            );
            return;
        }
        let chords: Vec<_> = hand.chunk_by(|a, b| a.start == b.start).collect();
        let mut beam: Option<(f32, f32, u32, bool)> = None;
        let mut alterations = [false; 100];
        let mut prev = self.start;
        for (i, group) in chords.iter().enumerate() {
            let first = group[0];
            let t = first.start;
            let x = self.x(t);
            let y0 = note_y(first, top, sp);
            let y1 = note_y(group.last().unwrap(), top, sp);
            if t > prev + Q / 8 {
                let len = t - prev;
                let rest = if len >= Q * 2 {
                    0xe4e4
                } else if len >= Q {
                    0xe4e5
                } else if len >= E {
                    0xe4e6
                } else {
                    0xe4e7
                };
                c.glyph(
                    self.x(prev) - 0.4 * sp,
                    top + 2. * sp,
                    rest,
                    4. * sp,
                    0x625f5a,
                );
            }
            prev = t + first.len;
            let pair = first.len <= E
                && t.is_multiple_of(first.len * 2)
                && beam.is_none()
                && chords
                    .get(i + 1)
                    .is_some_and(|next| next[0].len == first.len && next[0].start == t + first.len);
            let mut up = (y0 + y1) * 0.5 > top + 1.95 * sp;
            if pair {
                up = (y0 + note_y(chords[i + 1][0], top, sp)) * 0.5 > top + 1.95 * sp;
            }
            if let Some((_, _, _, u)) = beam {
                up = u;
            }
            let color = note_color(s, first);
            let sign = if up { 1. } else { -1. };
            let sx = x + sign * 0.548 * sp;
            let sy = if up { y0 - 0.15 * sp } else { y1 + 0.15 * sp };
            let tip = if up { y1 - 3.25 * sp } else { y0 + 3.25 * sp };
            if first.len < 4 * Q {
                c.line(sx, sy, sx, tip, color, sp * 0.13);
                if let Some((px, py, col, _)) = beam.take() {
                    for level in 0..if first.len < E { 2 } else { 1 } {
                        let a = level as f32 * sign * sp * 0.76;
                        let b = a + sign * 0.47 * sp;
                        c.poly(
                            &[(px, py + a), (sx, tip + a), (sx, tip + b), (px, py + b)],
                            col,
                            0.,
                        );
                    }
                } else if pair {
                    beam = Some((sx, tip, color, up));
                } else if first.len < Q {
                    let flag = 0xe240 + u32::from(!up) + if first.len < E { 2 } else { 0 };
                    c.glyph(sx, tip, flag, 4. * sp, color);
                }
            }
            let mut last = None;
            for &n in *group {
                let step = diatonic(n.key) as usize;
                let y = note_y(n, top, sp);
                let shift = if last == Some(step.wrapping_sub(1)) {
                    sign * sp
                } else {
                    0.
                };
                let x = x + shift;
                let col = note_color(s, n);
                ledger(c, x, top, y, sp);
                if alterations[step] != sharp(n.key) {
                    c.glyph(
                        x - 1.9 * sp,
                        y,
                        if sharp(n.key) { 0xe262 } else { 0xe261 },
                        sp * 3.75,
                        col,
                    );
                    alterations[step] = sharp(n.key);
                }
                let (head, w) = if n.len >= Q * 4 {
                    (0xe0a2, 0.85)
                } else if n.len >= Q * 2 {
                    (0xe0a3, 0.59)
                } else {
                    (0xe0a4, 0.59)
                };
                c.glyph(x - w * sp, y, head, sp * 4., col);
                if [E + E / 2, Q + E, 3 * Q].contains(&n.len) {
                    let dy = if ((bottom - y) / sp * 2.).round() as i32 % 2 == 0 {
                        -sp * 0.5
                    } else {
                        0.
                    };
                    c.dot(x + 1.08 * sp, y + dy, sp * 0.16, col);
                }
                last = Some(step);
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
    let prefix = sp * (if first == 0 { 7.0 } else { 5.1 });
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
    if first == 0 {
        for y in [top, top + gap] {
            for (i, num) in song.meter.iter().enumerate() {
                for (j, ch) in num.to_string().chars().enumerate() {
                    c.glyph(
                        x + (4.2 + j as f32 * 1.35) * sp,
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
        c.text(
            if i == 0 { x - 2. } else { left + 3. },
            top - sp * 1.77,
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
            c.dot(at, top - 1.15 * sp, 3.1, color);
        }
        let notes = song.at_bar(bar);
        staff.voices(c, s, notes, false);
        Staff {
            top: top + gap,
            ..staff
        }
        .voices(c, s, notes, true);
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
        3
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
        let txt = music::name(k);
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
        x = (x + 18.).max(c.w * 0.32);
        c.line(x, y - 9., x, y + 9., HAIR, 1.);
        x += if small { 14. } else { 25. };
        c.text(x, y, "Played", Medium, 13.5, MUTED);
        let played = if p.played.is_empty() {
            "—".into()
        } else {
            music::chord(&p.played)
        };
        let col = if p.played.is_empty() {
            MUTED
        } else if p.bad {
            WRONG
        } else {
            CORRECT
        };
        let maxw = c.w - x - if small { 130. } else { 243. };
        c.text(
            x + 57.,
            y,
            &shorten(&played, Bold, 14., maxw.max(44.)),
            Bold,
            14.,
            col,
        );
        let acc = p.accuracy().map_or_else(|| "—".into(), |v| format!("{v}%"));
        if !small {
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
    let footer = (h * 0.122).clamp(48., 67.);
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
        rect(pad - 8., y - 19., tw + 44., 38.),
        Action::Tab(Tab::Library),
    );
    let subtitle = shorten(&song.composer, Sans, 13., w - 295.);
    c.text(pad, header * 0.80, &subtitle, Sans, 13., MUTED);
    if !small {
        let x = pad + measure(&subtitle, Sans, 13.) + 13.;
        c.dot(x, header * 0.80, 1.7, 0xaca69e);
        c.text(
            x + 13.,
            header * 0.80,
            song.difficulty(),
            Medium,
            13.,
            MUTED,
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
    let sp = (band / 19.55)
        .min(12.4)
        .min((w - 95.) / (s.page.bars as f32 * 17. + 6.));
    for i in 0..s.page.systems {
        let first = page * s.page.size() + s.page.bars * i;
        system(c, s, first, header + (i as f32 + 0.55) * band, sp);
    }
    feedback(c, s, footer);
}
