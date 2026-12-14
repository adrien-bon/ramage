//! Texts written in scenes, with `bsn!`, headless.

use std::time::Duration;

use bevy::{asset::AssetPlugin, prelude::*, scene::ScenePlugin, time::TimeUpdateStrategy};
use ramage_bevy::{
    RamageAssets, RichTextState,
    assets::TagSheetAsset,
    core::assets::{TagSheet, from_jsonc},
    prelude::*,
};

const SHEET: &str = r##"{
  "tags": {
    "b":    { "style": { "font": { "variant": "bold" } } },
    "term": { "span": { "onClick": { "emit": "term_click" } } }
  }
}"##;

#[derive(Resource, Default)]
struct Log(Vec<String>);

#[derive(Component, Default, Clone)]
struct Story;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ScenePlugin,
        RamagePlugin::default(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )))
    .init_resource::<Log>();
    let sheet: TagSheet = from_jsonc(SHEET).expect("valid sheet");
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

fn texts(app: &App, root: Entity) -> Vec<String> {
    app.world()
        .get::<Children>(root)
        .map(|c| c.to_vec())
        .unwrap_or_default()
        .into_iter()
        .map(|span| app.world().get::<TextSpan>(span).unwrap().0.clone())
        .collect()
}

#[test]
fn a_text_spawned_in_a_scene_is_composed() {
    let mut app = app();
    let root = app
        .world_mut()
        .spawn_scene(bsn! {
            RichText::literal("Hello [b]world[/b]")
            TextFont { font_size: FontSize::Px(12.0) }
        })
        .unwrap()
        .id();
    app.update();
    assert_eq!(texts(&app, root), ["Hello ", "world"]);
    let world = app.world();
    assert_eq!(
        world.get::<TextFont>(root).unwrap().font_size,
        FontSize::Px(12.0)
    );
    let bold = world.get::<Children>(root).unwrap()[1];
    assert_eq!(
        world.get::<TextFont>(bold).unwrap().weight,
        FontWeight::BOLD
    );
}

#[test]
fn arguments_are_chained_in_scenes() {
    let gold = 40;
    let scene = bsn! {
        RichText::literal("{name} has {gold} gold").with("name", "[b]Ada[/b]").with("gold", gold + 2)
    };
    let mut app = app();
    let root = app.world_mut().spawn_scene(scene).unwrap().id();
    let expected = RichText::literal("{name} has {gold} gold")
        .with("name", "[b]Ada[/b]")
        .with("gold", 42);
    assert_eq!(app.world().get::<RichText>(root), Some(&expected));
    app.update();
    // The string argument is escaped: its brackets are text.
    assert_eq!(texts(&app, root), ["[b]Ada[/b] has 42 gold"]);
}

#[test]
fn a_queued_scene_is_composed_on_the_frame_it_is_applied() {
    let mut app = app();
    app.add_systems(Update, |mut commands: Commands, mut done: Local<bool>| {
        if !*done {
            *done = true;
            commands.queue_spawn_scene(bsn! { Story RichText::literal("[b]now[/b]") });
        }
    });
    // The scene is applied once its patch is resolved, a frame or two later; the text is
    // composed on that very frame (`SpawnScene` runs before `PostUpdate`).
    for _ in 0..5 {
        app.update();
        let mut stories = app.world_mut().query_filtered::<Entity, With<Story>>();
        if let Ok(root) = stories.single(app.world()) {
            assert!(
                app.world()
                    .get::<RichTextState>(root)
                    .unwrap()
                    .is_composed()
            );
            assert_eq!(texts(&app, root), ["now"]);
            return;
        }
    }
    panic!("the queued scene was never applied");
}

fn line(key: &str) -> impl Scene {
    let key = key.to_owned();
    bsn! {
        RichText::key(key)
        TextFont { font_size: FontSize::Px(20.0) }
        Reveal
    }
}

#[test]
fn included_scenes_are_patched() {
    let mut app = app();
    let root = app
        .world_mut()
        .spawn_scene(bsn! {
            @line("greeting")
            TextFont { font_size: FontSize::Px(30.0) }
            Reveal { speed: 45.0 }
        })
        .unwrap()
        .id();
    let world = app.world();
    assert_eq!(
        world.get::<RichText>(root),
        Some(&RichText::key("greeting"))
    );
    assert_eq!(
        world.get::<TextFont>(root).unwrap().font_size,
        FontSize::Px(30.0)
    );
    assert_eq!(world.get::<Reveal>(root).unwrap().speed, 45.0);
}

#[test]
fn observers_of_a_scene_receive_text_events() {
    let mut app = app();
    let root = app
        .world_mut()
        .spawn_scene(bsn! {
            RichText::literal("[term=iron]iron[/term]")
            Reveal::per_second(100.0)
            on(|event: On<TagClicked>, mut log: ResMut<Log>| {
                log.0.push(format!("clicked {}", event.name));
            })
            on(|_: On<RevealFinished>, mut log: ResMut<Log>| {
                log.0.push("finished".into());
            })
        })
        .unwrap()
        .id();
    for _ in 0..4 {
        app.update();
    }
    app.world_mut().trigger(TagClicked {
        entity: root,
        info: TagInfo {
            name: "term_click".into(),
            ..default()
        },
        pointer: Vec2::ZERO,
    });
    assert_eq!(
        app.world().resource::<Log>().0,
        ["finished", "clicked term_click"]
    );
}

#[test]
fn defaults() {
    assert_eq!(RichText::default(), RichText::literal(""));
    assert_eq!(Reveal::default().speed, Reveal::DEFAULT_SPEED);

    let mut app = app();
    let root = app.world_mut().spawn_scene(bsn! { RichText }).unwrap().id();
    app.update();
    assert!(texts(&app, root).is_empty());
}

#[test]
fn with_ignores_texts_without_arguments() {
    assert_eq!(RichText::plain("x").with("n", 1), RichText::plain("x"));
}
