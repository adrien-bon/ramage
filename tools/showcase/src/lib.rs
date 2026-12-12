//! Scripted capture of the examples, used to record the README's GIFs.
//!
//! Each example adds [`ShowcasePlugin`], which does nothing unless the `SHOWCASE` environment
//! variable points to a timeline file. When it does, the app runs with a fixed time step,
//! replays the timeline (pointer moves and clicks, key presses, file edits, captions) and
//! saves every recorded frame as a PNG file, then exits. `tools/showcase/record.sh` runs an
//! example this way and encodes the frames as a GIF.
//!
//! Timeline format: one event per line, `<seconds> <action> [args...]`, `#` starts a comment.
//! Events are sorted by time. See `tools/showcase/README.md` for the list of actions.

use std::{path::PathBuf, time::Duration};

use bevy::{
    input::InputSystems,
    picking::input::PointerInputSettings,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
    window::PrimaryWindow,
};
use ramage_bevy::prelude::*;

mod pointer;

use pointer::{Button, Pointer, Target};

/// Frame rate of the capture: one frame of the app is one captured frame.
/// `make_gif.sh` keeps a subset of them for the GIF's frame rate.
const FPS: f64 = 30.;
/// Number of frames to wait after `end` so pending screenshots are written.
const EXIT_DELAY_FRAMES: u32 = 20;
/// How long the badge of a pressed key stays on screen, in seconds.
const KEY_BADGE_SECONDS: f64 = 0.8;

/// Replays the timeline named by the `SHOWCASE` environment variable and records the frames.
/// Without that variable, it does nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShowcasePlugin;

impl Plugin for ShowcasePlugin {
    fn build(&self, app: &mut App) {
        let Some(timeline) = Timeline::from_env() else {
            return;
        };
        // The first `window` size is given to the window before the system creates it: some
        // window managers ignore a later resize.
        let first_size = timeline.events.iter().find_map(|(_, action)| match action {
            Action::Window(w, h) => Some((*w, *h)),
            _ => None,
        });
        if let Some((w, h)) = first_size {
            let world = app.world_mut();
            let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
            for mut window in windows.iter_mut(world) {
                resize(&mut window, w, h);
            }
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / FPS,
        )))
        // The real mouse must not move the pointer the timeline drives.
        .insert_resource(PointerInputSettings {
            is_mouse_enabled: false,
            ..default()
        })
        .insert_resource(timeline)
        .init_resource::<Pointer>()
        .add_systems(Startup, (spawn_overlay, pointer::spawn_cursor))
        .add_systems(PreUpdate, run_timeline.after(InputSystems))
        .add_systems(
            Update,
            (
                fit_scale_factor,
                pointer::drive_pointer,
                pointer::show_cursor,
                hide_key_badge,
            )
                .chain(),
        )
        .add_systems(Last, capture);
    }
}

/// Is a showcase capture running?
#[must_use]
pub fn is_active() -> bool {
    std::env::var_os("SHOWCASE").is_some()
}

#[derive(Clone, Debug)]
enum Action {
    Window(f32, f32),
    Record,
    Press(KeyCode),
    Release(KeyCode),
    Tap(KeyCode),
    Copy(String, String),
    Caption(String),
    CaptionAt(CaptionPosition, f32),
    Move(f32, Target),
    Click(Button),
    End,
}

#[derive(Clone, Copy, Debug)]
enum CaptionPosition {
    Top,
    Bottom,
}

#[derive(Resource)]
struct Timeline {
    events: Vec<(f64, Action)>,
    next: usize,
    frame: u32,
    recorded: u32,
    recording: bool,
    /// Keys to release on the next frame (`tap`).
    tapped: Vec<KeyCode>,
    /// Until when the key badge is shown.
    badge_until: f64,
    /// Width requested by the `window` action. The window manager may not honor the
    /// requested size (on WSL, windows shrink by the host scale): the window's scale factor is
    /// then set so its logical size is the requested one, and the frames look the same, only
    /// smaller or larger.
    reference_width: Option<f32>,
    end_frame: Option<u32>,
    out_dir: PathBuf,
}

