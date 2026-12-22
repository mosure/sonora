use bevy::{
    asset::RenderAssetUsages,
    input::{
        keyboard::KeyboardInput,
        mouse::{MouseScrollUnit, MouseWheel},
    },
    input_focus::InputFocus,
    picking::hover::Hovered,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui_widgets::{Activate, ActivateOnPress, Button},
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon, WindowResolution, WindowTheme},
};
use piano::{
    control::{Action, Tab as AppTab},
    io::Backend,
    session::{ALL, KEYS, MODAL, NOTICE, Session},
    ui::{
        Layout,
        draw::{Hit, Rect as Bounds},
        keyboard::Keyboard,
    },
};
use piano_engine::{self as dsp, Event, patch::VOLUME};
use std::collections::HashMap;

fn main() {
    let session = Session::load();
    let backend = Backend::new(session.patch, session.buffer_frames);
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb_u8(17, 19, 23)))
        .insert_resource(session)
        .insert_non_send(backend)
        .init_resource::<Screen>()
        .init_resource::<Actions>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Sonora · Piano".into(),
                name: Some("org.sonora.piano".into()),
                resolution: WindowResolution::new(1440, 900),
                fit_canvas_to_parent: true,
                canvas: Some("#piano".into()),
                window_theme: Some(WindowTheme::Dark),
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera2d);
        })
        .add_observer(activated)
        .add_systems(
            Update,
            (advance, typing, pointers, paint, highlight).chain(),
        )
        .add_systems(Last, (save_on_exit, finish_taps));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Update, dropped.before(paint));
    app.run();
}

#[derive(Resource, Default)]
struct Actions(Vec<Action>);
#[derive(Component)]
struct CommandButton(Action);

fn activated(event: On<Activate>, buttons: Query<&CommandButton>, mut actions: ResMut<Actions>) {
    if let Ok(button) = buttons.get(event.entity) {
        actions.0.push(button.0);
    }
}

fn finish_taps(
    mut commands: Commands,
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    pressed: Query<Entity, (With<CommandButton>, With<bevy::ui::Pressed>)>,
) {
    // If a press and its release arrive in one frame, the release observer
    // can run before the deferred Pressed insertion. A stale marker would
    // otherwise swallow the next activation of the very same button.
    if !mouse.pressed(MouseButton::Left) && touches.iter().next().is_none() {
        for entity in &pressed {
            commands.entity(entity).remove::<bevy::ui::Pressed>();
        }
    }
}

fn advance(
    mut state: ResMut<Session>,
    mut backend: NonSendMut<Backend>,
    time: Res<Time<Real>>,
    mut actions: ResMut<Actions>,
    mut focus: ResMut<InputFocus>,
) {
    // Space is a real-time sustain pedal even after a button click.
    focus.clear();
    for a in actions.0.drain(..) {
        state.action(&mut backend, a);
    }
    state.update(&mut backend, time.delta_secs_f64());
}

#[cfg(not(target_arch = "wasm32"))]
fn dropped(
    mut files: MessageReader<bevy::window::FileDragAndDrop>,
    mut state: ResMut<Session>,
    mut io: NonSendMut<Backend>,
) {
    for f in files.read() {
        if let bevy::window::FileDragAndDrop::DroppedFile { path_buf, .. } = f {
            state.add_song(&mut io, piano::io::load_path(path_buf.clone()));
        }
    }
}

fn save_on_exit(mut state: ResMut<Session>, mut exit: MessageReader<AppExit>) {
    if exit.read().next().is_some() {
        state.save();
    }
}

struct Panel {
    images: Handle<Image>,
    entity: Entity,
    targets: Vec<(Hit, Entity)>,
    bounds: Bounds,
}
#[derive(Default, Resource)]
struct Screen {
    layout: Layout,
    panels: HashMap<u32, Panel>,
}
fn node(r: Bounds, scale: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(r.x * scale),
        top: px(r.y * scale),
        width: px(r.w * scale),
        height: px(r.h * scale),
        border_radius: BorderRadius::all(px(7.)),
        ..default()
    }
}

