//! The dialogue box of this example, made to be copied into a game and adapted: layout,
//! colors, keys. It shows a Yarn Spinner dialogue as ramage rich text, with the same tag
//! sheet, fonts, icons and tag events as the rest of the interface:
//!
//! - the speaker's name in its own box, the line revealed progressively ([`Reveal`]),
//!   `[pause=…/]` included;
//! - `Space`, `Enter` or a click on the box shows the whole line, then continues;
//! - options are clickable rich texts, also selectable with the number keys.
//!
//! Lines are converted by [`ramage_yarn::convert_line`]; the dialogue language follows
//! ramage's `Locale` through [`ramage_yarn::RamageYarnPlugin`].

use bevy::{
    picking::events::{PointerClick, PointerOut, PointerOver},
    prelude::*,
};
use bevy_yarnspinner::{
    events::{DialogueCompleted, DialogueStarted, PresentLine, PresentOptions},
    prelude::*,
};
use ramage_bevy::{Reveal, RichSpan, RichText};
use ramage_yarn::convert_line;

/// Look of the dialogue box. Insert it before the app starts to change it.
#[derive(Resource, Debug, Clone)]
pub(crate) struct DialogueStyle {
    /// Units (characters, icons) revealed per second.
    pub reveal_speed: f32,
    /// Text size of the line and the options.
    pub font_size: f32,
    /// Background of the box.
    pub background: Color,
    /// Color of the speaker's name.
    pub name_color: Color,
    /// Background of a hovered option.
    pub option_hover: Color,
    /// Text color of an option that cannot be chosen.
    pub option_unavailable: Color,
}

impl Default for DialogueStyle {
    fn default() -> Self {
        Self {
            reveal_speed: 40.0,
            font_size: 22.0,
            background: Color::srgba(0.08, 0.08, 0.11, 0.94),
            name_color: Color::srgb(1.0, 0.8, 0.4),
            option_hover: Color::srgba(1.0, 1.0, 1.0, 0.08),
            option_unavailable: Color::srgb(0.45, 0.45, 0.45),
        }
    }
}

/// The dialogue box and what it waits for.
#[derive(Resource, Debug)]
pub(crate) struct DialogueView {
    /// The box (hidden when no dialogue runs).
    pub root: Entity,
    /// The speaker's name.
    pub name: Entity,
    /// The line.
    pub line: Entity,
    /// The options container.
    pub options: Entity,
    /// The "continue" marker.
    pub hint: Entity,
    /// The runner whose dialogue is shown.
    pub runner: Option<Entity>,
    waiting: Waiting,
}

#[derive(Debug, Clone, PartialEq)]
enum Waiting {
    Nothing,
    Continue,
    Options(Vec<(OptionId, bool)>),
}

/// An option of the dialogue box.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct DialogueOptionButton {
    /// The Yarn option.
    pub id: OptionId,
    /// Whether it can be chosen.
    pub available: bool,
}

/// The dialogue box: replaces Yarn's example view. Needs `YarnSpinnerPlugin` and
/// [`RamagePlugin`](ramage_bevy::RamagePlugin); the tag sheet should define `pause` as
/// `{ "span": { "behavior": "pause" } }`.
#[derive(Debug, Clone, Default)]
pub(crate) struct DialoguePlugin;

impl Plugin for DialoguePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DialogueStyle>()
            .add_systems(Startup, spawn_view)
            .add_systems(
                Update,
                (keyboard, update_hint).run_if(resource_exists::<DialogueView>),
            )
            .add_observer(dialogue_started)
            .add_observer(present_line)
            .add_observer(present_options)
            .add_observer(dialogue_completed);
    }
}

