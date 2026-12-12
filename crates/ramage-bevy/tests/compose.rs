//! Composition and tag events, headless.

use std::time::Duration;

use bevy::{
    asset::AssetPlugin,
    camera::{ImageRenderTarget, NormalizedRenderTarget},
    picking::{
        backend::HitData,
        events::{Pointer, PointerClick},
        hover::HoverMap,
        pointer::{Location, PointerButton, PointerId, PointerLocation, PointerMap},
    },
    platform::collections::HashMap,
    prelude::*,
    scene::{ScenePlugin, bsn},
    time::TimeUpdateStrategy,
    ui::{ComputedUiRenderTargetInfo, ComputedUiTargetCamera},
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon, WindowRef},
};
use ramage_bevy::{
    AnimatedIcon, Args, RamageAssets, RamagePlugin, RichSpan, RichText, RichTextState, TagClicked,
    TagHovered, TagUnhovered,
    assets::{IconAsset, IconSetAsset, TagSheetAsset},
    core::assets::{IconTint, TagDef, TagSheet, TextStyle, from_jsonc},
    prelude::*,
};

const SHEET: &str = r##"{
  "tags": {
    "b":    { "style": { "font": { "variant": "bold" } } },
    "gold": { "style": { "color": "#d4a017", "size": { "em": 2.0 } } },
    "u":    { "style": { "underline": true } },
    "term": { "span": {
      "style": { "color": "#0000ff" },
      "onHover": { "emit": "term_hover" },
      "onClick": { "emit": "term_click" },
      "cursor": "help"
    } },
    "pause": { "span": { "behavior": "pause" } },
    "mark": { "span": { "behavior": "mark" } }
  }
}"##;

#[derive(Resource, Default)]
struct Received(Vec<(Kind, String, Option<String>)>);

/// Which tag event was received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Hover,
    Unhover,
    Click,
}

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
    .add_observer(|event: On<TagHovered>, mut received: ResMut<Received>| {
        let entry = (Kind::Hover, event.name.clone(), event.value.clone());
        received.0.push(entry);
    })
    .add_observer(|event: On<TagUnhovered>, mut received: ResMut<Received>| {
        let entry = (Kind::Unhover, event.name.clone(), event.value.clone());
        received.0.push(entry);
    })
    .add_observer(|event: On<TagClicked>, mut received: ResMut<Received>| {
        let entry = (Kind::Click, event.name.clone(), event.value.clone());
        received.0.push(entry);
    });
    // The mouse, with a position: picking only hovers what is under a located pointer.
    app.init_resource::<PointerMap>();
    app.world_mut().spawn((
        PointerId::Mouse,
        PointerLocation::new(Location {
            target: NormalizedRenderTarget::None {
                width: 100,
                height: 100,
            },
            position: Vec2::new(10.0, 20.0),
        }),
    ));
    let sheet: TagSheet = from_jsonc(sheet).expect("valid sheet");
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
    // The first span shows the new text: its entity is kept.
    assert_eq!(second[0], first[0]);
    assert_eq!(text_of(&app, second[0]), "a ");

    // The sheet changes (as on hot reload): `b` becomes red.
    let handle = app.world().resource::<RamageAssets>().tags.clone().unwrap();
    let sheet: TagSheet =
        from_jsonc(r##"{ "tags": { "b": { "style": { "color": "#ff0000" } } } }"##).unwrap();
    app.world_mut()
        .resource_mut::<Assets<TagSheetAsset>>()
        .insert(&handle, TagSheetAsset(sheet))
        .unwrap();
    // Asset events are written late in the frame: the text is composed again on the next one.
    app.update();
    app.update();
    let third = spans(&mut app, root);
    assert_eq!(third, second);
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

    assert_eq!(hover(&mut app, &[iron]), [hover_event(Kind::Hover)]);
    // Moving within the term (and over its root): nothing new.
    assert_eq!(hover(&mut app, &[price, root]), []);
    assert_eq!(hover(&mut app, &[spans[3]]), [hover_event(Kind::Unhover)]);
    assert_eq!(hover(&mut app, &[price]), [hover_event(Kind::Hover)]);

    // Recomposing while hovered: the zone goes away.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("plain");
    app.insert_resource(HoverMap::default());
    app.update();
    assert_eq!(
        app.world().resource::<Received>().0,
        [hover_event(Kind::Unhover)]
    );
}

