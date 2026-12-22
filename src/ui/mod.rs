pub mod draw;
pub mod icons;
pub mod keyboard;
pub mod rack;
pub mod score;
// Panels are separate Bevy UI images. Invalidating the oscilloscope does
// not repaint or upload the score, keyboard or instrument portrait.
use crate::{control::Tab, music::practice::Page, session::*};
use draw::{Canvas, Rect, rect};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub density: f32,
    pub pad: f32,
    pixel_scale: f32,
    pub header: Rect,
    pub body: Rect,
    pub keyboard: Rect,
    pub paper: Rect,
    pub rack: Rect,
    pub console: Rect,
    pub wave: Rect,
    pub mobile: bool,
}
impl Layout {
    pub fn new(w: f32, h: f32, dpi: f32) -> Self {
        let mobile = w / h < 1.28 || w < 760.;
        let scale = if mobile {
            (w / 540.).min(h / 820.).min(1.26)
        } else {
            (w / 1270.).min(h / 820.).min(1.65)
        }
        .max(0.08);
        let width = (w / scale).round();
        let height = (h / scale).round();
        let pad = if mobile {
            16.
        } else {
            (width * 0.027).clamp(24., 70.)
        };
        let gap = if mobile { 14. } else { 22. };
        let side = (width * 0.25).clamp(305., 440.);
        let header = rect(0., 0., width, if mobile { 66. } else { 75. });
        let kh = (height * 0.215).clamp(157., 224.);
        let keyboard = rect(pad, height - kh - gap, width - 2. * pad, kh);
        let top = header.h + gap;
        let body = rect(pad, top, keyboard.w, keyboard.y - top - 12.);
        let left_w = if mobile { body.w } else { body.w - side - gap };
        let paper = rect(pad, top, left_w, body.h - 86.);
        let console = rect(pad, top + paper.h + 14., left_w, 72.);
        let rack = rect(pad + left_w + gap, top, side, body.h);
        let wave = rack::wave_bounds(side, body.h).shifted(rack.x, rack.y);
        let pixel_scale = scale * dpi;
        let density = pixel_scale
            .clamp(0.5, 2.5)
            .min(4096. / width)
            .min(4096. / height);
        Self {
            width,
            height,
            scale,
            density,
            pad,
            header,
            body,
            keyboard,
            paper,
            rack,
            console,
            wave,
            mobile,
            pixel_scale,
        }
    }
    pub fn configure(&self, s: &mut Session) {
        let systems = if self.paper.h > 690. {
            3
        } else if self.paper.h < 393. {
            1
        } else {
            2
        };
        let bars = (((self.paper.w - 108.) / (22. * s.player.columns as f32)) as u32).clamp(1, 4);
        s.page = Page { systems, bars };
        let per_page = if !self.mobile {
            8
        } else if self.height < 945. {
            4
        } else {
            6
        };
        let cards = s.filtered();
        if per_page != s.per_page {
            s.library_page = s.focused_card(&cards).unwrap_or(0) / per_page;
            s.per_page = per_page;
        }
        s.library_page = s
            .library_page
            .min(cards.len().div_ceil(per_page).saturating_sub(1));
    }
    pub fn panels(&self, s: &Session) -> Vec<(u32, Rect)> {
        let mut panels = vec![(HEADER, self.header)];
        if s.tab == Tab::Practice {
            panels.push((SHEET, self.paper));
            panels.push((TRANSPORT, self.console));
            if !self.mobile {
                panels.push((RACK, self.rack));
                panels.push((SCOPE, self.wave));
            }
        } else {
            let mut area = if s.tab == Tab::Library || self.mobile {
                rect(
                    self.pad,
                    self.body.y,
                    self.body.w,
                    self.height - self.body.y - self.pad.min(24.),
                )
            } else {
                self.body
            };
            if s.tab == Tab::Studio && self.mobile && area.h >= 830. {
                let wh = (area.h * 0.15).clamp(128., 202.);
                area.h -= wh + 14.;
                panels.push((SCOPE, rect(area.x, area.y + area.h + 14., area.w, wh)));
            }
            panels.push((MAIN, area));
        }
        if s.tab == Tab::Practice || (!self.mobile && s.tab == Tab::Studio) {
            panels.push((KEYS, self.keyboard));
        }
        if s.dialog.is_some() {
            panels.push((MODAL, rect(0., 0., self.width, self.height)));
        }
        if !s.toast.is_empty() {
            let w = self.body.w.min(520.);
            panels.push((
                NOTICE,
                rect((self.width - w) / 2., self.height - 80., w, 52.),
            ));
        }
        // Align absolute edges in physical pixels. Rounding just the width
        // can rescale a panel by one pixel and blur every staff line in it.
        let snap = |v: f32| (v * self.pixel_scale).round() / self.pixel_scale;
        for (_, r) in &mut panels {
            let (x, y) = (snap(r.x), snap(r.y));
            *r = rect(x, y, snap(r.x + r.w) - x, snap(r.y + r.h) - y);
        }
        panels
    }
    pub fn paint(&self, id: u32, r: Rect, s: &Session) -> Canvas {
        let mut c = Canvas::new(r.w, r.h, self.density);
        match id {
            MAIN if s.tab == Tab::Library => views::library(&mut c, s, self.mobile),
            MAIN => views::studio(&mut c, s, self.mobile),
            HEADER => keyboard::header(&mut c, s, self.pad),
            SHEET => score::sheet(&mut c, s),
            KEYS => keyboard::keyboard(&mut c, s),
            RACK => rack::rack(&mut c, s),
            SCOPE => rack::waveform(&mut c, s),
            TRANSPORT => rack::transport(&mut c, s),
            MODAL => views::modal(&mut c, s, s.dialog.unwrap()),
            NOTICE => {
                c.round(rect(1., 1., r.w - 2., r.h - 2.), 12., 0x292c34);
                c.edge(rect(1., 1., r.w - 2., r.h - 2.), 12., 0x464a52, 1.);
                c.center(
                    r.w / 2.,
                    r.h / 2.,
                    &draw::shorten(&s.toast, draw::Medium, 14., r.w - 24.),
                    draw::Medium,
                    14.,
                    draw::TEXT,
                );
            }
            _ => {}
        }
        c
    }
}
pub mod views;