fn paint(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut screen: ResMut<Screen>,
    mut state: ResMut<Session>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    if window.width() < 80. || window.height() < 80. {
        return;
    }
    let layout = Layout::new(window.width(), window.height(), window.scale_factor());
    let resized = layout != screen.layout;
    if resized {
        screen.layout = layout;
        state.changed = ALL;
    }
    if state.changed == 0 {
        return;
    }
    layout.configure(&mut state);
    let panels = layout.panels(&state);
    screen.panels.retain(|key, panel| {
        if !resized && panels.iter().any(|(id, r)| id == key && *r == panel.bounds) {
            return true;
        }
        commands.entity(panel.entity).despawn();
        for (_, e) in &panel.targets {
            commands.entity(*e).despawn();
        }
        false
    });
    for (id, r) in panels {
        if id & state.changed == 0 && screen.panels.contains_key(&id) {
            continue;
        }
        let c = layout.paint(id, r, &state);
        let size = Extent3d {
            width: c.pix.width(),
            height: c.pix.height(),
            depth_or_array_layers: 1,
        };
        let pixels = if id == MODAL || id == NOTICE {
            c.pix.take_demultiplied()
        } else {
            c.pix.take()
        };
        let z = if id == MODAL {
            1000
        } else if id == NOTICE {
            2000
        } else if id == piano::session::SCOPE {
            2
        } else {
            0
        };
        let panel = if let Some(panel) = screen.panels.get_mut(&id) {
            if let Some(mut img) = images.get_mut(&panel.images) {
                img.data = Some(pixels);
            }
            panel
        } else {
            let handle = images.add(Image::new(
                size,
                TextureDimension::D2,
                pixels,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            ));
            let entity = commands
                .spawn((
                    ImageNode::new(handle.clone()),
                    node(r, layout.scale),
                    GlobalZIndex(z),
                    Pickable::IGNORE,
                ))
                .id();
            screen.panels.entry(id).or_insert(Panel {
                images: handle,
                entity,
                bounds: r,
                targets: vec![],
            })
        };
        let mut hits = c.hits;
        if state.dialog.is_some() && id != MODAL {
            hits.clear();
        }
        for h in &mut hits {
            h.bounds = h.bounds.shifted(r.x, r.y);
        }
        if hits.iter().copied().eq(panel.targets.iter().map(|p| p.0)) {
            continue;
        }
        for (_, e) in panel.targets.drain(..) {
            commands.entity(e).despawn();
        }
        for (i, h) in hits.into_iter().enumerate() {
            let entity = commands
                .spawn((
                    Button,
                    ActivateOnPress,
                    CommandButton(h.action),
                    node(h.bounds, layout.scale),
                    GlobalZIndex(z + 10 + (i as i32).min(800)),
                    BackgroundColor(Color::NONE),
                    Hovered::default(),
                ))
                .id();
            panel.targets.push((h, entity));
        }
    }
    state.changed = 0;
}

fn highlight(
    mut buttons: Query<(&CommandButton, &Hovered, &mut BackgroundColor), Changed<Hovered>>,
) {
    for (button, hover, mut bg) in &mut buttons {
        bg.0 = match (button.0, hover.0) {
            (_, false) | (Action::Close, true) => Color::NONE,
            (Action::Seek(_), true) => Color::srgba_u8(238, 140, 80, 25),
            _ => Color::srgba_u8(255, 255, 255, 17),
        };
    }
}

fn key_pitch(code: KeyCode) -> Option<u8> {
    use KeyCode::*;
    let right = [
        KeyA, KeyW, KeyS, KeyE, KeyD, KeyF, KeyT, KeyG, KeyY, KeyH, KeyU, KeyJ, KeyK, KeyO, KeyL,
        KeyP, Semicolon, Quote,
    ];
    if let Some(i) = right.iter().position(|k| *k == code) {
        return Some(if i == 17 { 77 } else { 60 + i as u8 });
    }
    let lower = [
        KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM, Comma, Period, Slash,
    ];
    let bass = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7];
    let steps = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16];
    lower
        .iter()
        .position(|k| *k == code)
        .map(|i| 48 + steps[i])
        .or_else(|| bass.iter().position(|k| *k == code).map(|i| 36 + steps[i]))
}