/// Simulates the mouse over `entities`, and returns the events received.
fn hover(app: &mut App, entities: &[Entity]) -> Vec<Kind> {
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

fn received(app: &mut App) -> Vec<Kind> {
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
    assert_eq!(hover(&mut app, &[span]), [Kind::Hover]);
    app.insert_resource(HoverMap::default());
    app.world_mut().entity_mut(root).despawn();
    app.update();
    assert_eq!(received(&mut app), [Kind::Unhover]);
}

#[test]
fn removing_rich_text_emits_unhover_and_removes_the_spans() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "[term=a]x[/term]");
    let span = spans(&mut app, root)[0];
    let on_entity = app.world_mut().spawn_empty().id();
    app.world_mut()
        .entity_mut(root)
        .observe(move |_: On<TagUnhovered>, mut commands: Commands| {
            commands.entity(on_entity).insert(Name::new("unhovered"));
        });
    assert_eq!(hover(&mut app, &[span]), [Kind::Hover]);
    app.insert_resource(HoverMap::default());
    app.world_mut().entity_mut(root).remove::<RichText>();
    app.update();
    assert_eq!(received(&mut app), [Kind::Unhover]);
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
    assert_eq!(hover(&mut app, &[span]), [Kind::Hover]);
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
    assert_eq!(received(&mut app), [Kind::Unhover]);
}

fn click(app: &mut App, entity: Entity, button: PointerButton) -> Vec<Kind> {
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
    assert_eq!(click(&mut app, span, PointerButton::Primary), [Kind::Click]);
}

#[test]
fn the_innermost_tag_sets_the_cursor() {
    let mut app = app(r##"{ "tags": {
            "out": { "span": { "cursor": "help" } },
            "in": { "span": { "cursor": "pointer" } }
        } }"##);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    point_at(&mut app, PointerId::Mouse, window_target(window));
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
    let mut app = app(r##"{ "tags": {
            "tip": { "span": {
                "behavior": "mark",
                "style": { "color": "#ff0000", "underline": true },
                "onHover": { "emit": "tip_hover" },
                "onClick": { "emit": "tip_click" }
            } },
            "plain": { "span": { "behavior": "mark" } }
        } }"##);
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

    assert_eq!(hover(&mut app, &[spans[0]]), [Kind::Hover]);
    assert_eq!(
        click(&mut app, spans[0], PointerButton::Primary),
        [Kind::Click]
    );
}

#[test]
fn invalid_style_values_are_ignored_not_fatal() {
    let mut app = app(r##"{ "tags": {
            "bad": { "style": { "color": "red", "font": { "variant": "heavy" }, "underline": true } }
        } }"##);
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

fn texts(app: &mut App, root: Entity) -> Vec<String> {
    spans(app, root).iter().map(|s| text_of(app, *s)).collect()
}

#[test]
fn plain_texts_show_brackets() {
    let mut app = app(SHEET);
    let root = app
        .world_mut()
        .spawn(RichText::plain("[b]Ada[/b] \\[x]"))
        .id();
    app.update();
    assert_eq!(texts(&mut app, root), ["[b]Ada[/b] \\[x]"]);
    let state = app.world().get::<RichTextState>(root).unwrap();
    assert!(state.marked().attributes().is_empty());
}

#[test]
fn literal_arguments_are_escaped() {
    let mut app = app(SHEET);
    let root = app
        .world_mut()
        .spawn(RichText::literal_with(
            "Hi [b]{name}[/b] {gold} {missing}",
            Args::new().with("name", "[u]Mallory[/u]").with("gold", 42),
        ))
        .id();
    app.update();
    assert_eq!(
        texts(&mut app, root),
        ["Hi ", "[u]Mallory[/u]", " 42 {missing}"]
    );
    // Without arguments, braces are text.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("{name}");
    app.update();
    assert_eq!(texts(&mut app, root), ["{name}"]);
}

fn app_with(plugin: RamagePlugin) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin, plugin));
    app
}

#[test]
fn a_tag_sheet_can_be_written_in_rust() {
    let sheet = TagSheet::default().with(
        "gold",
        TagDef::Style(TextStyle {
            color: Some("#ff0000".into()),
            ..Default::default()
        }),
    );
    let mut app = app_with(RamagePlugin::default().tag_sheet(sheet));
    let root = app
        .world_mut()
        .spawn(RichText::literal("[gold]x[/gold]"))
        .id();
    app.update();
    app.update();
    let span = spans(&mut app, root)[0];
    assert_eq!(
        app.world().get::<TextColor>(span).unwrap().0,
        Color::srgb_u8(255, 0, 0)
    );
}

