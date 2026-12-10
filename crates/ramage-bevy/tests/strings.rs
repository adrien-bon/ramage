//! Key texts resolved from JSONC string tables (feature `strings-jsonc`), headless.
#![cfg(feature = "strings-jsonc")]

use std::time::{Duration, Instant};

use bevy::{asset::AssetPlugin, prelude::*, scene::ScenePlugin};
use ramage_bevy::{prelude::*, strings::RamageStringsPlugin};

fn shown(app: &App, root: Entity) -> String {
    let world = app.world();
    world
        .get::<Children>(root)
        .map(|c| c.to_vec())
        .unwrap_or_default()
        .iter()
        .filter_map(|e| world.get::<TextSpan>(*e))
        .map(|s| s.0.as_str())
        .collect()
}

fn run_until(app: &mut App, mut done: impl FnMut(&App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn resolves_and_switches_language() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: "tests/assets".into(),
            ..default()
        },
        ScenePlugin,
        RamagePlugin::default().tags("ui/tags.jsonc"),
        RamageStringsPlugin::default(),
    ))
    .insert_resource(Locale::new("en"));
    let price = app
        .world_mut()
        .spawn(RichText::key_with(
            "iron-price",
            Args::new().with("pct", 18),
        ))
        .id();
    let greeting = app
        .world_mut()
        .spawn(RichText::key_with(
            "greeting",
            Args::new().with("name", "[b]Mallory[/b]"),
        ))
        .id();
    let quit = app.world_mut().spawn(RichText::key("menu-quit")).id();
    run_until(&mut app, |app| !shown(app, price).is_empty());
    assert_eq!(shown(&app, price), "The iron price rises by +18%.");
    assert_eq!(shown(&app, greeting), "Welcome, [b]Mallory[/b]!");

    app.insert_resource(Locale::new("fr").with_fallback("en"));
    run_until(&mut app, |app| shown(app, price).starts_with("Le prix"));
    assert_eq!(shown(&app, price), "Le prix du fer monte de +18 %.");
    assert_eq!(shown(&app, greeting), "Bienvenue, [b]Mallory[/b] !");
    assert_eq!(shown(&app, quit), "Quitter");

    // No German table: every key falls back to English.
    app.insert_resource(Locale::new("de").with_fallback("en"));
    run_until(&mut app, |app| shown(app, quit) == "Quit");
    assert_eq!(shown(&app, price), "The iron price rises by +18%.");
}
