//! Reveal timing, headless (the glyph cutting itself needs a real layout: see the examples).

use std::time::Duration;

use bevy::{asset::AssetPlugin, prelude::*, scene::ScenePlugin, time::TimeUpdateStrategy};
use ramage_bevy::{
    RamageAssets,
    assets::TagSheetAsset,
    core::assets::{TagSheet, from_jsonc},
    prelude::*,
};

#[derive(Resource, Default)]
struct Finished(u32);

/// Reveal events in order: the reached tags' names, then `finished`.
#[derive(Resource, Default)]
struct Log(Vec<String>);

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
    .init_resource::<Log>()
    .add_observer(
        |_: On<RevealFinished>, mut finished: ResMut<Finished>, mut log: ResMut<Log>| {
            finished.0 += 1;
            log.0.push("finished".into());
        },
    )
    .add_observer(|event: On<RevealReachedTag>, mut log: ResMut<Log>| {
        log.0.push(event.tag.clone());
    });
    let sheet: TagSheet = from_jsonc(
        r#"{ "tags": {
            "pause": { "span": { "behavior": "pause" } },
            "sound": { "span": {} },
            "icon": { "inline": { "source": "icon" } }
        } }"#,
    )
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

fn log(app: &mut App) -> Vec<String> {
    std::mem::take(&mut app.world_mut().resource_mut::<Log>().0)
}

#[test]
fn reached_tags_are_announced_in_order() {
    let mut app = app();
    // 0.1 s per unit: `sound` at unit 1, `pause` at unit 2.
    let text = app
        .world_mut()
        .spawn((
            RichText::literal("a[sound=bell/]b[pause=0.2/]cd"),
            Reveal::per_second(10.0),
        ))
        .id();
    app.update();
    app.update();
    // Every event, with the units shown when it came.
    let mut seen = Vec::new();
    for _ in 0..12 {
        app.update();
        for event in log(&mut app) {
            seen.push((event, shown(&app, text).min(99)));
        }
    }
    let names: Vec<&str> = seen.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["sound", "pause", "finished"], "{seen:?}");
    // Never announced before being reached; the pause is announced when the reveal stops on it.
    assert!(seen[0].1 >= 1, "{seen:?}");
    assert_eq!(seen[1].1, 2, "{seen:?}");
    assert_eq!(seen[2].1, 99, "{seen:?}");
}

#[test]
fn skipping_announces_the_remaining_tags_first() {
    let mut app = app();
    let text = app
        .world_mut()
        .spawn((
            RichText::literal("a long line[sound=bell/] of[sound=gong/] text"),
            Reveal::per_second(1.0),
        ))
        .id();
    app.update();
    app.update();
    app.update();
    assert!(log(&mut app).is_empty());
    app.world_mut().get_mut::<Reveal>(text).unwrap().skip();
    app.update();
    assert_eq!(log(&mut app), ["sound", "sound", "finished"]);
}

#[test]
fn recomposing_without_new_content_does_not_disturb_a_reveal() {
    let mut app = app();
    let text = app
        .world_mut()
        .spawn((
            RichText::literal("a long line of text"),
            Reveal::per_second(10.0),
        ))
        .id();
    app.update();
    app.update();
    app.update();
    let before = shown(&app, text);
    assert!(before > 0);
    // A recomposition that changes no content (the base style changes).
    app.world_mut().get_mut::<TextColor>(text).unwrap().0 = Color::BLACK;
    app.update();
    let reveal = app.world().get::<Reveal>(text).unwrap();
    assert!(!reveal.is_finished());
    assert!(reveal.shown() > before);
}

#[test]
fn restart_reveals_the_same_text_again() {
    let mut app = app();
    let text = app
        .world_mut()
        .spawn((
            RichText::literal("a[sound=bell/]bcd"),
            Reveal::per_second(10.0),
        ))
        .id();
    app.update();
    app.update();
    app.world_mut().get_mut::<Reveal>(text).unwrap().skip();
    app.update();
    assert_eq!(log(&mut app), ["sound", "finished"]);

    app.world_mut().get_mut::<Reveal>(text).unwrap().restart();
    let reveal = app.world().get::<Reveal>(text).unwrap();
    assert!(!reveal.is_finished());
    assert_eq!(reveal.shown(), 0);
    assert_eq!(reveal.speed, 10.0);

    // Same content: the reveal goes on from the start, it is not reset again.
    app.update();
    assert!(shown(&app, text) <= 1);
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(log(&mut app), ["sound", "finished"]);
    assert_eq!(app.world().resource::<Finished>().0, 2);
}