#[test]
fn without_tags_texts_still_show() {
    // The default plugin loads nothing: no asset to fail on.
    let mut app = app_with(RamagePlugin::default());
    let root = app.world_mut().spawn(RichText::literal("a [b]b[/b]")).id();
    app.update();
    app.update();
    assert!(app.world().resource::<RamageAssets>().tags.is_none());
    assert_eq!(texts(&mut app, root), ["a ", "b"]);
}

#[test]
fn switching_to_a_loaded_sheet_recomposes() {
    let red: TagSheet = from_jsonc(r##"{ "tags": { "c": { "style": { "color": "#ff0000" } } } }"##)
        .expect("valid sheet");
    let blue: TagSheet =
        from_jsonc(r##"{ "tags": { "c": { "style": { "color": "#0000ff" } } } }"##)
            .expect("valid sheet");
    let mut app = app_with(RamagePlugin::default().tag_sheet(red));
    // A second theme, loaded long before it is used.
    let blue = app
        .world_mut()
        .resource_mut::<Assets<TagSheetAsset>>()
        .add(TagSheetAsset(blue));
    let root = app.world_mut().spawn(RichText::literal("[c]x[/c]")).id();
    app.update();
    app.update();
    let color = |app: &mut App| {
        let span = spans(app, root)[0];
        app.world().get::<TextColor>(span).unwrap().0
    };
    assert_eq!(color(&mut app), Color::srgb_u8(255, 0, 0));
    app.world_mut().resource_mut::<RamageAssets>().tags = Some(blue);
    app.update();
    assert_eq!(color(&mut app), Color::srgb_u8(0, 0, 255));
    // Nothing more to do: the revision stays put.
    let revision = app.world().resource::<RamageAssets>().revision;
    app.update();
    app.update();
    assert_eq!(app.world().resource::<RamageAssets>().revision, revision);
}

const LINK_SHEET: &str = r##"{
  "tags": {
    "red":  { "style": { "color": "#ff0000" } },
    "link": { "span": {
      "style": { "color": "#0000ff" },
      "hoverStyle": { "color": "#00ff00", "background": "#111111" },
      "visitedStyle": { "color": "#ff00ff", "underline": true },
      "onClick": { "emit": "link_click" }
    } }
  }
}"##;

const BLUE: Color = Color::srgb(0.0, 0.0, 1.0);
const GREEN: Color = Color::srgb(0.0, 1.0, 0.0);
const MAGENTA: Color = Color::srgb(1.0, 0.0, 1.0);
const RED: Color = Color::srgb(1.0, 0.0, 0.0);

fn color(app: &App, span: Entity) -> Color {
    app.world().get::<TextColor>(span).unwrap().0
}

fn visited(app: &mut App) -> Mut<'_, VisitedTags> {
    app.world_mut().resource_mut::<VisitedTags>()
}

#[test]
fn hover_style_applies_while_hovered() {
    let mut app = app(LINK_SHEET);
    let root = spawn(&mut app, "a [link=x]b [red]c[/red][/link] d");
    let [_, b, c, d] = spans(&mut app, root)[..] else {
        panic!("four spans");
    };
    assert_eq!((color(&app, b), color(&app, c)), (BLUE, RED));
    assert!(app.world().get::<TextBackgroundColor>(b).is_none());

    hover(&mut app, &[b]);
    assert_eq!(color(&app, b), GREEN);
    assert!(app.world().get::<TextBackgroundColor>(b).is_some());
    // A tag inside the link keeps its color, and gets the link's background.
    assert_eq!(color(&app, c), RED);
    assert!(app.world().get::<TextBackgroundColor>(c).is_some());

    hover(&mut app, &[d]);
    assert_eq!((color(&app, b), color(&app, c)), (BLUE, RED));
    assert!(app.world().get::<TextBackgroundColor>(b).is_none());
}

#[test]
fn recomposing_keeps_the_hover_style() {
    let mut app = app(LINK_SHEET);
    let root = spawn(&mut app, "1 [link=x]b[/link]");
    let span = spans(&mut app, root)[1];
    hover(&mut app, &[span]);
    assert_eq!(color(&app, span), GREEN);
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("2 [link=x]b[/link]");
    app.update();
    let span = spans(&mut app, root)[1];
    assert_eq!(color(&app, span), GREEN);
}

