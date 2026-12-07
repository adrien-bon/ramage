//! Composition and tag events, headless.

use bevy::{
    asset::AssetPlugin,
    camera::NormalizedRenderTarget,
    picking::{
        backend::HitData,
        events::{Pointer, PointerClick},
        hover::HoverMap,
        pointer::{Location, PointerButton, PointerId},
    },
    platform::collections::HashMap,
    prelude::*,
    scene::ScenePlugin,
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon},
};
use ramage_bevy::{
    RamageAssets, RamagePlugin, RichSpan, RichText, RichTextState, TagEvent, TagEventKind,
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
    "pause": Custom(behavior: "pause"),
    "mark": Custom(behavior: "mark"),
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
        RamagePlugin::default(),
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
    app.insert_resource(RamageAssets {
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
    let handle = app.world().resource::<RamageAssets>().tags.clone().unwrap();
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

/// Simulates the mouse over `entities`, and returns the events received.
fn hover(app: &mut App, entities: &[Entity]) -> Vec<TagEventKind> {
    let hits = entities
        .iter()
        .map(|e| (*e, HitData::new(Entity::PLACEHOLDER, 0.0, None, None)))
        .collect();
    let mut map = HashMap::default();
    map.insert(PointerId::Mouse, hits);
    app.insert_resource(HoverMap(map));
    app.update();
    received(app)
}

fn received(app: &mut App) -> Vec<TagEventKind> {
    std::mem::take(&mut app.world_mut().resource_mut::<Received>().0)
        .into_iter()
        .map(|(kind, ..)| kind)
        .collect()
}

fn spawn(app: &mut App, text: &str) -> Entity {
    let root = app.world_mut().spawn(RichText::literal(text)).id();
    app.update();
    root
}

#[test]
fn recomposes_when_the_base_style_changes() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "plain");
    app.world_mut().get_mut::<TextColor>(root).unwrap().0 = Color::BLACK;
    app.update();
    let span = spans(&mut app, root)[0];
    assert_eq!(app.world().get::<TextColor>(span).unwrap().0, Color::BLACK);
    app.world_mut().get_mut::<TextFont>(root).unwrap().font_size = FontSize::Px(33.0);
    app.update();
    let span = spans(&mut app, root)[0];
    assert_eq!(
        app.world().get::<TextFont>(span).unwrap().font_size,
        FontSize::Px(33.0)
    );
}

#[test]
fn despawning_a_hovered_text_emits_unhover() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "[term=a]x[/term]");
    let span = spans(&mut app, root)[0];
    assert_eq!(hover(&mut app, &[span]), [TagEventKind::Hover]);
    app.insert_resource(HoverMap::default());
    app.world_mut().entity_mut(root).despawn();
    app.update();
    assert_eq!(received(&mut app), [TagEventKind::Unhover]);
}

#[test]
fn removing_rich_text_emits_unhover_and_removes_the_spans() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "[term=a]x[/term]");
    let span = spans(&mut app, root)[0];
    let on_entity = app.world_mut().spawn_empty().id();
    app.world_mut()
        .entity_mut(root)
        .observe(move |event: On<TagEvent>, mut commands: Commands| {
            if event.kind == TagEventKind::Unhover {
                commands.entity(on_entity).insert(Name::new("unhovered"));
            }
        });
    assert_eq!(hover(&mut app, &[span]), [TagEventKind::Hover]);
    app.insert_resource(HoverMap::default());
    app.world_mut().entity_mut(root).remove::<RichText>();
    app.update();
    assert_eq!(received(&mut app), [TagEventKind::Unhover]);
    assert!(app.world().get::<Name>(on_entity).is_some());
    assert!(spans(&mut app, root).is_empty());
    // It can come back.
    app.world_mut()
        .entity_mut(root)
        .insert(RichText::literal("again"));
    app.update();
    assert_eq!(spans(&mut app, root).len(), 1);
}

#[test]
fn an_unchanged_text_keeps_its_spans() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "same");
    let before = spans(&mut app, root);
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("same");
    app.update();
    assert_eq!(spans(&mut app, root), before);
}