impl Timeline {
    fn from_env() -> Option<Self> {
        let path = PathBuf::from(std::env::var_os("SHOWCASE")?);
        let script = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read showcase script {path:?}: {e}"));
        let out_dir = std::env::var_os("SHOWCASE_OUT").map_or_else(
            || PathBuf::from("target/showcase").join(path.file_stem().unwrap_or_default()),
            PathBuf::from,
        );
        let _ = std::fs::remove_dir_all(&out_dir);
        std::fs::create_dir_all(&out_dir).expect("cannot create showcase output directory");

        let mut events = Vec::new();
        for (n, line) in script.lines().enumerate() {
            let line = line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let event = parse_line(line)
                .unwrap_or_else(|| panic!("{path:?}:{}: invalid line '{line}'", n + 1));
            events.push(event);
        }
        // A stable sort: events at the same time keep their order in the file.
        events.sort_by(|a, b| a.0.total_cmp(&b.0));

        Some(Self {
            events,
            next: 0,
            frame: 0,
            recorded: 0,
            recording: false,
            tapped: Vec::new(),
            badge_until: 0.,
            reference_width: None,
            end_frame: None,
            out_dir,
        })
    }

    fn time(&self) -> f64 {
        f64::from(self.frame) / FPS
    }
}

fn parse_line(line: &str) -> Option<(f64, Action)> {
    let mut words = line.split_whitespace();
    let t: f64 = words.next()?.parse().ok()?;
    let action = words.next()?;
    let args: Vec<&str> = words.collect();
    let num = |i: usize| args.get(i).and_then(|s| s.parse::<f32>().ok());
    let action = match action {
        "window" => Action::Window(num(0)?, num(1)?),
        "record" => Action::Record,
        "press" => Action::Press(parse_key(args.first()?)?),
        "release" => Action::Release(parse_key(args.first()?)?),
        "tap" => Action::Tap(parse_key(args.first()?)?),
        "copy" => Action::Copy((*args.first()?).to_owned(), (*args.get(1)?).to_owned()),
        "caption" => Action::Caption(args.join(" ")),
        "caption_at" => Action::CaptionAt(
            match *args.first()? {
                "top" => CaptionPosition::Top,
                "bottom" => CaptionPosition::Bottom,
                _ => return None,
            },
            if args.len() > 1 { num(1)? } else { 16. },
        ),
        "move" => Action::Move(num(0)?, Target::parse(args.get(1..)?)?),
        "click" => Action::Click(Button::Primary),
        "middle_click" => Action::Click(Button::Middle),
        "end" => Action::End,
        _ => return None,
    };
    Some((t, action))
}

fn parse_key(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    [
        KeyA,
        KeyB,
        KeyC,
        KeyD,
        KeyE,
        KeyF,
        KeyG,
        KeyH,
        KeyI,
        KeyJ,
        KeyK,
        KeyL,
        KeyM,
        KeyN,
        KeyO,
        KeyP,
        KeyQ,
        KeyR,
        KeyS,
        KeyT,
        KeyU,
        KeyV,
        KeyW,
        KeyX,
        KeyY,
        KeyZ,
        Digit0,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        F1,
        F2,
        F3,
        F4,
        F5,
        Space,
        Enter,
        Escape,
        Tab,
        ShiftLeft,
        ControlLeft,
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        Equal,
        Minus,
    ]
    .into_iter()
    .find(|k| format!("{k:?}") == name)
}

/// What the key badge shows for a key.
fn key_label(key: KeyCode) -> String {
    let name = format!("{key:?}");
    match key {
        KeyCode::ArrowUp => "↑".into(),
        KeyCode::ArrowDown => "↓".into(),
        KeyCode::ArrowLeft => "←".into(),
        KeyCode::ArrowRight => "→".into(),
        _ => name
            .strip_prefix("Key")
            .or_else(|| name.strip_prefix("Digit"))
            .unwrap_or(&name)
            .to_owned(),
    }
}

/// UI drawn by the showcase itself: its texts are never pointer targets.
#[derive(Component)]
struct Overlay;

#[derive(Component)]
struct Caption;

#[derive(Component)]
struct CaptionText;

#[derive(Component)]
struct KeyBadge;

#[derive(Component)]
struct KeyBadgeText;