#[test]
fn a_kept_span_loses_the_hover_style_of_a_zone_that_is_gone() {
    let mut app = app(LINK_SHEET);
    let root = spawn(&mut app, "1 [link=x]b[/link]");
    let span = spans(&mut app, root)[1];
    hover(&mut app, &[span]);
    assert_eq!(color(&app, span), GREEN);
    // Another link with the same plain look: the span is kept, and the hovered zone is gone.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("1 [link=y]b[/link]");
    app.insert_resource(HoverMap::default());
    app.update();
    assert_eq!(spans(&mut app, root)[1], span);
    assert_eq!(color(&app, span), BLUE);
    assert!(app.world().get::<TextBackgroundColor>(span).is_none());
}

#[test]
fn visited_style_follows_visited_tags() {
    let mut app = app(LINK_SHEET);
    let root = spawn(&mut app, "[link=x]a[/link] [link=y]b[/link]");
    let spans = spans(&mut app, root);
    let (x, y) = (spans[0], spans[2]);
    assert!(app.world().get::<Underline>(x).is_none());

    assert!(visited(&mut app).mark_key("link", "x"));
    app.update();
    assert_eq!((color(&app, x), color(&app, y)), (MAGENTA, BLUE));
    assert!(app.world().get::<Underline>(x).is_some());

    // Hovered and visited: the hover style is on top.
    hover(&mut app, &[x]);
    assert_eq!(color(&app, x), GREEN);
    hover(&mut app, &[]);
    assert_eq!(color(&app, x), MAGENTA);

    assert!(visited(&mut app).unmark_key("link", "x"));
    app.update();
    assert_eq!(color(&app, x), BLUE);
    assert!(app.world().get::<Underline>(x).is_none());
}

#[test]
fn a_new_text_starts_visited() {
    let mut app = app(LINK_SHEET);
    visited(&mut app).mark_key("link", "x");
    let root = spawn(&mut app, "[link=x]a[/link] [link]b[/link]");
    let spans = spans(&mut app, root);
    assert_eq!(
        (color(&app, spans[0]), color(&app, spans[2])),
        (MAGENTA, BLUE)
    );
    // A tag without a value is marked with an empty value.
    visited(&mut app).mark_key("link", "");
    app.update();
    assert_eq!(color(&app, spans[2]), MAGENTA);
}

#[test]
fn clicked_links_can_be_marked_from_the_event() {
    let mut app = app(LINK_SHEET);
    app.add_observer(|event: On<TagClicked>, mut visited: ResMut<VisitedTags>| {
        visited.mark(&event);
    });
    let root = spawn(&mut app, "[link=x]a[/link]");
    let span = spans(&mut app, root)[0];
    assert_eq!(click(&mut app, span, PointerButton::Primary), [Kind::Click]);
    app.update();
    assert!(
        app.world()
            .resource::<VisitedTags>()
            .is_visited_key("link", "x")
    );
    assert_eq!(color(&app, span), MAGENTA);
    let saved: Vec<(String, String)> = app
        .world()
        .resource::<VisitedTags>()
        .iter()
        .map(|(t, v)| (t.to_owned(), v.to_owned()))
        .collect();
    let restored: VisitedTags = saved.into_iter().collect();
    assert_eq!(&restored, app.world().resource::<VisitedTags>());
}

#[test]
fn an_icon_before_a_closing_tag_belongs_to_the_tag() {
    let mut app = app(r##"{ "tags": {
            "icon": { "inline": { "source": "icon" } },
            "term": { "span": { "onHover": { "emit": "term_hover" } } }
        } }"##);
    add_icons(&mut app, [("wheat", IconAsset::from_image(default()))]);
    let root = spawn(
        &mut app,
        "[term=wheat]wheat [icon=wheat/][/term] and [term=iron]iron[/term][icon=wheat/]",
    );
    let spans = spans(&mut app, root);
    let world = app.world();
    let icon_inside = spans[1];
    let icon_after = spans[4];
    assert!(world.get::<RichSpan>(icon_inside).unwrap().is_interactive());
    assert!(!world.get::<RichSpan>(icon_after).unwrap().is_interactive());

    assert_eq!(hover(&mut app, &[icon_inside]), [Kind::Hover]);
    assert_eq!(hover(&mut app, &[icon_after]), [Kind::Unhover]);
}