#[test]
fn recomposing_keeps_an_identical_zone_hovered() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "1 [term=a]x[/term]");
    let span = spans(&mut app, root)[1];
    assert_eq!(hover(&mut app, &[span]), [TagEventKind::Hover]);
    *app.world_mut().get_mut::<RichText>(root).unwrap() =
        RichText::literal("2 [term=b]y[/term] [term=a]x[/term]");
    app.update();
    assert_eq!(received(&mut app), []);
    let span = spans(&mut app, root)[3];
    assert_eq!(hover(&mut app, &[span]), []);
    // Gone from the new text: left.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("[term=b]y[/term]");
    app.insert_resource(HoverMap::default());
    app.update();
    assert_eq!(received(&mut app), [TagEventKind::Unhover]);
}

fn click(app: &mut App, entity: Entity, button: PointerButton) -> Vec<TagEventKind> {
    let location = Location {
        target: NormalizedRenderTarget::None {
            width: 100,
            height: 100,
        },
        position: Vec2::ZERO,
    };
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: Pointer::new(PointerId::Mouse, location),
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: std::time::Duration::ZERO,
        count: 1,
    });
    app.update();
    received(app)
}

#[test]
fn only_the_primary_button_clicks() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "[term=a]x[/term]");
    let span = spans(&mut app, root)[0];
    assert_eq!(click(&mut app, span, PointerButton::Secondary), []);
    assert_eq!(click(&mut app, span, PointerButton::Middle), []);
    assert_eq!(
        click(&mut app, span, PointerButton::Primary),
        [TagEventKind::Click]
    );
}

#[test]
fn the_innermost_tag_sets_the_cursor() {
    let mut app = app(r##"(tags: {
            "out": Wrapper(cursor: Help),
            "in": Wrapper(cursor: Pointer),
        })"##);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let root = spawn(&mut app, "[out]a [in]b[/in][/out]");
    let span = spans(&mut app, root)[1];
    hover(&mut app, &[span]);
    assert_eq!(
        app.world().get::<CursorIcon>(window),
        Some(&CursorIcon::from(SystemCursorIcon::Pointer))
    );
}

#[test]
fn custom_tags_can_be_styled_and_interactive() {
    let mut app = app(r##"(tags: {
            "tip": Custom(
                behavior: "mark",
                style: (color: "#ff0000", underline: true),
                on_hover: Emit("tip_hover"),
                on_click: Emit("tip_click"),
            ),
            "plain": Custom(behavior: "mark"),
        })"##);
    let root = spawn(&mut app, "[tip]a[/tip] [plain]b[/plain]");
    let spans = spans(&mut app, root);
    let world = app.world();
    assert_eq!(
        world.get::<TextColor>(spans[0]).unwrap().0,
        Color::srgb_u8(255, 0, 0)
    );
    assert!(world.get::<Underline>(spans[0]).is_some());
    // The behavior is applied as well.
    assert!(world.get::<Marked>(spans[0]).is_some());
    assert!(world.get::<RichSpan>(spans[0]).unwrap().is_interactive());
    // Without events or cursor, a custom tag does not make its text interactive.
    assert!(world.get::<Marked>(spans[2]).is_some());
    assert!(!world.get::<RichSpan>(spans[2]).unwrap().is_interactive());

    assert_eq!(hover(&mut app, &[spans[0]]), [TagEventKind::Hover]);
    assert_eq!(
        click(&mut app, spans[0], PointerButton::Primary),
        [TagEventKind::Click]
    );
}

#[test]
fn invalid_style_values_are_ignored_not_fatal() {
    let mut app = app(r##"(tags: {
            "bad": Style(color: "red", font: Variant("heavy"), underline: true),
        })"##);
    let root = spawn(&mut app, "[bad]x[/bad]");
    let span = spans(&mut app, root)[0];
    let world = app.world();
    // The other properties of the tag still apply.
    assert!(world.get::<Underline>(span).is_some());
    assert_eq!(world.get::<TextColor>(span).unwrap().0, Color::WHITE);
    assert_eq!(
        world.get::<TextFont>(span).unwrap().weight,
        FontWeight::NORMAL
    );
}
