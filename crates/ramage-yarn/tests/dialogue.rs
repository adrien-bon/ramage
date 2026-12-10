//! The merchant dialogue of `tests/assets` played through Yarn Spinner and the ramage view,
//! headless.

use std::time::{Duration, Instant};

use bevy::{asset::AssetPlugin, prelude::*, scene::ScenePlugin};
use bevy_yarnspinner::prelude::*;
use ramage_bevy::{RichTextState, prelude::*};
use ramage_yarn::{DialogueOptionButton, DialogueView, RamageYarnPlugin};

fn app(language: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: "tests/assets".into(),
            ..default()
        },
        ScenePlugin,
        RamagePlugin::default().tags("ui/tags.jsonc"),
        YarnSpinnerPlugin::with_yarn_source(YarnFileSource::file("dialogue/merchant.yarn"))
            .with_localizations(Localizations {
                base_localization: "en".into(),
                translations: vec![
                    Localization::with_language("fr").with_strings_file("dialogue/merchant-fr.csv"),
                ],
            })
            .with_development_file_generation(DevelopmentFileGeneration::None),
        RamageYarnPlugin,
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
        "Le prix du fer ne cesse de monter depuis la guerre."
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
    assert_eq!(tags, ["term", "icon"]);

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
    assert_eq!(line(&app), "The iron price keeps rising since the war.");
    press(&mut app, KeyCode::Space);
    press(&mut app, KeyCode::Space);
    run_until(&mut app, |app| options(app).len() == 2);
    assert_eq!(options(&mut app), ["How much?", "I will come back."]);
}