/// Spawns a literal with a `{n}` argument.
fn spawn_with(app: &mut App, text: &str, n: i32) -> Entity {
    let rich = RichText::literal_with(text, Args::new().with("n", n));
    let root = app.world_mut().spawn(rich).id();
    app.update();
    root
}

fn set_n(app: &mut App, root: Entity, n: i32) {
    let mut rich = app.world_mut().get_mut::<RichText>(root).unwrap();
    rich.args_mut().unwrap().set("n", n);
    app.update();
}

#[test]
fn changing_an_argument_keeps_the_spans_and_their_behaviors() {
    let mut app = app(SHEET);
    let root = spawn_with(
        &mut app,
        "Crates: {n} [mark level=2]here[/mark] [b]end[/b]",
        9,
    );
    let before = spans(&mut app, root);
    assert_eq!(before.len(), 4);
    set_n(&mut app, root, 10);
    let after = spans(&mut app, root);
    assert_eq!(after, before);
    assert_eq!(text_of(&app, after[0]), "Crates: 10 ");
    // The behavior's component is still there: the span was not spawned again.
    assert_eq!(app.world().get::<Marked>(after[1]).unwrap().level, 2.0);
}

#[test]
fn a_span_whose_behavior_changes_is_spawned_again_in_place() {
    let mut app = app(SHEET);
    let root = spawn(&mut app, "one two three");
    let before = spans(&mut app, root);
    assert_eq!(before.len(), 1);

    *app.world_mut().get_mut::<RichText>(root).unwrap() =
        RichText::literal("one [mark]two[/mark] three");
    app.update();
    let marked = spans(&mut app, root);
    assert_eq!(texts(&mut app, root), ["one ", "two", " three"]);
    // Same kind, no behavior on either side: kept.
    assert_eq!(marked[0], before[0]);
    assert!(app.world().get::<Marked>(marked[1]).is_some());

    // The tag goes: the middle span loses its behavior, so it is spawned again, in place.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("one [b]two[/b] three");
    app.update();
    let plain = spans(&mut app, root);
    assert_eq!(texts(&mut app, root), ["one ", "two", " three"]);
    assert_eq!(plain[0], marked[0]);
    assert_ne!(plain[1], marked[1]);
    assert!(app.world().get_entity(marked[1]).is_err());
    assert!(app.world().get::<Marked>(plain[1]).is_none());
    assert_eq!(plain[2], marked[2]);
}

#[test]
fn an_image_inserted_in_the_middle_keeps_the_order() {
    let mut app = app(r##"{ "tags": {
            "icon": { "inline": { "source": "icon" } },
            "b": { "style": { "font": { "variant": "bold" } } }
        } }"##);
    add_icons(&mut app, [("wheat", IconAsset::from_image(default()))]);
    let root = spawn(&mut app, "a [b]b[/b] c");
    *app.world_mut().get_mut::<RichText>(root).unwrap() =
        RichText::literal("a [icon=wheat/][b]b[/b] c");
    app.update();
    let spans = spans(&mut app, root);
    assert_eq!(spans.len(), 4);
    let world = app.world();
    assert_eq!(world.get::<TextSpan>(spans[0]).unwrap().0, "a ");
    assert!(world.get::<InlineImage>(spans[1]).is_some());
    assert_eq!(world.get::<TextSpan>(spans[2]).unwrap().0, "b");
    assert_eq!(world.get::<TextSpan>(spans[3]).unwrap().0, " c");
    // Every span still belongs to the text.
    for span in spans {
        assert_eq!(world.get::<RichSpan>(span).unwrap().root, root);
    }
}

/// Installs an icon set made in Rust.
fn add_icons<const N: usize>(app: &mut App, icons: [(&str, IconAsset); N]) {
    let icons = app
        .world_mut()
        .resource_mut::<Assets<IconSetAsset>>()
        .add(IconSetAsset {
            icons: icons
                .into_iter()
                .map(|(name, icon)| (name.to_owned(), icon))
                .collect(),
            ..default()
        });
    app.world_mut().resource_mut::<RamageAssets>().icons = Some(icons);
}

const ICON_SHEET: &str = r##"{
  "tags": {
    "icon": { "inline": { "source": "icon" } },
    "link": { "span": {
      "style": { "color": "#0000ff" },
      "hoverStyle": { "color": "#00ff00" },
      "onClick": { "emit": "link_click" }
    } }
  }
}"##;

