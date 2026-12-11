//! The language of a Yarn dialogue runner follows ramage's `Locale`, headless.

use std::time::{Duration, Instant};

use bevy::{asset::AssetPlugin, prelude::*, scene::ScenePlugin};
use bevy_yarnspinner::prelude::*;
use ramage_bevy::Locale;
use ramage_yarn::RamageYarnPlugin;

fn app(language: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: "tests/assets".into(),
            ..default()
        },
        ScenePlugin,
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
    .insert_resource(Locale::new(language))
    .add_systems(
        Update,
        (|mut commands: Commands, project: Res<YarnProject>| {
            let runner = project.create_dialogue_runner(&mut commands);
            commands.spawn(runner);
        })
        .run_if(resource_added::<YarnProject>),
    );
    app
}

/// The text language of the only runner, once it exists.
fn runner_language(app: &mut App) -> Option<Language> {
    let world = app.world_mut();
    let mut runners = world.query::<&DialogueRunner>();
    runners
        .iter(world)
        .next()
        .and_then(DialogueRunner::text_language)
}

fn run_until_runner(app: &mut App) {
    let start = Instant::now();
    while app
        .world_mut()
        .query::<&DialogueRunner>()
        .iter(app.world())
        .next()
        .is_none()
    {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "no dialogue runner"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_new_runner_starts_in_the_locale_language_and_follows_it() {
    let mut app = app("fr");
    run_until_runner(&mut app);
    assert_eq!(runner_language(&mut app), Some(Language::from("fr")));

    *app.world_mut().resource_mut::<Locale>() = Locale::new("en");
    app.update();
    assert_eq!(runner_language(&mut app), Some(Language::from("en")));
}

#[test]
fn a_regional_locale_finds_the_project_language() {
    let mut app = app("fr-CA");
    run_until_runner(&mut app);
    assert_eq!(runner_language(&mut app), Some(Language::from("fr")));
}
