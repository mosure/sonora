//! Resolution-independent paint for the custom Bevy UI panels. Glyph outlines
//! are cached at font size and transformed at paint time, including SMuFL.
use crate::control::Action;
use std::{cell::RefCell, collections::HashMap};
use tiny_skia::*;
use ttf_parser::{Face, OutlineBuilder, Tag};

pub const BG: u32 = 0x111317;
pub const PANEL: u32 = 0x1c1f25;
pub const PANEL_2: u32 = 0x24282f;
pub const EDGE: u32 = 0x33373e;
pub const TEXT: u32 = 0xf5f4f1;
pub const MID: u32 = 0xb5b9c2;
pub const DIM: u32 = 0x9197a2;
pub const ACCENT: u32 = 0xff9966;
pub const DARK: u32 = 0x241a15;
pub const GREEN: u32 = 0x74d9ad;
pub const RED: u32 = 0xfa7979;
pub const INK: u32 = 0x282728;
pub const PAPER: u32 = 0xf9f6ef;
pub const MUTED: u32 = 0x746f68;
pub const RUST: u32 = 0xca5622;

pub fn color(c: u32) -> Color {
    Color::from_rgba8(
        (c >> 16) as u8,
        (c >> 8) as u8,
        c as u8,
        if c <= 0xffffff { 255 } else { (c >> 24) as u8 },
    )
}
pub fn alpha(c: u32, a: u8) -> u32 {
    (c & 0xffffff) | (a.max(1) as u32) << 24
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn shifted(self, x: f32, y: f32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
    }
    pub fn mid(self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
    pub fn inset(self, d: f32) -> Self {
        rect(self.x + d, self.y + d, self.w - 2. * d, self.h - 2. * d)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    pub bounds: Rect,
    pub action: Action,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Sans,
    Medium,
    Bold,
    Serif,
    Music,
}
pub use Font::*;

struct Builder(PathBuilder);
impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}
struct Glyph {
    path: Option<Path>,
    advance: f32,
    scale: f32,
}
struct Fonts {
    faces: [Face<'static>; 5],
    cache: HashMap<(Font, char), Glyph>,
}
impl Fonts {
    fn new() -> Self {
        fn face(data: &'static [u8], weight: f32) -> Face<'static> {
            let mut f = Face::parse(data, 0).unwrap();
            f.set_variation(Tag::from_bytes(b"wght"), weight);
            f
        }
        let inter = include_bytes!("../../assets/fonts/Inter.ttf");
        Self {
            faces: [
                face(inter, 420.),
                face(inter, 530.),
                face(inter, 650.),
                face(include_bytes!("../../assets/fonts/Lora.ttf"), 530.),
                face(include_bytes!("../../assets/fonts/Bravura.otf"), 400.),
            ],
            cache: HashMap::new(),
        }
    }
    fn glyph(&mut self, font: Font, c: char) -> &Glyph {
        self.cache.entry((font, c)).or_insert_with(|| {
            let f = &self.faces[font as usize];
            let id = f
                .glyph_index(c)
                .or_else(|| f.glyph_index('·'))
                .unwrap_or(ttf_parser::GlyphId(0));
            let mut builder = Builder(PathBuilder::new());
            f.outline_glyph(id, &mut builder);
            let scale = 1. / f.units_per_em() as f32;
            Glyph {
                path: builder.0.finish(),
                scale,
                advance: f.glyph_hor_advance(id).unwrap_or_default() as f32 * scale,
            }
        })
    }
}
thread_local! {
    static FONTS:RefCell<Fonts>=RefCell::new(Fonts::new());
    static GRAND:Pixmap=Pixmap::decode_png(include_bytes!("../../assets/art/grand.png")).unwrap();
    static UPRIGHT:Pixmap=Pixmap::decode_png(include_bytes!("../../assets/art/upright.png")).unwrap();
}

pub fn measure(s: &str, font: Font, size: f32) -> f32 {
    FONTS.with_borrow_mut(|f| s.chars().map(|c| f.glyph(font, c).advance * size).sum())
}
pub fn shorten(s: &str, font: Font, size: f32, max: f32) -> String {
    if measure(s, font, size) <= max {
        return s.to_string();
    }
    let mut total = measure("…", font, size);
    let mut out = String::new();
    FONTS.with_borrow_mut(|f| {
        for c in s.chars() {
            total += f.glyph(font, c).advance * size;
            if total > max {
                break;
            }
            out.push(c);
        }
    });
    out.push('…');
    out
}

fn rounded(r: Rect, radius: f32) -> Option<Path> {
    let Rect { x, y, w, h } = r;
    if w <= 0. || h <= 0. {
        return None;
    }
    let a = radius.min(w / 2.).min(h / 2.);
    let b = a * 0.447715;
    let mut p = PathBuilder::new();
    p.move_to(x + a, y);
    p.line_to(x + w - a, y);
    p.cubic_to(x + w - b, y, x + w, y + b, x + w, y + a);
    p.line_to(x + w, y + h - a);
    p.cubic_to(x + w, y + h - b, x + w - b, y + h, x + w - a, y + h);
    p.line_to(x + a, y + h);
    p.cubic_to(x + b, y + h, x, y + h - b, x, y + h - a);
    p.line_to(x, y + a);
    p.cubic_to(x, y + b, x + b, y, x + a, y);
    p.close();
    p.finish()
}

fn paint(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c));
    p
}

pub struct Canvas {
    pub pix: Pixmap,
    pub w: f32,
    pub h: f32,
    pub hits: Vec<Hit>,
    s: f32,
    trans: Transform,
}
impl Canvas {
    pub fn new(w: f32, h: f32, s: f32) -> Self {
        let pix = Pixmap::new(
            (w * s).round().max(1.) as u32,
            (h * s).round().max(1.) as u32,
        )
        .unwrap();
        Self {
            pix,
            w,
            h,
            hits: vec![],
            s,
            trans: Transform::from_scale(s, s),
        }
    }
    pub fn hit(&mut self, bounds: Rect, action: Action) {
        self.hits.push(Hit { bounds, action });
    }
    pub fn clear(&mut self, c: u32) {
        self.pix.fill(color(c));
    }
    pub fn fill(&mut self, p: Option<Path>, c: u32) {
        if let Some(path) = p {
            self.pix
                .fill_path(&path, &paint(c), FillRule::Winding, self.trans, None);
        }
    }
    pub fn stroke(&mut self, p: Option<Path>, c: u32, weight: f32) {
        if let Some(path) = p {
            self.pix.stroke_path(
                &path,
                &paint(c),
                &Stroke {
                    width: weight,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                self.trans,
                None,
            );
        }
    }
    pub fn block(&mut self, r: Rect, c: u32) {
        if let Some(b) = tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h) {
            self.pix.fill_rect(b, &paint(c), self.trans, None);
        }
    }
    pub fn round(&mut self, r: Rect, radius: f32, c: u32) {
        self.fill(rounded(r, radius), c);
    }
    pub fn edge(&mut self, r: Rect, radius: f32, c: u32, weight: f32) {
        self.stroke(rounded(r, radius), c, weight);
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: u32) {
        self.fill(PathBuilder::from_circle(x, y, r), c);
    }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, c: u32, w: f32) {
        self.stroke(PathBuilder::from_circle(x, y, r), c, w);
    }
    pub fn line(&mut self, x: f32, y: f32, xx: f32, yy: f32, c: u32, w: f32) {
        self.poly(&[(x, y), (xx, yy)], c, w);
    }
    pub fn poly(&mut self, pts: &[(f32, f32)], c: u32, w: f32) {
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            p.line_to(x, y);
        }
        if w == 0. {
            p.close();
            self.fill(p.finish(), c);
        } else {
            self.stroke(p.finish(), c, w);
        }
    }
    pub fn arc(&mut self, center: (f32, f32), r: f32, range: (f32, f32), c: u32, w: f32) {
        let mut p = PathBuilder::new();
        for i in 0..=64 {
            let t = range.0 + (range.1 - range.0) * (i as f32 / 64.);
            let (x, y) = (center.0 + r * t.cos(), center.1 + r * t.sin());
            if i == 0 {
                p.move_to(x, y);
            } else {
                p.line_to(x, y);
            }
        }
        self.stroke(p.finish(), c, w);
    }
    pub fn gradient(&mut self, r: Rect, radius: f32, colors: &[(f32, u32)], horizontal: bool) {
        let Some(path) = rounded(r, radius) else {
            return;
        };
        let a = Point::from_xy(r.x, r.y);
        let b = if horizontal {
            Point::from_xy(r.x + r.w, r.y)
        } else {
            Point::from_xy(r.x, r.y + r.h)
        };
        let shader = LinearGradient::new(
            a,
            b,
            colors
                .iter()
                .map(|&(t, c)| GradientStop::new(t, color(c)))
                .collect(),
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        self.pix.fill_path(
            &path,
            &Paint {
                shader,
                ..Default::default()
            },
            FillRule::Winding,
            self.trans,
            None,
        );
    }
    pub fn portrait(&mut self, r: Rect, radius: f32, upright: bool) {
        let mut mask = Mask::new(self.pix.width(), self.pix.height()).unwrap();
        mask.fill_path(
            &rounded(r, radius).unwrap(),
            FillRule::Winding,
            true,
            self.trans,
        );
        let art = if upright { &UPRIGHT } else { &GRAND };
        art.with(|img| {
            let k = (r.w / img.width() as f32).max(r.h / img.height() as f32);
            let x = r.x + (r.w - img.width() as f32 * k) / 2.;
            let y = r.y + (r.h - img.height() as f32 * k) / 2.;
            self.pix.draw_pixmap(
                0,
                0,
                img.as_ref(),
                &PixmapPaint {
                    quality: FilterQuality::Bilinear,
                    ..Default::default()
                },
                Transform::from_row(k * self.s, 0., 0., k * self.s, x * self.s, y * self.s),
                Some(&mask),
            );
        });
    }
    fn write(&mut self, at: (f32, f32), s: &str, font: Font, size: f32, c: u32, spacing: f32) {
        let mut x = at.0;
        let pen = paint(c);
        let scale = self.s;
        let baseline = if font == Music {
            at.1
        } else {
            at.1 + size * 0.354
        };
        FONTS.with_borrow_mut(|f| {
            for ch in s.chars() {
                let g = f.glyph(font, ch);
                if let Some(p) = &g.path {
                    let k = scale * size * g.scale;
                    self.pix.fill_path(
                        p,
                        &pen,
                        FillRule::Winding,
                        Transform::from_row(k, 0., 0., -k, x * scale, baseline * scale),
                        None,
                    );
                }
                x += g.advance * size + spacing;
            }
        });
    }
    pub fn text(&mut self, x: f32, y: f32, s: &str, f: Font, size: f32, c: u32) {
        self.write((x, y), s, f, size, c, 0.);
    }
    pub fn label(&mut self, x: f32, y: f32, s: &str, c: u32) {
        self.write((x, y), s, Bold, 10.5, c, 1.35);
    }
    pub fn center(&mut self, x: f32, y: f32, s: &str, f: Font, size: f32, c: u32) {
        self.text(x - measure(s, f, size) * 0.5, y, s, f, size, c);
    }
    pub fn right(&mut self, x: f32, y: f32, s: &str, f: Font, size: f32, c: u32) {
        self.text(x - measure(s, f, size), y, s, f, size, c);
    }
    pub fn glyph(&mut self, x: f32, y: f32, id: u32, scale: f32, c: u32) {
        let mut buf = [0; 4];
        self.text(
            x,
            y,
            char::from_u32(id).unwrap().encode_utf8(&mut buf),
            Music,
            scale,
            c,
        );
    }
}
