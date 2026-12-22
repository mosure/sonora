//! Small stroke icons in a shared 24-unit design grid.
use super::draw::*;
use crate::control::Action;

#[derive(Clone, Copy)]
pub enum Icon {
    Practice,
    Books,
    Sliders,
    Volume,
    Muted,
    Settings,
    Left,
    Right,
    Down,
    Up,
    Piano,
    Pedal,
    Close,
    Play,
    Pause,
    Back,
    Repeat,
    Metro,
    Hand,
    Minus,
    Plus,
    Check,
    Upload,
    Refresh,
    Help,
    Clock,
    Arrow,
    Audio,
    Reset,
    Midi,
    Spark,
    Target,
}

impl Canvas {
    pub fn icon(&mut self, icon: Icon, x: f32, y: f32, size: f32, c: u32) {
        let k = size / 24.;
        let (a, b) = (x - size / 2., y - size / 2.);
        let w = k * 1.85;
        let line = |can: &mut Canvas, pts: &[(f32, f32)]| {
            let coords: Vec<_> = pts.iter().map(|(x, y)| (a + x * k, b + y * k)).collect();
            can.poly(&coords, c, w);
        };
        let circle = |can: &mut Canvas, ox: f32, oy: f32, r: f32| {
            can.ring(a + ox * k, b + oy * k, r * k, c, w)
        };
        let dot =
            |can: &mut Canvas, ox: f32, oy: f32, r: f32| can.dot(a + ox * k, b + oy * k, r * k, c);
        use Icon::*;
        match icon {
            Practice => {
                line(self, &[(8., 17.), (8., 5.), (20., 2.5), (20., 15.)]);
                line(self, &[(8., 9.), (20., 6.5)]);
                dot(self, 5.3, 17.8, 3.5);
                dot(self, 17.3, 15.8, 3.5);
            }
            Books => {
                for x in [3., 7., 12.] {
                    line(self, &[(x, 4.), (x, 20.)]);
                }
                line(self, &[(16., 4.), (21., 19.)]);
            }
            Sliders => {
                for (x, h) in [(4., 7.), (12., 15.), (20., 9.5)] {
                    line(self, &[(x, 3.), (x, h - 2.5)]);
                    line(self, &[(x, h + 2.5), (x, 21.)]);
                    circle(self, x, h, 2.35);
                }
            }
            Volume | Muted => {
                line(
                    self,
                    &[
                        (2., 9.),
                        (6., 9.),
                        (11., 5.),
                        (11., 19.),
                        (6., 15.),
                        (2., 15.),
                        (2., 9.),
                    ],
                );
                if matches!(icon, Volume) {
                    self.arc((a + 11. * k, y), 5.2 * k, (-0.86, 0.86), c, w);
                    self.arc((a + 11. * k, y), 9.7 * k, (-0.80, 0.80), c, w);
                } else {
                    line(self, &[(16., 9.), (22., 15.)]);
                    line(self, &[(16., 15.), (22., 9.)]);
                }
            }
            Settings => {
                let mut pts = vec![];
                for n in 0..8 {
                    for (i, r) in [
                        (-0.5, 8.),
                        (-0.32, 8.),
                        (-0.19, 10.25),
                        (0.19, 10.25),
                        (0.32, 8.),
                    ] {
                        let t = (n as f32 + i) * std::f32::consts::FRAC_PI_4;
                        pts.push((12. + r * t.cos(), 12. + r * t.sin()));
                    }
                }
                pts.push(pts[0]);
                line(self, &pts);
                circle(self, 12., 12., 3.25);
            }
            Left => line(self, &[(15., 5.), (8., 12.), (15., 19.)]),
            Right => line(self, &[(9., 5.), (16., 12.), (9., 19.)]),
            Down => line(self, &[(5., 9.), (12., 16.), (19., 9.)]),
            Up => line(self, &[(5., 15.), (12., 8.), (19., 15.)]),
            Close => {
                line(self, &[(5., 5.), (19., 19.)]);
                line(self, &[(19., 5.), (5., 19.)]);
            }
            Play => self.poly(
                &[
                    (x - 5.5 * k, y - 8.5 * k),
                    (x + 8.5 * k, y),
                    (x - 5.5 * k, y + 8.5 * k),
                ],
                c,
                0.,
            ),
            Pause => {
                for x in [6., 14.] {
                    self.round(rect(a + x * k, b + 4. * k, 4. * k, 16. * k), k, c);
                }
            }
            Back => {
                self.poly(
                    &[
                        (a + 19. * k, b + 4. * k),
                        (a + 7. * k, y),
                        (a + 19. * k, b + 20. * k),
                    ],
                    c,
                    0.,
                );
                self.line(a + 5. * k, b + 5. * k, a + 5. * k, b + 19. * k, c, 2.75 * k);
            }
            Repeat => {
                line(self, &[(3., 12.), (3., 8.), (5., 6.), (20., 6.), (16., 2.)]);
                line(self, &[(16., 10.), (20., 6.)]);
                line(
                    self,
                    &[(21., 12.), (21., 16.), (19., 18.), (4., 18.), (8., 22.)],
                );
                line(self, &[(8., 14.), (4., 18.)]);
            }
            Metro => {
                line(self, &[(3., 21.), (8.5, 3.), (13.5, 3.), (15., 8.)]);
                line(self, &[(17., 14.), (19., 21.), (3., 21.)]);
                line(self, &[(9., 17.), (21., 4.)]);
                line(self, &[(15., 7.), (18., 10.)]);
                line(self, &[(4.5, 16.5), (17., 16.5)]);
            }
            Hand => {
                line(
                    self,
                    &[
                        (5.5, 13.),
                        (5.5, 5.),
                        (7., 4.),
                        (9., 5.),
                        (9., 11.),
                        (9., 3.),
                        (11., 2.),
                        (12.5, 3.),
                        (12.5, 11.),
                        (12.5, 4.),
                        (14., 3.),
                        (16., 4.),
                        (16., 12.),
                        (16., 7.),
                        (18., 6.),
                        (19.5, 7.),
                        (19.5, 16.),
                        (18., 20.),
                        (14., 22.),
                        (9., 22.),
                        (6., 20.),
                        (1.5, 13.),
                        (3., 11.),
                        (6., 14.),
                    ],
                );
            }
            Plus | Minus => {
                line(self, &[(5., 12.), (19., 12.)]);
                if matches!(icon, Plus) {
                    line(self, &[(12., 5.), (12., 19.)]);
                }
            }
            Check => line(self, &[(4., 12.), (10., 18.), (20., 6.)]),
            Upload => {
                line(self, &[(3., 15.), (3., 20.), (21., 20.), (21., 15.)]);
                line(self, &[(12., 15.), (12., 3.)]);
                line(self, &[(7., 8.), (12., 3.), (17., 8.)]);
            }
            Piano => {
                self.edge(rect(a + 2. * k, b + 5. * k, 20. * k, 14. * k), 2. * k, c, w);
                for xx in [7., 12., 17.] {
                    line(self, &[(xx, 6.), (xx, 18.)]);
                    self.block(rect(a + (xx - 1.35) * k, b + 5. * k, 2.7 * k, 8. * k), c);
                }
            }
            Pedal => line(
                self,
                &[
                    (2., 17.),
                    (3., 12.),
                    (14., 7.),
                    (19., 7.),
                    (22., 12.),
                    (22., 17.),
                    (2., 17.),
                    (3., 13.),
                    (21., 13.),
                ],
            ),
            Refresh | Reset => {
                self.arc((x, y), 8.5 * k, (-2.7, 2.69), c, w);
                line(self, &[(4., 3.), (4., 9.), (10., 9.)]);
                if matches!(icon, Refresh) {
                    line(self, &[(20., 21.), (20., 15.), (14., 15.)]);
                }
            }
            Help => {
                circle(self, 12., 12., 9.5);
                self.center(x, y, "?", Bold, size * 0.60, c);
            }
            Clock => {
                circle(self, 12., 12., 9.5);
                line(self, &[(12., 6.), (12., 12.), (16., 14.)]);
            }
            Arrow => {
                line(self, &[(4., 12.), (20., 12.)]);
                line(self, &[(13., 5.), (20., 12.), (13., 19.)]);
            }
            Audio => {
                for (dx, h) in [(3., 2.), (7.5, 6.), (12., 10.), (16.5, 5.), (21., 2.)] {
                    line(self, &[(dx, 12. - h), (dx, 12. + h)]);
                }
            }
            Midi => {
                circle(self, 12., 12., 9.5);
                for i in 0..5 {
                    let t = std::f32::consts::FRAC_PI_4 * i as f32;
                    self.dot(x + 5.6 * k * t.cos(), y - 5.6 * k * t.sin(), 1.25 * k, c);
                }
                line(self, &[(12., 21.), (12., 18.)]);
            }
            Spark => line(
                self,
                &[
                    (12., 2.),
                    (14.5, 9.5),
                    (22., 12.),
                    (14.5, 14.5),
                    (12., 22.),
                    (9.5, 14.5),
                    (2., 12.),
                    (9.5, 9.5),
                    (12., 2.),
                ],
            ),
            Target => {
                circle(self, 12., 12., 9.5);
                circle(self, 12., 12., 5.5);
                dot(self, 12., 12., 1.6);
            }
        }
    }

    pub fn icon_button(&mut self, at: (f32, f32), icon: Icon, size: f32, c: u32, action: Action) {
        self.icon(icon, at.0, at.1, size, c);
        self.hit(rect(at.0 - 16., at.1 - 16., 32., 32.), action);
    }
    pub fn button(
        &mut self,
        r: Rect,
        title: &str,
        icon: Option<Icon>,
        active: bool,
        action: Action,
    ) {
        let (x, y) = r.mid();
        let c = if active { DARK } else { TEXT };
        self.round(r, 9., if active { ACCENT } else { 0x30343b });
        let mut width = measure(title, Medium, 14.);
        if let Some(icon) = icon {
            width += 24.;
            self.icon(icon, x - width / 2. + 8., y, 17., c);
            self.center(x + 12., y, title, Medium, 14., c);
        } else {
            self.center(x, y, title, Medium, 14., c);
        }
        self.hit(r, action);
    }
}
