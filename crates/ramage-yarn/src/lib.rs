//! Yarn Spinner dialogue view for [`ramage_bevy`]: lines and options are shown as rich text, with
//! the same tag sheet, fonts, icons and tag events ([`TagHovered`](ramage_bevy::TagHovered),
//! [`TagClicked`](ramage_bevy::TagClicked)...) as the rest of the interface.
//!
//! Yarn Spinner runs the dialogue (and translates it, with its own string tables); this crate
//! only displays it:
//!
//! - the speaker's name in its own box, the line revealed progressively ([`Reveal`]),
//!   `[pause=…/]` included;
//! - `Space`, `Enter` or a click on the box shows the whole line, then continues;
//! - options are clickable rich texts, also selectable with the number keys;
//! - the dialogue language follows ramage's [`Locale`].
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_yarnspinner::prelude::*;
//! use ramage_bevy::prelude::*;
//! use ramage_yarn::RamageYarnPlugin;
//!
//! App::new()
//!     .add_plugins((
//!         DefaultPlugins,
//!         YarnSpinnerPlugin::new(),
//!         RamagePlugin::default().tags("ui/tags.jsonc"),
//!         RamageYarnPlugin::default(),
//!     ))
//!     .add_systems(
//!         Update,
//!         start.run_if(resource_added::<YarnProject>),
//!     );
//!
//! fn start(mut commands: Commands, project: Res<YarnProject>) {
//!     let mut runner = project.create_dialogue_runner(&mut commands);
//!     runner.start_node("Merchant");
//!     commands.spawn(runner);
//! }
//! ```

use bevy::{
    picking::events::{PointerClick, PointerOut, PointerOver},
    prelude::*,
};
use bevy_yarnspinner::{
    events::{DialogueCompleted, DialogueStarted, PresentLine, PresentOptions},
    prelude::*,
};
use ramage_bevy::{
    Locale, Reveal, RichSpan, RichText, best_language,
    core::{Attribute, MarkedText, Properties, Value, validate::BUILTIN_TAGS},
};

/// A Yarn line as ramage sees it: the speaker's name, and the text without it, with its
/// attributes. Yarn's own markers (`character`, `nomarkup`, `select`...) are dropped.
pub fn convert_line(line: &LocalizedLine) -> (Option<String>, MarkedText) {
    let name = line.character_name().map(|n| n.trim().to_owned());
    let line = match line.attribute("character") {
        Some(character) => line.delete_range(character),
        None => line.clone(),
    };
    let attributes = line
        .attributes
        .iter()
        .filter(|a| !BUILTIN_TAGS.contains(&a.name.as_str()))
        .map(|a| Attribute {
            name: a.name.clone(),
            position: a.position,
            length: a.length,
            properties: a
                .properties
                .iter()
                .map(|(k, v)| (k.clone(), convert_value(v)))
                .collect::<Properties>(),
            source_position: a.source_position,
            // Yarn does not say where a range closes.
            close_source_position: None,
        })
        .collect();
    (name, MarkedText::new(line.text, attributes))
}

fn convert_value(value: &MarkupValue) -> Value {
    match value {
        MarkupValue::Integer(i) => Value::Integer(*i),
        MarkupValue::Float(f) => Value::Float(*f),
        MarkupValue::String(s) => Value::String(s.clone()),
        MarkupValue::Bool(b) => Value::Bool(*b),
    }
}