fn typing(
    mut events: MessageReader<KeyboardInput>,
    mut pressed: Local<HashMap<KeyCode, u8>>,
    mut state: ResMut<Session>,
    mut io: NonSendMut<Backend>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut space: Local<bool>,
) {
    use KeyCode::*;
    if !window.focused {
        for (_, note) in pressed.drain() {
            state.perform(&io, Event::note(note, 0));
        }
        if *space {
            state.perform(&io, Event::new(dsp::PEDAL, 0, 0.));
            *space = false;
        }
        events.clear();
        return;
    }
    for event in events.read() {
        let code = event.key_code;
        if event.repeat {
            continue;
        }
        if !event.state.is_pressed() {
            if let Some(note) = pressed.remove(&code) {
                state.perform(&io, Event::note(note, 0));
            }
            if code == Space && *space {
                state.perform(&io, Event::new(dsp::PEDAL, 0, 0.));
                *space = false;
            }
            continue;
        }
        if keys.any_pressed([
            ControlLeft,
            ControlRight,
            SuperLeft,
            SuperRight,
            AltLeft,
            AltRight,
        ]) {
            continue;
        }
        if code == Escape {
            let action = if state.dialog.is_some() {
                Action::Close
            } else if state.learn.is_some() {
                Action::Learn(state.learn.unwrap())
            } else {
                Action::Panic
            };
            state.action(&mut io, action);
            continue;
        }
        if code == F1 {
            state.action(&mut io, Action::Guide);
            continue;
        }
        if state.dialog.is_some() {
            continue;
        }
        if let Some(base) = key_pitch(code) {
            let key = (base as i16 + state.octave as i16 * 12).clamp(21, 108) as u8;
            let velocity = if keys.any_pressed([ShiftLeft, ShiftRight]) {
                113
            } else {
                82
            };
            pressed.insert(code, key);
            state.perform(&io, Event::note(key, velocity));
            continue;
        }
        let action = match code {
            Space => {
                *space = true;
                state.perform(&io, Event::new(dsp::PEDAL, 0, 1.));
                continue;
            }
            BracketLeft => Action::Octave(-1),
            BracketRight => Action::Octave(1),
            Backslash => Action::Metro,
            Enter if state.tab == AppTab::Practice => Action::Listen,
            ArrowLeft | ArrowRight => {
                let dir = if code == ArrowLeft { -1 } else { 1 };
                if state.tab == AppTab::Library {
                    Action::LibraryPage(dir)
                } else {
                    Action::Page(dir)
                }
            }
            ArrowUp => Action::Tempo(1),
            ArrowDown => Action::Tempo(-1),
            Home => Action::Reset,
            _ => continue,
        };
        state.action(&mut io, action);
    }
}

enum Drag {
    Note(Option<u8>),
    Param {
        id: usize,
        at: Vec2,
        value: f32,
        bounds: Bounds,
    },
}
#[derive(Default)]
struct Pointers {
    drags: HashMap<u64, Drag>,
    click: Option<(usize, f64)>,
    cursor: Option<SystemCursorIcon>,
}
fn target(screen: &Screen, p: Vec2) -> Option<Hit> {
    screen
        .panels
        .values()
        .flat_map(|panel| panel.targets.iter().rev())
        .find(|(hit, _)| hit.bounds.contains(p.x, p.y))
        .map(|(h, _)| *h)
}
fn pointed_note(screen: &Screen, s: &Session, p: Vec2) -> Option<(u8, u8)> {
    if s.dialog.is_some() || !screen.panels.contains_key(&KEYS) {
        return None;
    }
    let r = screen.panels[&KEYS].bounds;
    Keyboard::new(s, r.w, r.h).hit(p.x - r.x, p.y - r.y)
}

#[derive(bevy::ecs::system::SystemParam)]
struct PointerInput<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    wheel: MessageReader<'w, 's, MouseWheel>,
    touches: Res<'w, Touches>,
}