fn image_of(app: &App, span: Entity) -> InlineImage {
    app.world().get::<InlineImage>(span).unwrap().clone()
}

#[test]
fn icons_are_tinted_flipped_and_sized() {
    let mut app = app(ICON_SHEET);
    add_icons(
        &mut app,
        [
            ("plain", IconAsset::from_image(default())),
            (
                "gold",
                IconAsset {
                    tint: Some(IconTint::Color(HexColor::Rgba([255, 0, 0, 255]))),
                    height: Some(ramage_bevy::core::assets::Size::Px(30.0)),
                    flip_x: true,
                    ..IconAsset::from_image(default())
                },
            ),
        ],
    );
    let root = spawn(&mut app, "[icon=plain/][icon=gold/]");
    let spans = spans(&mut app, root);
    let plain = image_of(&app, spans[0]);
    assert_eq!(plain.color, Color::WHITE);
    assert!(!plain.flip_x);
    let gold = image_of(&app, spans[1]);
    assert_eq!(gold.color, RED);
    assert_eq!(gold.height, Some(30.0));
    assert!(gold.flip_x && !gold.flip_y);
}

#[test]
fn a_text_tint_follows_the_text_color_and_hover() {
    let mut app = app(ICON_SHEET);
    let warn = IconAsset {
        tint: Some(IconTint::Text),
        ..IconAsset::from_image(default())
    };
    add_icons(&mut app, [("warn", warn)]);
    let root = spawn(&mut app, "[icon=warn/] [link=x]go [icon=warn/][/link]");
    let spans = spans(&mut app, root);
    let (outside, go, inside) = (spans[0], spans[2], spans[3]);
    // The root's color (white by default), then the link's.
    assert_eq!(image_of(&app, outside).color, Color::WHITE);
    assert_eq!(image_of(&app, inside).color, BLUE);

    hover(&mut app, &[go]);
    assert_eq!(image_of(&app, inside).color, GREEN);
    hover(&mut app, &[outside]);
    assert_eq!(image_of(&app, inside).color, BLUE);
}

#[test]
fn animated_icons_change_frame() {
    let mut app = app(ICON_SHEET);
    // Every frame lasts 0.1 s; the icon shows 5 frames per second.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app.init_asset::<Image>();
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let frames = vec![images.add(Image::default()), images.add(Image::default())];
    let coin = IconAsset {
        frames: frames.clone(),
        fps: 5.0,
        ..default()
    };
    add_icons(&mut app, [("coin", coin)]);
    let root = spawn(&mut app, "[icon=coin/]");
    let image = spans(&mut app, root)[0];
    assert!(app.world().get::<AnimatedIcon>(image).is_some());
    assert_eq!(image_of(&app, image).image, frames[0]);
    let mut shown = Vec::new();
    for _ in 0..6 {
        app.update();
        shown.push(image_of(&app, image).image);
    }
    assert!(shown.contains(&frames[1]), "the second frame shows");
    assert!(shown.contains(&frames[0]), "the animation loops");
    // A recomposition without change keeps the entity and its animation.
    *app.world_mut().get_mut::<RichText>(root).unwrap() = RichText::literal("[icon=coin/]");
    app.update();
    assert_eq!(spans(&mut app, root)[0], image);
}

const VIEWPORT_SHEET: &str = r##"{
  "tags": {
    "small": { "style": { "size": { "em": 0.5 } } },
    "tall":  { "style": { "size": { "vh": 3 } } },
    "icon":  { "inline": { "source": "icon", "height": { "em": 1 } } }
  }
}"##;

/// What the UI computes for a text's camera, set by reflection (its fields are private).
fn render_target(width: u32, height: u32) -> ComputedUiRenderTargetInfo {
    use bevy::reflect::structs::Struct;
    let mut info = ComputedUiRenderTargetInfo::default();
    *info
        .field_mut("physical_size")
        .unwrap()
        .try_downcast_mut::<UVec2>()
        .unwrap() = UVec2::new(width, height);
    info
}

fn font_size(app: &App, span: Entity) -> FontSize {
    app.world().get::<TextFont>(span).unwrap().font_size
}