/// Look of the dialogue box. Insert it before the app starts to change it.
#[derive(Resource, Debug, Clone)]
pub struct DialogueStyle {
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
pub struct DialogueView {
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
pub struct DialogueOptionButton {
    /// The Yarn option.
    pub id: OptionId,
    /// Whether it can be chosen.
    pub available: bool,
}

/// The dialogue view: replaces Yarn's example view. Needs `YarnSpinnerPlugin` and
/// [`RamagePlugin`](ramage_bevy::RamagePlugin); the tag sheet should define `pause` as
/// `{ "Custom": { "behavior": "pause" } }`.
#[derive(Debug, Clone, Default)]
pub struct RamageYarnPlugin;

impl Plugin for RamageYarnPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DialogueStyle>()
            .add_systems(Startup, spawn_view)
            .add_systems(
                Update,
                (sync_language, keyboard, update_hint).run_if(resource_exists::<DialogueView>),
            )
            .add_observer(new_runner)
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
        Err(error) => warn!("ramage-yarn: cannot select option: {error}"),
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

/// The language of the Yarn project for the locale: the first language of the locale's chain
/// that matches one of the project's, as [`best_language`] matches (`fr` finds `fr-FR`).
fn yarn_language(locale: &Locale, project: &YarnProject) -> Option<Language> {
    let localizations = project.localizations()?;
    let supported: Vec<String> = localizations
        .supported_languages()
        .map(ToString::to_string)
        .collect();
    let language = pick_language(&locale.chain(), &supported).map(Language::from);
    if language.is_none() {
        warn!(
            "ramage-yarn: the Yarn project has no localization for `{}`",
            locale.language
        );
    }
    language
}

/// Keeps the language of every dialogue runner in step with ramage's [`Locale`]. The line
/// on screen stays as is; the next ones come in the new language.
fn sync_language(
    locale: Res<Locale>,
    project: Option<Res<YarnProject>>,
    mut runners: Query<&mut DialogueRunner>,
) {
    if !locale.is_changed() {
        return;
    }
    let Some(language) = project.and_then(|p| yarn_language(&locale, &p)) else {
        return;
    };
    for mut runner in &mut runners {
        if runner.text_language().as_ref() != Some(&language) {
            runner.set_text_language(language.clone());
        }
    }
}

/// A new runner starts in the locale's language, before its first line.
fn new_runner(
    add: On<Add<DialogueRunner>>,
    locale: Option<Res<Locale>>,
    project: Option<Res<YarnProject>>,
    mut runners: Query<&mut DialogueRunner>,
) {
    let (Some(locale), Some(project)) = (locale, project) else {
        return;
    };
    if let Some(language) = yarn_language(&locale, &project)
        && let Ok(mut runner) = runners.get_mut(add.entity)
        && runner.text_language().as_ref() != Some(&language)
    {
        runner.set_text_language(language);
    }
}

/// The first language of `chain` that matches one of `supported`, spelled as in `supported`.
fn pick_language<'a>(chain: &[&str], supported: &'a [String]) -> Option<&'a str> {
    chain
        .iter()
        .find_map(|language| best_language(language, supported.iter().map(String::as_str)))
}

#[cfg(test)]
mod tests {
    use bevy::platform::collections::HashMap;

    use super::*;

    #[test]
    fn picks_the_closest_yarn_language() {
        let supported = ["en".to_owned(), "fr-FR".to_owned()];
        assert_eq!(pick_language(&["fr"], &supported), Some("fr-FR"));
        assert_eq!(pick_language(&["de", "en-GB"], &supported), Some("en"));
        assert_eq!(pick_language(&["de"], &supported), None);
    }

    #[test]
    fn converts_lines_without_the_character_name() {
        let line = LocalizedLine {
            id: "line:a".into(),
            text: "Merchant: The iron price rises.".into(),
            attributes: vec![
                MarkupAttribute {
                    name: "character".into(),
                    position: 0,
                    length: 10,
                    properties: HashMap::from([("name".to_owned(), "Merchant".into())]),
                    source_position: 0,
                },
                MarkupAttribute {
                    name: "term".into(),
                    position: 14,
                    length: 4,
                    properties: HashMap::from([("term".to_owned(), "iron_price".into())]),
                    source_position: 14,
                },
                MarkupAttribute {
                    name: "pause".into(),
                    position: 30,
                    length: 0,
                    properties: HashMap::from([("pause".to_owned(), MarkupValue::Float(0.5))]),
                    source_position: 30,
                },
            ],
            metadata: vec![],
            assets: Default::default(),
        };
        let (name, marked) = convert_line(&line);
        assert_eq!(name.as_deref(), Some("Merchant"));
        assert_eq!(marked.text(), "The iron price rises.");
        let attributes: Vec<(&str, usize, usize)> = marked
            .attributes()
            .iter()
            .map(|a| (a.name.as_str(), a.position, a.length))
            .collect();
        assert_eq!(attributes, [("term", 4, 4), ("pause", 20, 0)]);
        assert_eq!(
            marked.attributes()[0].value(),
            Some(&Value::String("iron_price".into()))
        );
        assert_eq!(marked.attributes()[1].value(), Some(&Value::Float(0.5)));
    }
}
