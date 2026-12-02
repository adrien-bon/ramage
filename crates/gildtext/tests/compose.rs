//! Composition and tag events, headless.

use bevy::{
    asset::AssetPlugin,
    picking::{backend::HitData, hover::HoverMap, pointer::PointerId},
    platform::collections::HashMap,
    prelude::*,
    scene::ScenePlugin,
};
use gildtext::{
    GildTextAssets, GildTextPlugin, RichSpan, RichText, RichTextState, TagEvent, TagEventKind,
    assets::TagSheetAsset,
    core::assets::{TagSheet, from_ron},
    prelude::*,
};

const SHEET: &str = r##"(
  tags: {
    "b":    Style(font: Variant("bold")),
    "gold": Style(color: "#d4a017", size: Em(2.0)),
    "u":    Style(underline: true),
    "term": Wrapper(
      style: (color: "#0000ff"),
      on_hover: Emit("term_hover"),
      on_click: Emit("term_click"),
      cursor: Help,
    ),
    "pause": Custom("pause"),
    "mark": Custom("mark"),
  },
)"##;

#[derive(Resource, Default)]
struct Received(Vec<(TagEventKind, String, Option<String>)>);

#[derive(Component, Default, Clone)]
struct Marked {
    level: f32,
}

fn app(sheet: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ScenePlugin,
        GildTextPlugin::default(),
    ))
    .register_tag_behavior("mark", |args| {
        let level = args.num("level", 1.0);
        Box::new(bsn! { Marked { level: {level} } })
    })
    .init_resource::<Received>()
    .add_observer(|event: On<TagEvent>, mut received: ResMut<Received>| {
        received
            .0
            .push((event.kind, event.name.clone(), event.value.clone()));
    });
    let sheet: TagSheet = from_ron(sheet).expect("valid sheet");
    let handle = app
        .world_mut()
        .resource_mut::<Assets<TagSheetAsset>>()
        .add(TagSheetAsset(sheet));
    app.insert_resource(GildTextAssets {
        tags: Some(handle),
        ..default()
    });
    app
}

fn spans(app: &mut App, root: Entity) -> Vec<Entity> {
    app.world()
        .get::<Children>(root)
        .map(|c| c.to_vec())
        .unwrap_or_default()
}

fn text_of(app: &App, span: Entity) -> String {
    app.world().get::<TextSpan>(span).unwrap().0.clone()
}

#[test]
fn composes_spans_with_styles() {
    let mut app = app(SHEET);
    let root = app
        .world_mut()
        .spawn((
            RichText::literal("Hello [b]bold [gold]rich[/gold][/b] [u]world[/u]"),
            TextFont::from_font_size(10.0),
        ))
        .id();
    app.update();

    let spans = spans(&mut app, root);
    let texts: Vec<String> = spans.iter().map(|s| text_of(&app, *s)).collect();
    assert_eq!(texts, ["Hello ", "bold ", "rich", " ", "world"]);

    let world = app.world();
    assert_eq!(
        world.get::<TextFont>(spans[0]).unwrap().weight,
        FontWeight::NORMAL
    );
    assert_eq!(
        world.get::<TextFont>(spans[1]).unwrap().weight,
        FontWeight::BOLD
    );
    let rich = world.get::<TextFont>(spans[2]).unwrap();
    assert_eq!(rich.weight, FontWeight::BOLD);
    assert_eq!(rich.font_size, FontSize::Px(20.0));
    assert_eq!(
        world.get::<TextColor>(spans[2]).unwrap().0,
        Color::srgba_u8(0xd4, 0xa0, 0x17, 0xff)
    );
    assert!(world.get::<Underline>(spans[4]).is_some());
    assert!(world.get::<Underline>(spans[0]).is_none());
    // The root itself has no text of its own.
    assert_eq!(world.get::<Text>(root).unwrap().0, "");
}

#[test]
fn custom_tags_apply_behaviors_and_record_points() {
    let mut app = app(SHEET);
    let root = app
        .world_mut()
        .spawn(RichText::literal(
            "Wait[pause=0.5/] [mark level=3]here[/mark]",
        ))
        .id();
    app.update();

    let spans = spans(&mut app, root);
    let marked = spans
        .iter()
        .find(|s| text_of(&app, **s) == "here")
        .expect("span `here`");
    assert_eq!(app.world().get::<Marked>(*marked).unwrap().level, 3.0);

    let state = app.world().get::<RichTextState>(root).unwrap();
    let points: Vec<(&str, usize)> = state
        .points()
        .iter()
        .map(|p| (p.name.as_str(), p.position))
        .collect();
    assert_eq!(points, [("pause", 4)]);
}