/// The caption and the key badge, written with the example's own tag sheet and fonts.
fn spawn_overlay(mut commands: Commands) {
    let panel = || {
        (
            Node {
                padding: UiRect::axes(px(14), px(6)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(Color::srgba(0., 0., 0., 0.75)),
        )
    };
    commands
        .spawn((
            Name::new("Showcase caption"),
            Overlay,
            Caption,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(16),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(i32::MAX - 1),
            Pickable::IGNORE,
        ))
        .with_children(|parent| {
            parent.spawn((panel(), Pickable::IGNORE)).with_child((
                CaptionText,
                Overlay,
                RichText::literal(""),
                TextFont::from_font_size(22.0),
                TextColor(Color::WHITE),
                Pickable::IGNORE,
            ));
        });
    commands
        .spawn((
            Name::new("Showcase key badge"),
            Overlay,
            KeyBadge,
            Node {
                position_type: PositionType::Absolute,
                top: px(16),
                right: px(16),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(i32::MAX - 1),
            Pickable::IGNORE,
        ))
        .with_children(|parent| {
            parent.spawn((panel(), Pickable::IGNORE)).with_child((
                KeyBadgeText,
                Overlay,
                RichText::literal(""),
                TextFont::from_font_size(26.0),
                TextColor(Color::WHITE),
                Pickable::IGNORE,
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn run_timeline(
    mut timeline: ResMut<Timeline>,
    mut pointer: ResMut<Pointer>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut caption: Single<(&mut Node, &mut Visibility), With<Caption>>,
    mut caption_text: Single<&mut RichText, (With<CaptionText>, Without<KeyBadgeText>)>,
    mut badge: Single<&mut Visibility, (With<KeyBadge>, Without<Caption>)>,
    mut badge_text: Single<&mut RichText, (With<KeyBadgeText>, Without<CaptionText>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if let Some(end) = timeline.end_frame {
        if timeline.frame >= end + EXIT_DELAY_FRAMES {
            info!(
                "Showcase: {} frames saved to {:?}",
                timeline.recorded, timeline.out_dir
            );
            exit.write(AppExit::Success);
        }
        timeline.frame += 1;
        return;
    }

    for key in std::mem::take(&mut timeline.tapped) {
        keys.release(key);
    }

    let now = timeline.time();
    while let Some((t, action)) = timeline.events.get(timeline.next).cloned() {
        if t > now {
            break;
        }
        timeline.next += 1;
        match action {
            Action::Window(w, h) => {
                timeline.reference_width = Some(w);
                if let Ok(mut window) = windows.single_mut() {
                    resize(&mut window, w, h);
                }
            }
            Action::Record => timeline.recording = true,
            Action::Press(key) | Action::Tap(key) => {
                keys.press(key);
                if matches!(action, Action::Tap(_)) {
                    timeline.tapped.push(key);
                }
                **badge = Visibility::Inherited;
                **badge_text = RichText::literal(key_label(key));
                timeline.badge_until = now + KEY_BADGE_SECONDS;
            }
            Action::Release(key) => keys.release(key),
            Action::Copy(src, dst) => {
                if let Err(e) = std::fs::copy(&src, &dst) {
                    error!("Showcase: cannot copy {src} to {dst}: {e}");
                }
            }
            Action::Caption(text) => {
                let (_, visibility) = &mut *caption;
                **visibility = if text.is_empty() {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                **caption_text = RichText::literal(text);
            }
            Action::CaptionAt(position, offset) => {
                let (node, _) = &mut *caption;
                (node.top, node.bottom) = match position {
                    CaptionPosition::Top => (px(offset), Val::Auto),
                    CaptionPosition::Bottom => (Val::Auto, px(offset)),
                };
            }
            Action::Move(seconds, target) => {
                pointer.start_move(target, timeline.frame, (f64::from(seconds) * FPS) as u32);
            }
            Action::Click(button) => pointer.click(button),
            Action::End => {
                timeline.recording = false;
                timeline.end_frame = Some(timeline.frame);
            }
        }
    }
    pointer.frame = timeline.frame;
    timeline.frame += 1;
}

/// Gives the window a fixed size, in pixels: one logical pixel is one pixel of the GIF.
fn resize(window: &mut Window, width: f32, height: f32) {
    window.resolution.set_scale_factor_override(Some(1.));
    window.resolution.set(width, height);
    window.resizable = false;
}

/// Sets the window's scale factor to the ratio between its actual width, in pixels, and the
/// requested one: the UI is laid out for the requested size whatever the window manager did.
/// (`UiScale` would do the same, but ramage's hit test of inline icons does not take it into
/// account.)
fn fit_scale_factor(timeline: Res<Timeline>, mut window: Single<&mut Window, With<PrimaryWindow>>) {
    let Some(reference) = timeline.reference_width else {
        return;
    };
    let physical = window.resolution.physical_width() as f32;
    if physical > 0. {
        let scale = physical / reference;
        if (window.scale_factor() - scale).abs() > 1e-4 {
            window.resolution.set_scale_factor_override(Some(scale));
        }
    }
}

fn hide_key_badge(timeline: Res<Timeline>, mut badge: Single<&mut Visibility, With<KeyBadge>>) {
    if timeline.time() >= timeline.badge_until {
        badge.set_if_neq(Visibility::Hidden);
    }
}

fn capture(mut commands: Commands, mut timeline: ResMut<Timeline>) {
    if !timeline.recording {
        return;
    }
    let path = timeline
        .out_dir
        .join(format!("frame_{:05}.png", timeline.recorded));
    timeline.recorded += 1;
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}
