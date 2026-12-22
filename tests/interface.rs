use piano::{
    control::{Action, Tab},
    music::practice::{Hands, Practice},
    session::{Dialog, MODAL, Session},
    ui::{Layout, keyboard::Keyboard},
};

#[test]
fn black_keys_take_priority_and_every_key_has_a_playable_region() {
    let mut s = Session::default();
    for (width, full, octave, count) in [
        (1360., false, 0, 61),
        (1360., true, 0, 88),
        (508., false, 0, 49),
        (508., false, -2, 49),
        (508., true, 2, 49),
    ] {
        s.full = full;
        s.octave = octave;
        let keyboard = Keyboard::new(&s, width, 190.);
        assert_eq!(keyboard.last - keyboard.first + 1, count);
        assert!(keyboard.first >= 21 && keyboard.last <= 108);
        assert!(keyboard.hit(200., 12.).is_none());
        assert!(keyboard.hit(-0.5, 100.).is_none());
        for sharp in [true, false] {
            for (key, r) in keyboard.keys(sharp) {
                let strike = |depth: f32| keyboard.hit(r.mid().0, r.y + depth * r.h).unwrap();
                let shallow = strike(if sharp { 0.15 } else { 0.66 });
                let deep = strike(0.98);
                assert_eq!((shallow.0, deep.0), (key, key));
                assert!(shallow.1 < deep.1);
            }
        }
    }
}

#[test]
fn controls_are_reachable_on_mobile_laptop_and_high_dpi() {
    let mut s = Session::default();
    for (width, height, dpi) in [
        (390., 844., 2.),
        (768., 1024., 1.),
        (1280., 720., 1.),
        (1440., 900., 1.25),
        (1920., 1080., 2.),
    ] {
        let layout = Layout::new(width, height, dpi);
        layout.configure(&mut s);
        for (tab, dialog) in [
            (Tab::Practice, None),
            (Tab::Library, None),
            (Tab::Studio, None),
            (Tab::Practice, Some(Dialog::Settings)),
            (Tab::Practice, Some(Dialog::Presets)),
            (Tab::Practice, Some(Dialog::Guide)),
            (Tab::Practice, Some(Dialog::Sections)),
        ] {
            s.tab = tab;
            s.dialog = dialog;
            let mut controls = vec![];
            for (id, r) in layout.panels(&s) {
                assert!(r.w > 0. && r.h > 0. && r.x >= 0. && r.y >= 0.);
                assert!(r.x + r.w <= layout.width + 1. && r.y + r.h <= layout.height + 1.);
                if dialog.is_some() && id != MODAL {
                    continue;
                }
                let panel = layout.paint(id, r, &s);
                for hit in panel.hits {
                    let b = hit.bounds;
                    assert!(
                        b.w > 0. && b.h > 0. && r.contains(b.mid().0 + r.x, b.mid().1 + r.y),
                        "{width}x{height} {tab:?} {hit:?} out of bounds on {r:?}"
                    );
                    controls.push(hit.action);
                }
            }
            if dialog.is_some() {
                assert!(controls.contains(&Action::Close));
            } else {
                match tab {
                    Tab::Practice => {
                        for a in [
                            Action::Listen,
                            Action::Metro,
                            Action::Timed,
                            Action::Hands,
                            Action::Sections,
                        ] {
                            assert!(controls.contains(&a), "{a:?} missing at {width}x{height}");
                        }
                    }
                    Tab::Studio => assert!(controls.contains(&Action::Learn(0))),
                    Tab::Library => {
                        for a in [
                            Action::Import,
                            Action::Songbook,
                            Action::Preview(8),
                            Action::Choose(8),
                        ] {
                            assert!(controls.contains(&a));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn changing_layout_preserves_targets_and_pages_through_every_piece() {
    let mut s = Session::default();
    for i in 0..s.library.len() {
        s.selected = i;
        s.player = Practice::new(s.song(), Hands::Both);
        let keyboard = Keyboard::new(&s, 508., 190.);
        for note in &s.song().notes {
            assert!(
                (keyboard.first..=keyboard.last).contains(&note.key),
                "{} missing {}",
                s.song().title,
                note.key
            );
        }
        for (key, bounds) in keyboard.keys(true).chain(keyboard.keys(false)) {
            let (x, y) = bounds.mid();
            assert!(x > 0. && x < 508.);
            assert_eq!(
                keyboard
                    .hit(
                        x,
                        if matches!(key % 12, 1 | 3 | 6 | 8 | 10) {
                            y
                        } else {
                            bounds.y + bounds.h * 0.8
                        }
                    )
                    .unwrap()
                    .0,
                key
            );
        }
        let count = s.player.goals.len();
        for n in 0..count {
            let target = s.player.target().to_owned();
            assert!(!target.is_empty());
            for (w, h) in [(1440., 900.), (390., 844.)] {
                Layout::new(w, h, 1.).configure(&mut s);
                assert_eq!(target, s.player.target());
                let bar = s.player.goals[n].tick / s.song().bar();
                assert_eq!(s.player.page(s.page), bar / s.page.size());
                assert!(s.player.page(s.page) < s.player.pages(s.page));
            }
            for key in target {
                s.player.strike(key);
            }
        }
        assert!(s.player.finished());
        assert_eq!(s.player.accuracy(), Some(100));
    }
}