fn spawn_view(mut commands: Commands, style: Res<DialogueStyle>) {
    let font = TextFont::from_font_size(style.font_size);
    let name = commands
        .spawn((
            RichText::literal(""),
            font.clone(),
            TextColor(style.name_color),
            Pickable::IGNORE,
        ))
        .id();
    let line = commands
        .spawn((
            RichText::literal(""),
            font.clone(),
            Reveal::per_second(style.reveal_speed),
            Node {
                width: percent(100),
                ..default()
            },
        ))
        .id();
    let options = commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        })
        .id();
    let hint = commands
        .spawn((
            // Rich texts use the font set, which has the glyph (Bevy's default font does not).
            RichText::literal("▼"),
            TextFont::from_font_size(style.font_size * 0.7),
            TextColor(style.name_color),
            Node {
                align_self: AlignSelf::End,
                ..default()
            },
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .id();
    let root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(24),
                right: px(24),
                bottom: px(24),
                min_height: px(160),
                padding: UiRect::all(px(16)),
                row_gap: px(10),
                flex_direction: FlexDirection::Column,
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(style.background),
            Visibility::Hidden,
            GlobalZIndex(5),
        ))
        .add_children(&[name, line, options, hint])
        .observe(click_box)
        .id();
    commands.insert_resource(DialogueView {
        root,
        name,
        line,
        options,
        hint,
        runner: None,
        waiting: Waiting::Nothing,
    });
}

fn dialogue_started(
    started: On<DialogueStarted>,
    mut view: ResMut<DialogueView>,
    mut visibility: Query<&mut Visibility>,
) {
    view.runner = Some(started.entity);
    if let Ok(mut visibility) = visibility.get_mut(view.root) {
        *visibility = Visibility::Inherited;
    }
}

