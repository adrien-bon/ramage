//! Reveal timing, headless (the glyph cutting itself needs a real layout: see the examples).

use std::time::Duration;

use bevy::{asset::AssetPlugin, prelude::*, scene::ScenePlugin, time::TimeUpdateStrategy};
use ramage_bevy::{
    RamageAssets,
    assets::TagSheetAsset,
    core::assets::{TagSheet, from_ron},
    prelude::*,
};

#[derive(Resource, Default)]
struct Finished(u32);

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ScenePlugin,
        RamagePlugin::default(),
    ))
    // Every frame lasts 0.1 s.
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )))
    .init_resource::<Finished>()
    .add_observer(|_: On<RevealFinished>, mut finished: ResMut<Finished>| finished.0 += 1);
    let sheet: TagSheet =
        from_ron(r#"(tags: { "pause": Custom(behavior: "pause"), "icon": Inline(source: Icon) })"#)
            .unwrap();
    let handle = app
        .world_mut()
        .resource_mut::<Assets<TagSheetAsset>>()
        .add(TagSheetAsset(sheet));
    app.insert_resource(RamageAssets {
        tags: Some(handle),
        ..default()
    });
    app
}

fn shown(app: &App, entity: Entity) -> usize {
    app.world().get::<Reveal>(entity).unwrap().shown()
}

#[test]
fn reveals_at_speed_with_pauses() {
    let mut app = app();
    // 4 graphemes, a 0.3 s pause after the second.
    let text = app
        .world_mut()
        .spawn((
            RichText::literal("ab[pause=0.3/]cd"),
            Reveal::per_second(10.0),
        ))
        .id();
    // The first frames compose the text and start the reveal.
    app.update();
    app.update();
    let mut steps = Vec::new();
    for _ in 0..8 {
        app.update();
        steps.push(shown(&app, text).min(99));
    }
    // One unit per frame, then 0.3 s (three or four frames, with rounding) on hold at 2.
    assert!(steps.windows(2).all(|w| w[0] <= w[1]), "{steps:?}");
    let held = steps.iter().filter(|&&n| n == 2).count();
    assert!((3..=5).contains(&held), "{steps:?}");
    assert_eq!(*steps.last().unwrap(), 99, "{steps:?}");
    assert_eq!(app.world().resource::<Finished>().0, 1);
    assert!(app.world().get::<Reveal>(text).unwrap().is_finished());
}

#[test]
fn skip_shows_everything_and_new_content_starts_over() {
    let mut app = app();
    let text = app
        .world_mut()
        .spawn((
            RichText::literal("a long line of text"),
            Reveal::per_second(1.0),
        ))
        .id();
    app.update();
    app.update();
    app.update();
    assert!(shown(&app, text) < 3);

    app.world_mut().get_mut::<Reveal>(text).unwrap().skip();
    app.update();
    assert!(app.world().get::<Reveal>(text).unwrap().is_finished());
    assert_eq!(app.world().resource::<Finished>().0, 1);

    *app.world_mut().get_mut::<RichText>(text).unwrap() = RichText::literal("next line");
    app.update();
    app.update();
    let reveal = app.world().get::<Reveal>(text).unwrap();
    assert!(!reveal.is_finished());
    assert!(reveal.shown() < 3);
}

#[test]
fn two_pauses_in_a_row_both_wait() {
    let mut app = app();
    let text = app
        .world_mut()
        .spawn((
            RichText::literal("ab[pause=0.3/][pause=0.3/]cd"),
            Reveal::per_second(10.0),
        ))
        .id();
    app.update();
    app.update();
    let mut steps = Vec::new();
    for _ in 0..12 {
        app.update();
        steps.push(shown(&app, text).min(99));
    }
    // 0.6 s on hold at 2: six or seven frames, with rounding.
    let held = steps.iter().filter(|&&n| n == 2).count();
    assert!((6..=8).contains(&held), "{steps:?}");
}
