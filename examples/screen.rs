//! Render the actual UI surfaces without creating a window.
use piano::{
    control::Tab,
    music::practice::*,
    session::{Dialog, Session},
    ui::{Layout, draw},
};
use tiny_skia::*;
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let w = args[0].parse::<u32>().unwrap();
    let h = args[1].parse::<u32>().unwrap();
    let mut state = Session::default();
    if let Some(Ok(id)) = args.get(4).map(|s| s.parse::<usize>()) {
        state.selected = id;
        state.player = Practice::new(state.song(), Hands::Both);
        state.bpm = state.song().bpm;
        if let Some(Ok(bar)) = args.get(5).map(|s| s.parse::<u32>()) {
            state
                .player
                .seek(bar.saturating_sub(1) * state.song().bar());
        }
    }
    match args.get(3).map(String::as_str) {
        Some("studio") => state.tab = Tab::Studio,
        Some("library") => state.tab = Tab::Library,
        Some("settings") => state.dialog = Some(Dialog::Settings),
        Some("guide") => state.dialog = Some(Dialog::Guide),
        Some("sections") => state.dialog = Some(Dialog::Sections),
        Some("presets") => state.dialog = Some(Dialog::Presets),
        Some("wrong") => {
            for _ in 0..11 {
                for k in state.player.target().to_vec() {
                    state.player.strike(k);
                }
            }
            state.player.strike(61);
            state.keys[61] = 90;
        }
        _ => {}
    }
    let layout = Layout::new(w as f32, h as f32, 1.);
    layout.configure(&mut state);
    let mut pix = Pixmap::new(w, h).unwrap();
    pix.fill(draw::color(draw::BG));
    for (id, r) in layout.panels(&state) {
        let c = layout.paint(id, r, &state);
        let k = layout.scale / layout.density;
        let tr = Transform::from_row(k, 0., 0., k, r.x * layout.scale, r.y * layout.scale);
        pix.draw_pixmap(
            0,
            0,
            c.pix.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            tr,
            None,
        );
    }
    pix.save_png(&args[2]).unwrap();
}