fn present_line(
    present: On<PresentLine>,
    mut commands: Commands,
    mut view: ResMut<DialogueView>,
    mut visibility: Query<&mut Visibility>,
) {
    let (name, marked) = convert_line(&present.line);
    view.runner = Some(present.entity);
    view.waiting = Waiting::Continue;
    if let Ok(mut visibility) = visibility.get_mut(view.root) {
        *visibility = Visibility::Inherited;
    }
    if let Ok(mut visibility) = visibility.get_mut(view.name) {
        *visibility = if name.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    commands
        .entity(view.name)
        .insert(RichText::plain(name.unwrap_or_default()));
    commands
        .entity(view.line)
        .insert(RichText::attributed(marked));
    commands.entity(view.options).despawn_children();
}

fn present_options(
    present: On<PresentOptions>,
    mut commands: Commands,
    mut view: ResMut<DialogueView>,
    style: Res<DialogueStyle>,
) {
    view.runner = Some(present.entity);
    view.waiting = Waiting::Options(
        present
            .options
            .iter()
            .map(|o| (o.id, o.is_available))
            .collect(),
    );
    commands.entity(view.options).despawn_children();
    for (index, option) in present.options.iter().enumerate() {
        let (_, marked) = convert_line(&option.line);
        let color = if option.is_available {
            Color::WHITE
        } else {
            style.option_unavailable
        };
        let font = TextFont::from_font_size(style.font_size);
        commands
            .spawn((
                DialogueOptionButton {
                    id: option.id,
                    available: option.is_available,
                },
                Node {
                    column_gap: px(8),
                    padding: UiRect::axes(px(8), px(2)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                ChildOf(view.options),
                children![
                    (
                        RichText::literal(format!("{}.", index + 1)),
                        font.clone(),
                        TextColor(style.name_color),
                        Pickable::IGNORE,
                    ),
                    (RichText::attributed(marked), font, TextColor(color)),
                ],
            ))
            .observe(click_option)
            .observe(hover_option)
            .observe(unhover_option);
    }
}

fn dialogue_completed(
    completed: On<DialogueCompleted>,
    mut commands: Commands,
    mut view: ResMut<DialogueView>,
    mut visibility: Query<&mut Visibility>,
) {
    if view.runner.is_some_and(|runner| runner != completed.entity) {
        return;
    }
    view.runner = None;
    view.waiting = Waiting::Nothing;
    commands.entity(view.options).despawn_children();
    commands.entity(view.line).insert(RichText::literal(""));
    if let Ok(mut visibility) = visibility.get_mut(view.root) {
        *visibility = Visibility::Hidden;
    }
}

/// Shows the whole line if it is still being revealed, else continues the dialogue.
fn advance(
    view: &mut DialogueView,
    reveals: &mut Query<&mut Reveal>,
    runners: &mut Query<&mut DialogueRunner>,
) {
    let Ok(mut reveal) = reveals.get_mut(view.line) else {
        return;
    };
    if !reveal.is_finished() {
        reveal.skip();
        return;
    }
    if view.waiting == Waiting::Continue
        && let Some(mut runner) = view.runner.and_then(|r| runners.get_mut(r).ok())
    {
        view.waiting = Waiting::Nothing;
        runner.continue_in_next_update();
    }
}

fn select(
    view: &mut DialogueView,
    id: OptionId,
    reveals: &mut Query<&mut Reveal>,
    runners: &mut Query<&mut DialogueRunner>,
    commands: &mut Commands,
) {
    if let Ok(mut reveal) = reveals.get_mut(view.line)
        && !reveal.is_finished()
    {
        reveal.skip();
    }
    let Some(mut runner) = view.runner.and_then(|r| runners.get_mut(r).ok()) else {
        return;
    };
    match runner.select_option(id) {
        Ok(_) => {
            view.waiting = Waiting::Nothing;
            commands.entity(view.options).despawn_children();
        }
        Err(error) => warn!("dialogue: cannot select option: {error}"),
    }
}

fn keyboard(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut view: ResMut<DialogueView>,
    mut reveals: Query<&mut Reveal>,
    mut runners: Query<&mut DialogueRunner>,
) {
    if view.runner.is_none() {
        return;
    }
    if keys.any_just_pressed([KeyCode::Space, KeyCode::Enter, KeyCode::NumpadEnter]) {
        advance(&mut view, &mut reveals, &mut runners);
    }
    const DIGITS: [KeyCode; 9] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if let Waiting::Options(options) = &view.waiting
        && let Some(index) = DIGITS.iter().position(|k| keys.just_pressed(*k))
        && let Some(&(id, true)) = options.get(index)
    {
        select(&mut view, id, &mut reveals, &mut runners, &mut commands);
    }
}

/// A click on the box (outside options and interactive terms) advances the dialogue.
fn click_box(
    click: On<PointerClick>,
    mut view: ResMut<DialogueView>,
    spans: Query<&RichSpan>,
    buttons: Query<(), With<DialogueOptionButton>>,
    parents: Query<&ChildOf>,
    mut reveals: Query<&mut Reveal>,
    mut runners: Query<&mut DialogueRunner>,
) {
    let target = click.original_event_target();
    if click.event_target() != view.root
        || spans.get(target).is_ok_and(RichSpan::is_interactive)
        || parents
            .iter_ancestors(target)
            .chain(std::iter::once(target))
            .any(|e| buttons.contains(e))
    {
        return;
    }
    advance(&mut view, &mut reveals, &mut runners);
}

fn click_option(
    mut click: On<PointerClick>,
    mut commands: Commands,
    mut view: ResMut<DialogueView>,
    buttons: Query<&DialogueOptionButton>,
    mut reveals: Query<&mut Reveal>,
    mut runners: Query<&mut DialogueRunner>,
) {
    click.propagate(false);
    let Ok(button) = buttons.get(click.event_target()) else {
        return;
    };
    if button.available {
        select(
            &mut view,
            button.id,
            &mut reveals,
            &mut runners,
            &mut commands,
        );
    }
}

fn hover_option(
    over: On<PointerOver>,
    style: Res<DialogueStyle>,
    mut buttons: Query<(&DialogueOptionButton, &mut BackgroundColor)>,
) {
    if let Ok((button, mut background)) = buttons.get_mut(over.event_target())
        && button.available
    {
        background.0 = style.option_hover;
    }
}

fn unhover_option(
    out: On<PointerOut>,
    mut buttons: Query<&mut BackgroundColor, With<DialogueOptionButton>>,
) {
    if let Ok(mut background) = buttons.get_mut(out.event_target()) {
        background.0 = Color::NONE;
    }
}

/// Shows the "continue" marker once the line is fully shown.
fn update_hint(
    view: Res<DialogueView>,
    reveals: Query<&Reveal>,
    mut visibility: Query<&mut Visibility>,
) {
    let show =
        view.waiting == Waiting::Continue && reveals.get(view.line).is_ok_and(Reveal::is_finished);
    if let Ok(mut visibility) = visibility.get_mut(view.hint) {
        let wanted = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(wanted);
    }
}

#[cfg(test)]
mod tests {
    //! The merchant dialogue played through Yarn Spinner and this box, headless.

    use std::time::{Duration, Instant};

    use bevy::{asset::AssetPlugin, scene::ScenePlugin};
    use ramage_bevy::{RichTextState, prelude::*};
    use ramage_yarn::RamageYarnPlugin;

    use super::*;

    fn app(language: &str) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
                ..default()
            },
            ScenePlugin,
            RamagePlugin::default().tags("ui/tags.jsonc"),
            YarnSpinnerPlugin::with_yarn_source(YarnFileSource::file("dialogue/merchant.yarn"))
                .with_localizations(Localizations {
                    base_localization: "en".into(),
                    translations: vec![
                        Localization::with_language("fr")
                            .with_strings_file("dialogue/merchant-fr.csv"),
                    ],
                })
                .with_development_file_generation(DevelopmentFileGeneration::None),
            RamageYarnPlugin,
            DialoguePlugin,
        ))
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(Locale::new(language))
        .add_systems(
            Update,
            (|mut commands: Commands, project: Res<YarnProject>| {
                let mut runner = project.create_dialogue_runner(&mut commands);
                runner.start_node("Merchant");
                commands.spawn(runner);
            })
            .run_if(resource_added::<YarnProject>),
        );
        // Startup: spawns the dialogue box.
        app.update();
        app
    }

    /// The text of an entity's rich text, as composed.
    fn text(app: &App, entity: Entity) -> String {
        app.world()
            .get::<RichTextState>(entity)
            .map(|s| s.marked().text().to_owned())
            .unwrap_or_default()
    }

    fn line(app: &App) -> String {
        text(app, app.world().resource::<DialogueView>().line)
    }

    fn name(app: &App) -> String {
        text(app, app.world().resource::<DialogueView>().name)
    }

    fn options(app: &mut App) -> Vec<String> {
        let world = app.world_mut();
        let mut buttons = world.query_filtered::<&Children, With<DialogueOptionButton>>();
        let rows: Vec<Entity> = buttons.iter(world).map(|c| c[1]).collect();
        rows.into_iter().map(|e| text(app, e)).collect()
    }

    fn run_until(app: &mut App, mut done: impl FnMut(&mut App) -> bool) {
        let start = Instant::now();
        while !done(app) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "timed out; line: {:?}, options: {:?}",
                line(app),
                options(app)
            );
            app.update();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.release(key);
        input.clear();
        app.update();
    }

    #[test]
    fn plays_the_dialogue_in_french() {
        let mut app = app("fr");
        run_until(&mut app, |app| !line(app).is_empty());
        assert_eq!(name(&app), "Marchand");
        assert_eq!(
            line(&app),
            "Le prix du  fer ne cesse de monter depuis la guerre."
        );
        // The term and the icon are attributes of the line.
        let line_entity = app.world().resource::<DialogueView>().line;
        let tags: Vec<String> = app
            .world()
            .get::<RichTextState>(line_entity)
            .unwrap()
            .marked()
            .attributes()
            .iter()
            .map(|a| a.name.clone())
            .collect();
        assert_eq!(tags, ["icon", "term"]);

        // First press: shows the whole line; second: continues to the options.
        press(&mut app, KeyCode::Space);
        assert!(
            app.world()
                .get::<Reveal>(line_entity)
                .unwrap()
                .is_finished()
        );
        press(&mut app, KeyCode::Space);
        run_until(&mut app, |app| options(app).len() == 2);
        assert_eq!(options(&mut app), ["Combien ?", "Je repasserai."]);

        // Choose the first option: the line with a pause.
        press(&mut app, KeyCode::Digit1);
        run_until(&mut app, |app| line(app).starts_with("+18"));
        assert_eq!(
            line(&app),
            "+18 %, et ça ne va pas s'arrêter. Pas de sitôt."
        );
        assert!(options(&mut app).is_empty());

        // To the end: the box hides.
        press(&mut app, KeyCode::Space);
        press(&mut app, KeyCode::Space);
        run_until(&mut app, |app| {
            app.world().resource::<DialogueView>().runner.is_none()
        });
    }

    #[test]
    fn plays_the_dialogue_in_english() {
        let mut app = app("en");
        run_until(&mut app, |app| !line(app).is_empty());
        assert_eq!(name(&app), "Merchant");
        assert_eq!(line(&app), "The  iron price keeps rising since the war.");
        press(&mut app, KeyCode::Space);
        press(&mut app, KeyCode::Space);
        run_until(&mut app, |app| options(app).len() == 2);
        assert_eq!(options(&mut app), ["How much?", "I will come back."]);
    }
}