#[test]
fn recomposes_when_the_text_or_the_sheet_changes() {
    let mut app = app(SHEET);
    let root = app
        .world_mut()
        .spawn(RichText::literal("[gold]coin[/gold]"))
        .id();
    app.update();
    let first = spans(&mut app, root);
    assert_eq!(first.len(), 1);

    // Same text, nothing changed: the spans are kept.
    app.update();
    assert_eq!(spans(&mut app, root), first);

    // New text.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("a [b]b[/b]");
    app.update();
    let second = spans(&mut app, root);
    assert_eq!(second.len(), 2);
    assert!(
        app.world().get_entity(first[0]).is_err(),
        "old span despawned"
    );

    // The sheet changes (as on hot reload): `b` becomes red.
    let handle = app
        .world()
        .resource::<GildTextAssets>()
        .tags
        .clone()
        .unwrap();
    let sheet: TagSheet = from_ron(r##"(tags: { "b": Style(color: "#ff0000") })"##).unwrap();
    app.world_mut()
        .resource_mut::<Assets<TagSheetAsset>>()
        .insert(&handle, TagSheetAsset(sheet))
        .unwrap();
    // Asset events are written late in the frame: the text is composed again on the next one.
    app.update();
    app.update();
    let third = spans(&mut app, root);
    assert_ne!(third, second);
    assert_eq!(
        app.world().get::<TextColor>(third[1]).unwrap().0,
        Color::srgb_u8(255, 0, 0)
    );
}

#[test]
fn invalid_markup_is_shown_as_plain_text() {
    let mut app = app(SHEET);
    let root = app
        .world_mut()
        .spawn(RichText::literal("a [b]b[/gold] c"))
        .id();
    app.update();
    let texts: Vec<String> = spans(&mut app, root)
        .iter()
        .map(|s| text_of(&app, *s))
        .collect();
    assert_eq!(texts.concat(), "a [b]b[/gold] c");
}

#[test]
fn hovering_a_term_emits_tag_events() {
    let mut app = app(SHEET);
    let root = app
        .world_mut()
        .spawn(RichText::literal(
            "The [term=iron_price]iron [b]price[/b][/term] rises",
        ))
        .id();
    app.update();

    let spans = spans(&mut app, root);
    let iron = spans[1];
    let price = spans[2];
    assert_eq!(text_of(&app, price), "price");
    assert_eq!(app.world().get::<RichSpan>(price).unwrap().root, root);
    assert_eq!(
        app.world().get::<TextColor>(price).unwrap().0,
        Color::srgb_u8(0, 0, 255)
    );

    let hover = |app: &mut App, entities: &[Entity]| {
        let hits = entities
            .iter()
            .map(|e| (*e, HitData::new(Entity::PLACEHOLDER, 0.0, None, None)))
            .collect();
        let mut map = HashMap::default();
        map.insert(PointerId::Mouse, hits);
        app.insert_resource(HoverMap(map));
        app.update();
        std::mem::take(&mut app.world_mut().resource_mut::<Received>().0)
    };
    let hover_event = |kind| (kind, "term_hover".to_owned(), Some("iron_price".to_owned()));

    assert_eq!(hover(&mut app, &[iron]), [hover_event(TagEventKind::Hover)]);
    // Moving within the term (and over its root): nothing new.
    assert_eq!(hover(&mut app, &[price, root]), []);
    assert_eq!(
        hover(&mut app, &[spans[3]]),
        [hover_event(TagEventKind::Unhover)]
    );
    assert_eq!(
        hover(&mut app, &[price]),
        [hover_event(TagEventKind::Hover)]
    );

    // Recomposing while hovered: the zone goes away.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("plain");
    app.insert_resource(HoverMap::default());
    app.update();
    assert_eq!(
        app.world().resource::<Received>().0,
        [hover_event(TagEventKind::Unhover)]
    );
}