fn pointers(
    mut commands: Commands,
    mut state: ResMut<Session>,
    io: NonSend<Backend>,
    screen: Res<Screen>,
    window: Single<(Entity, &Window), With<PrimaryWindow>>,
    input: PointerInput,
    mut ptr: Local<Pointers>,
) {
    let PointerInput {
        mouse,
        mut wheel,
        touches,
    } = input;
    let (entity, window) = *window;
    let scale = screen.layout.scale.max(0.01);
    let mouse_pos = window.cursor_position().map(|v| v / scale);
    let over = mouse_pos.and_then(|p| target(&screen, p));
    let hint = match over.map(|h| h.action) {
        Some(Action::Param(i) | Action::Learn(i)) if state.tab == AppTab::Studio && i < VOLUME => {
            Some(i)
        }
        _ => None,
    };
    if hint != state.hint {
        state.hint = hint;
        state.changed |= piano::session::MAIN;
    }
    let cursor = match over.map(|h| h.action) {
        Some(Action::Param(VOLUME)) => SystemCursorIcon::EwResize,
        Some(Action::Param(_)) => SystemCursorIcon::NsResize,
        Some(_) => SystemCursorIcon::Pointer,
        _ if mouse_pos
            .and_then(|p| pointed_note(&screen, &state, p))
            .is_some() =>
        {
            SystemCursorIcon::Pointer
        }
        _ => SystemCursorIcon::Default,
    };
    if ptr.cursor != Some(cursor) {
        commands.entity(entity).insert(CursorIcon::System(cursor));
        ptr.cursor = Some(cursor);
    }
    for motion in wheel.read() {
        if let Some(Hit {
            action: Action::Param(i),
            ..
        }) = over
        {
            let factor = if motion.unit == MouseScrollUnit::Line {
                0.025
            } else {
                0.001
            };
            let value = state.patch.0[i] + motion.y * factor;
            state.set_param(&io, i, value);
        }
    }
    let mut fingers = Vec::with_capacity(4);
    for t in touches.iter() {
        fingers.push((t.id(), t.position() / scale, touches.just_pressed(t.id())));
    }
    for t in touches
        .iter_just_pressed()
        .filter(|t| touches.get_pressed(t.id()).is_none())
    {
        fingers.push((t.id(), t.position() / scale, true));
    }
    if (mouse.pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Left))
        && let Some(p) = mouse_pos
        && fingers.is_empty()
    {
        fingers.push((u64::MAX, p, mouse.just_pressed(MouseButton::Left)));
    }
    ptr.drags.retain(|id, d| {
        if fingers.iter().any(|f| f.0 == *id) && window.focused {
            return true;
        }
        if let Drag::Note(Some(k)) = d {
            state.perform(&io, Event::note(*k, 0));
        }
        false
    });
    for (finger, p, down) in fingers {
        if down {
            if let Some(Hit {
                action: Action::Param(id),
                bounds,
            }) = target(&screen, p)
            {
                if ptr
                    .click
                    .is_some_and(|(i, t)| i == id && state.elapsed - t < 0.30)
                    && id != VOLUME
                {
                    let v = dsp::PRESETS[state.preset].patch.0[id];
                    state.set_param(&io, id, v);
                }
                ptr.click = Some((id, state.elapsed));
                ptr.drags.insert(
                    finger,
                    Drag::Param {
                        id,
                        at: p,
                        value: state.patch.0[id],
                        bounds,
                    },
                );
            } else if pointed_note(&screen, &state, p).is_some() {
                ptr.drags.insert(finger, Drag::Note(None));
            }
        }
        match ptr.drags.get_mut(&finger) {
            Some(Drag::Param {
                id,
                at,
                value,
                bounds,
            }) => {
                let v = if *id == VOLUME {
                    (p.x - bounds.x) / bounds.w
                } else {
                    *value + (at.y - p.y + (p.x - at.x) * 0.32) / 140.
                };
                if (v - state.patch.0[*id]).abs() > 0.0001 {
                    state.set_param(&io, *id, v);
                }
            }
            Some(Drag::Note(previous)) => {
                let note = pointed_note(&screen, &state, p);
                let key = note.map(|n| n.0);
                if *previous != key {
                    if let Some(k) = previous.take() {
                        state.perform(&io, Event::note(k, 0));
                    }
                    if let Some((k, v)) = note {
                        state.perform(&io, Event::note(k, v));
                    }
                    *previous = key;
                }
            }
            _ => {}
        }
    }
}