#[test]
fn viewport_sizes_stay_relative() {
    let mut app = app(VIEWPORT_SHEET);
    let root = app
        .world_mut()
        .spawn((
            RichText::literal("a [small]b[/small] [tall]c[/tall]"),
            TextFont {
                font_size: FontSize::Vw(2.0),
                ..default()
            },
        ))
        .id();
    app.update();
    let spans = spans(&mut app, root);
    assert_eq!(font_size(&app, spans[0]), FontSize::Vw(2.0));
    assert_eq!(font_size(&app, spans[1]), FontSize::Vw(1.0));
    assert_eq!(font_size(&app, spans[3]), FontSize::Vh(3.0));
}

#[test]
fn icons_are_sized_from_the_viewport() {
    let mut app = app(VIEWPORT_SHEET);
    add_icons(&mut app, [("coin", IconAsset::from_image(default()))]);
    let root = app
        .world_mut()
        .spawn((
            RichText::literal("[icon=coin/]"),
            TextFont {
                font_size: FontSize::Vw(2.0),
                ..default()
            },
            render_target(1000, 500),
        ))
        .id();
    app.update();
    let image = spans(&mut app, root)[0];
    // 2 % of 1000 logical pixels.
    assert_eq!(image_of(&app, image).height, Some(20.0));

    // The window grows: the icon follows.
    app.world_mut()
        .entity_mut(root)
        .insert(render_target(2000, 500));
    app.update();
    let image = spans(&mut app, root)[0];
    assert_eq!(image_of(&app, image).height, Some(40.0));
}

fn window_target(window: Entity) -> NormalizedRenderTarget {
    NormalizedRenderTarget::Window(WindowRef::Entity(window).normalize(None).unwrap())
}

/// Puts a pointer (spawned if needed) over `target`.
fn point_at(app: &mut App, id: PointerId, target: NormalizedRenderTarget) {
    let location = PointerLocation::new(Location {
        target,
        position: Vec2::new(10.0, 20.0),
    });
    let world = app.world_mut();
    let existing = world
        .query::<(Entity, &PointerId)>()
        .iter(world)
        .find(|(_, p)| **p == id)
        .map(|(e, _)| e);
    match existing {
        Some(pointer) => {
            world.entity_mut(pointer).insert(location);
        }
        None => {
            world.spawn((id, location));
        }
    }
}

/// Hovers `entities` with `pointer` only.
fn hover_with(app: &mut App, pointer: PointerId, entities: &[Entity]) {
    let hits = entities
        .iter()
        .map(|e| (*e, HitData::new(Entity::PLACEHOLDER, 0.0, None, None)))
        .collect();
    let mut map = HashMap::default();
    map.insert(pointer, hits);
    app.insert_resource(HoverMap(map));
    app.update();
}

const CURSOR_SHEET: &str = r##"{ "tags": { "in": { "span": { "cursor": "pointer" } } } }"##;

#[test]
fn each_window_gets_the_cursor_of_its_own_pointers() {
    let mut app = app(CURSOR_SHEET);
    let main = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let second = app.world_mut().spawn(Window::default()).id();
    point_at(&mut app, PointerId::Mouse, window_target(main));
    let touch = PointerId::Touch(1);
    point_at(&mut app, touch, window_target(second));
    let root = spawn(&mut app, "a [in]b[/in]");
    let span = spans(&mut app, root)[1];

    hover_with(&mut app, touch, &[span]);
    let pointer = CursorIcon::from(SystemCursorIcon::Pointer);
    assert_eq!(app.world().get::<CursorIcon>(second), Some(&pointer));
    assert_eq!(app.world().get::<CursorIcon>(main), None);

    // Leaving restores the second window's cursor.
    hover_with(&mut app, touch, &[]);
    assert_eq!(
        app.world().get::<CursorIcon>(second),
        Some(&CursorIcon::default())
    );
    assert_eq!(app.world().get::<CursorIcon>(main), None);

    // A window closed while overridden is forgotten.
    hover_with(&mut app, touch, &[span]);
    app.world_mut().despawn(second);
    hover_with(&mut app, touch, &[]);
    assert_eq!(app.world().get::<CursorIcon>(main), None);
}

#[test]
fn a_pointer_on_a_texture_sets_no_cursor() {
    let mut app = app(CURSOR_SHEET);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let target = NormalizedRenderTarget::Image(ImageRenderTarget {
        handle: Handle::default(),
        scale_factor: 1.0,
    });
    point_at(&mut app, PointerId::Mouse, target);
    let root = spawn(&mut app, "a [in]b[/in]");
    let span = spans(&mut app, root)[1];
    hover(&mut app, &[span]);
    assert_eq!(app.world().get::<CursorIcon>(window), None);
}

