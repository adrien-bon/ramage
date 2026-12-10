//! Key texts resolved through Fluent, with the `.ftl` files of `tests/assets`, headless.

use std::time::{Duration, Instant};

use bevy::{asset::AssetPlugin, prelude::*, scene::ScenePlugin};
use ramage_bevy::{RichSpan, prelude::*};
use ramage_fluent::RamageFluentPlugin;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            // Tests run from the crate directory.
            file_path: "tests/assets".into(),
            ..default()
        },
        ScenePlugin,
        RamagePlugin::default().tags("ui/tags.jsonc"),
        RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
    ))
    .insert_resource(Locale::new("en"));
    app
}

/// The displayed text of a rich text, and whether some span of it is bold.
fn shown(app: &mut App, root: Entity) -> (String, Vec<(String, bool)>) {
    let world = app.world_mut();
    let mut spans = world.query::<(&TextSpan, &TextFont, &RichSpan, &ChildOf)>();
    let children: Vec<Entity> = world
        .get::<Children>(root)
        .map(|c| c.to_vec())
        .unwrap_or_default();
    let parts: Vec<(String, bool)> = children
        .iter()
        .filter_map(|e| spans.get(world, *e).ok())
        .map(|(span, font, _, _)| (span.0.clone(), font.weight == FontWeight::BOLD))
        .collect();
    (parts.iter().map(|(t, _)| t.as_str()).collect(), parts)
}

/// Runs frames until `done` holds (assets load in the background).
fn run_until(app: &mut App, mut done: impl FnMut(&mut App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn switching_language_rebuilds_texts() {
    let mut app = app();
    let stock = app
        .world_mut()
        .spawn(RichText::key_with("stock", Args::new().with("count", 1)))
        .id();
    let greeting = app
        .world_mut()
        .spawn(RichText::key_with(
            "greeting",
            Args::new().with("name", "[b]Mallory[/b]").with("gold", 42),
        ))
        .id();
    let tooltip = app
        .world_mut()
        .spawn(RichText::key("iron-price-breakdown.tooltip"))
        .id();
    run_until(&mut app, |app| !shown(app, stock).0.is_empty());

    // English, singular.
    let (text, parts) = shown(&mut app, stock);
    assert_eq!(text, "One crate of wheat left.");
    assert_eq!(parts[0], ("One".to_owned(), true));

    // A name containing markup is shown as written, not bold.
    let (text, parts) = shown(&mut app, greeting);
    assert!(text.starts_with("Welcome, [b]Mallory[/b]!"), "{text}");
    assert!(!parts[0].1);

    // Message attributes.
    assert_eq!(
        shown(&mut app, tooltip).0,
        "Iron: used by smiths and armies."
    );

    // Plural, by changing an argument in place.
    app.world_mut()
        .get_mut::<RichText>(stock)
        .unwrap()
        .args_mut()
        .unwrap()
        .set("count", 5);
    app.update();
    assert_eq!(shown(&mut app, stock).0, "5 crates of wheat left.");

    // French: every key text is rebuilt once the French files are loaded.
    app.insert_resource(Locale::new("fr").with_fallback("en"));
    run_until(&mut app, |app| shown(app, stock).0.starts_with("Il reste"));
    assert_eq!(shown(&mut app, stock).0, "Il reste 5 caisses de blé.");
    assert_eq!(
        shown(&mut app, tooltip).0,
        "Fer : utilisé par les forgerons et les armées."
    );
    assert!(
        shown(&mut app, greeting)
            .0
            .starts_with("Bienvenue, [b]Mallory[/b] !")
    );

    // French plural rules: 0 is singular.
    app.world_mut()
        .get_mut::<RichText>(stock)
        .unwrap()
        .args_mut()
        .unwrap()
        .set("count", 0);
    app.update();
    assert_eq!(shown(&mut app, stock).0, "Il reste une caisse de blé.");

    // Back to English.
    app.insert_resource(Locale::new("en"));
    run_until(&mut app, |app| shown(app, stock).0.ends_with("left."));
    assert_eq!(shown(&mut app, stock).0, "0 crates of wheat left.");
}

#[test]
fn missing_keys_show_the_key() {
    let mut app = app();
    let known = app
        .world_mut()
        .spawn(RichText::key_with("stock", Args::new().with("count", 2)))
        .id();
    let missing = app.world_mut().spawn(RichText::key("no-such-key")).id();
    run_until(&mut app, |app| !shown(app, known).0.is_empty());
    assert_eq!(shown(&mut app, missing).0, "no-such-key");
}

#[test]
fn a_negotiated_locale_loads_the_matching_folder() {
    let mut app = app();
    // A Canadian French player: there is no `locales/fr-CA`, `locales/fr` is used.
    app.insert_resource(Locale::negotiate(["fr-CA"], ["en", "fr"], "en"));
    let stock = app
        .world_mut()
        .spawn(RichText::key_with("stock", Args::new().with("count", 0)))
        .id();
    run_until(&mut app, |app| !shown(app, stock).0.is_empty());
    // French text, French plural rules (0 is singular).
    assert_eq!(shown(&mut app, stock).0, "Il reste une caisse de blé.");
}
