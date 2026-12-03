//! Interactive tags: hover a term to get a tooltip (itself rich text), click a link, watch the
//! cursor change. Every `TagEvent` is listed on the right.
//!
//! ```sh
//! cargo run -p interactive
//! ```
//!
//! What a tag does is data: in `assets/ui/tags_base.ron`, `term` emits `term_hover` and
//! `term_click` with the help cursor, `link` emits `link_click` with the pointer cursor. The
//! game decides what the events mean.

use bevy::{asset::AssetPlugin, prelude::*};
use ramage_bevy::{core::escape, prelude::*};

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(AssetPlugin {
                // The workspace's assets, wherever the binary is started from.
                file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
                ..default()
            }),
            RamagePlugin::default()
                .tags("ui/tags.ron")
                .fonts("ui/fonts.ron")
                .icons("ui/icons.ron"),
        ))
        .init_resource::<EventLog>()
        .add_systems(Startup, setup)
        .add_systems(Update, show_log)
        .add_observer(tooltip)
        .add_observer(links)
        .add_observer(log_events)
        .run();
}

/// Tooltip text of each term, by the term's value.
fn tooltip_text(term: &str) -> Option<&'static str> {
    Some(match term {
        "iron_price" => "[b]Iron[/b]: used by smiths and armies. Its price follows the war.",
        "road_danger" => "[b]Roads[/b]: bandits make every trip [red]riskier[/red].",
        "wheat" => "[b]Wheat[/b][icon=wheat/]: bread for the town, sold by the crate.",
        _ => return None,
    })
}

#[derive(Component)]
struct Tooltip;

#[derive(Component)]
struct TooltipText;

#[derive(Component)]
struct LogText;

#[derive(Component)]
struct Status;

#[derive(Resource, Default)]
struct EventLog(Vec<String>);

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let paragraph = |text: &str| (RichText::literal(text), TextFont::from_font_size(22.0));
    commands
        .spawn(Node {
            width: percent(100),
            column_gap: px(24),
            padding: UiRect::all(px(28)),
            ..default()
        })
        .with_children(|parent| {
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(16),
                    width: px(620),
                    ..default()
                })
                .with_children(|column| {
                    column.spawn((
                        RichText::literal("[b]Hover the terms, click the links[/b]"),
                        TextFont::from_font_size(28.0),
                    ));
                    column.spawn(paragraph(
                        "The [term=iron_price]iron[/term] price keeps rising[icon=iron/]: \
                         the army buys everything, and the [term=road_danger]roads[/term] \
                         are not safe anymore.",
                    ));
                    column.spawn(paragraph(
                        "A term can hold an icon: [term=wheat]wheat [icon=wheat/][/term] \
                         (hover the icon too). A long term wraps over two lines and keeps \
                         one tooltip: [term=road_danger]the roads leading north to the \
                         mountain mines[/term].",
                    ));
                    column.spawn(paragraph(
                        "Links: [link=ledger]open the ledger[/link] or \
                         [link=map]look at the map[/link].",
                    ));
                    column.spawn((
                        Status,
                        RichText::literal("[small]No link clicked yet.[/small]"),
                        TextFont::from_font_size(22.0),
                        TextColor(Color::srgb(0.7, 0.7, 0.7)),
                    ));
                });
            parent
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8),
                        padding: UiRect::all(px(12)),
                        width: px(440),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.1, 0.1, 0.13)),
                ))
                .with_children(|log| {
                    log.spawn((
                        RichText::literal("[b]Tag events[/b]"),
                        TextFont::from_font_size(20.0),
                    ));
                    log.spawn((
                        LogText,
                        RichText::literal(""),
                        TextFont::from_font_size(16.0),
                    ));
                });
        });
    commands
        .spawn((
            Tooltip,
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::all(px(10)),
                max_width: px(360),
                ..default()
            },
            BackgroundColor(Color::srgba(0.16, 0.16, 0.24, 0.97)),
            Visibility::Hidden,
            GlobalZIndex(10),
            Pickable::IGNORE,
        ))
        .with_child((
            TooltipText,
            RichText::literal(""),
            TextFont::from_font_size(18.0),
            Pickable::IGNORE,
        ));
}

/// Shows a rich tooltip under the hovered term, anchored on the term's rectangles.
fn tooltip(
    event: On<TagEvent>,
    mut tooltip: Single<(&mut Node, &mut Visibility), With<Tooltip>>,
    mut text: Single<&mut RichText, With<TooltipText>>,
) {
    if event.name != "term_hover" {
        return;
    }
    let (node, visibility) = &mut *tooltip;
    match event.kind {
        TagEventKind::Hover => {
            let (Some(anchor), Some(content)) = (
                event.anchor(),
                event.value.as_deref().and_then(tooltip_text),
            ) else {
                return;
            };
            node.left = px(anchor.min.x);
            node.top = px(anchor.max.y + 6.0);
            **visibility = Visibility::Visible;
            **text = RichText::literal(content);
        }
        TagEventKind::Unhover => **visibility = Visibility::Hidden,
        TagEventKind::Click => {}
    }
}

/// What a link does is up to the game: here, a status line.
fn links(event: On<TagEvent>, mut status: Single<&mut RichText, With<Status>>) {
    if event.kind == TagEventKind::Click && event.name == "link_click" {
        let target = event.value.as_deref().unwrap_or("?");
        **status = RichText::literal(format!(
            "[small]You clicked the link to [b]{}[/b].[/small]",
            escape(target)
        ));
    }
}

fn log_events(event: On<TagEvent>, mut log: ResMut<EventLog>) {
    let line = format!(
        "{:?} [b]{}[/b] on \\[{}={}\\]",
        event.kind,
        escape(&event.name),
        escape(&event.tag),
        escape(event.value.as_deref().unwrap_or(""))
    );
    log.0.push(line);
    let excess = log.0.len().saturating_sub(14);
    log.0.drain(..excess);
}

fn show_log(log: Res<EventLog>, mut text: Single<&mut RichText, With<LogText>>) {
    if log.is_changed() {
        **text = RichText::literal(log.0.join("\n"));
    }
}