#[test]
fn tag_events_name_the_camera_of_the_text() {
    use bevy::reflect::structs::Struct;
    let mut app = app(SHEET);
    let camera = app.world_mut().spawn_empty().id();
    // What the UI computes from `UiTargetCamera(camera)`, set by reflection (private field).
    let mut computed = ComputedUiTargetCamera::default();
    *computed
        .field_mut("camera")
        .unwrap()
        .try_downcast_mut::<Option<Entity>>()
        .unwrap() = Some(camera);
    app.init_resource::<Cameras>().add_observer(
        |event: On<TagHovered>, mut cameras: ResMut<Cameras>| {
            cameras.0.push(event.camera);
        },
    );
    let root = app
        .world_mut()
        .spawn((RichText::literal("[term=x]a[/term]"), computed))
        .id();
    app.update();
    let span = spans(&mut app, root)[0];
    hover(&mut app, &[span]);
    assert_eq!(app.world().resource::<Cameras>().0, [Some(camera)]);
}

#[derive(Resource, Default)]
struct Cameras(Vec<Option<Entity>>);

/// A font handle that names no file, told apart by its number.
fn font(n: u128) -> Handle<Font> {
    Handle::Uuid(
        bevy::asset::uuid::Uuid::from_u128(n),
        std::marker::PhantomData,
    )
}

#[test]
fn font_overrides_follow_the_language() {
    use ramage_bevy::{
        Locale,
        assets::{FontFaces, FontSetAsset},
    };
    let mut app = app(SHEET);
    let faces = |n| FontFaces {
        regular: font(n),
        bold: None,
        italic: None,
        bold_italic: None,
    };
    let fonts = app
        .world_mut()
        .resource_mut::<Assets<FontSetAsset>>()
        .add(FontSetAsset {
            data: from_jsonc(
                r#"{
                    "aliases": { "body": { "regular": "a.ttf" }, "body_cjk": { "regular": "b.ttf" } },
                    "default": "body",
                    "overrides": { "ja": { "body": "body_cjk" } }
                }"#,
            )
            .unwrap(),
            families: [("body".to_owned(), faces(1)), ("body_cjk".to_owned(), faces(2))]
                .into_iter()
                .collect(),
            fallback: Vec::new(),
        });
    app.world_mut().resource_mut::<RamageAssets>().fonts = Some(fonts);
    let root = spawn(&mut app, "text");
    let face = |app: &mut App| {
        let span = spans(app, root)[0];
        app.world().get::<TextFont>(span).unwrap().font.clone()
    };
    assert_eq!(face(&mut app), FontSource::Handle(font(1)));
    // `ja-JP` uses the overrides written for `ja`.
    app.insert_resource(Locale::new("ja-JP"));
    app.update();
    assert_eq!(face(&mut app), FontSource::Handle(font(2)));
    app.insert_resource(Locale::new("fr"));
    app.update();
    assert_eq!(face(&mut app), FontSource::Handle(font(1)));
}

#[test]
fn components_and_resources_are_reflected() {
    use ramage_bevy::{Locale, Reveal};
    let mut app = app(SHEET);
    let root = spawn(&mut app, "The [b]iron[/b]");
    app.world_mut()
        .entity_mut(root)
        .insert(Reveal::per_second(10.0));
    let registry = app.world().resource::<AppTypeRegistry>().clone();
    let registry = registry.read();
    for type_id in [
        std::any::TypeId::of::<RichText>(),
        std::any::TypeId::of::<RichSpan>(),
        std::any::TypeId::of::<Reveal>(),
        std::any::TypeId::of::<AnimatedIcon>(),
        std::any::TypeId::of::<Locale>(),
        std::any::TypeId::of::<VisitedTags>(),
        std::any::TypeId::of::<RamageAssets>(),
    ] {
        assert!(registry.get(type_id).is_some(), "{type_id:?} is registered");
    }
    // A text can be read and compared through reflection, as inspectors do.
    let reflect = registry
        .get_type_data::<ReflectComponent>(std::any::TypeId::of::<RichText>())
        .unwrap();
    let text = reflect.reflect(app.world().entity(root)).unwrap();
    let expected = RichText::literal("The [b]iron[/b]");
    assert_eq!(text.reflect_partial_eq(&expected), Some(true));
}
