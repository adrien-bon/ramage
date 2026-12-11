//! ramage with `bevy_nested_tooltips`: rich text (`RichText::literal`) whose terms open
//! tooltips that nest, lock and highlight other nodes.
//!
//! ```sh
//! cargo run -p nested-tooltips
//! ```
//!
//! The bridge is two custom tags. Their look is declared in `assets/ui/tags.jsonc`, their
//! behavior written in Rust here: `[tip=iron]iron[/tip]` puts bevy_nested_tooltips'
//! `TooltipTermLink` on the span, `[hl=market]market board[/hl]` its `TooltipHighlightLink`. The tooltips themselves are
//! written with the same markup and converted by `ramage_bevy::core::parse`.
//!
//! Hover an underlined term; its tooltip has terms of its own. A tooltip closes when the
//! pointer leaves it: middle click it to lock it, then explore its terms (or drag it). `M`: open
//! tooltips on hover or on middle click.

use std::time::Duration;

use bevy::{
    asset::{AssetPlugin, io::AssetSourceBuilder},
    ecs::template::template,
    platform::collections::HashMap,
    prelude::*,
    scene::bsn,
};
use bevy_nested_tooltips::{TooltipReference, prelude::*};
use ramage_bevy::{core::parse, prelude::*};

fn main() {
    App::new()
        // `shared://`: the fonts and icon images of every example, in `examples/shared/`.
        // Registered before `AssetPlugin`.
        .register_asset_source(
            "shared",
            AssetSourceBuilder::platform_default(
                concat!(env!("CARGO_MANIFEST_DIR"), "/../shared"),
                None,
            ),
        )
        .add_plugins((
            DefaultPlugins.set(AssetPlugin {
                // This example's assets, wherever the binary is started from.
                file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
                ..default()
            }),
            RamagePlugin::default()
                .tags("ui/tags.jsonc")
                .fonts("ui/fonts.jsonc")
                .icons("ui/icons.jsonc"),
            NestedTooltipPlugin,
        ))
        // `[tip=key]…[/tip]`: hovering the span opens the tooltip `key` of the `TooltipMap`.
        .register_tag_behavior("tip", |args| {
            let key = value_of(args);
            Box::new(bsn! { template(move |_| Ok(TooltipTermLink::new(&key))) })
        })
        // `[hl=key]…[/hl]`: hovering the span highlights the nodes with `TooltipHighlight(key)`.
        .register_tag_behavior("hl", |args| {
            let key = value_of(args);
            Box::new(bsn! { template(move |_| Ok(TooltipHighlightLink(key.clone()))) })
        })
        .insert_resource(TooltipConfiguration {
            activation_method: hover(),
            ..default()
        })
        .insert_resource(TooltipReference::new(Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            padding: UiRect::all(px(12)),
            border: UiRect::all(px(2)),
            // A definite width: Bevy 0.20.1 can measure a text one line short when its
            // container only has a `max_width`.
            width: px(380),
            ..default()
        }))
        .insert_resource(tooltips())
        .add_systems(Startup, setup)
        .add_systems(Update, (toggle_activation, show_mode))
        .add_observer(style_tooltip)
        .add_observer(lock)
        .add_observer(unlock)
        .add_observer(highlight)
        .add_observer(unhighlight)
        .run();
}

// The same colors as the `tip` and `hl` tags of the tag sheet.
const TERM: Color = Color::srgb(0.5, 0.7, 1.0);
const HIGHLIGHT: Color = Color::srgb(0.85, 0.65, 0.13);
const PANEL: Color = Color::srgb(0.1, 0.1, 0.13);
const PANEL_BORDER: Color = Color::srgb(0.25, 0.25, 0.3);
const TOOLTIP: Color = Color::srgb(0.14, 0.14, 0.21);
const TOOLTIP_BORDER: Color = Color::srgb(0.35, 0.35, 0.5);

fn value_of(args: &TagArgs) -> String {
    args.value().map(ToString::to_string).unwrap_or_default()
}

fn hover() -> ActivationMethod {
    ActivationMethod::Hover {
        time: Duration::from_millis(400),
    }
}

/// Builds a tooltip from ramage markup: `[tip=key]text[/tip]` becomes a nested term,
/// `[hl=key]text[/hl]` a highlight link, anything else plain text.
fn tooltip(title: &str, markup: &str) -> TooltipsData {
    let marked = parse(markup).expect("valid tooltip markup");
    let mut content = Vec::new();
    let plain = |content: &mut Vec<TooltipsContent>, from: usize, to: usize| {
        if from < to {
            let text = &marked.text()[marked.byte_offset(from)..marked.byte_offset(to)];
            content.push(TooltipsContent::String(text.to_owned()));
        }
    };
    let mut cursor = 0;
    let mut links: Vec<_> = marked
        .attributes()
        .iter()
        .filter(|a| a.name == "tip" || a.name == "hl")
        .collect();
    links.sort_by_key(|a| a.position);
    for link in links {
        if link.position < cursor {
            continue; // Overlapping links: keep the first one.
        }
        plain(&mut content, cursor, link.position);
        let key = link.value().map(ToString::to_string).unwrap_or_default();
        let detail = TooltipsContentDetail::with_alias(key, marked.covered_text(link));
        content.push(if link.name == "tip" {
            TooltipsContent::Term(detail)
        } else {
            TooltipsContent::Highlight(detail)
        });
        cursor = link.end();
    }
    plain(&mut content, cursor, marked.grapheme_count());
    TooltipsData::new(title, content)
}

fn tooltips() -> TooltipMap {
    let entries = [
        (
            "iron",
            "Iron",
            "Smelted from mountain ore, bought by [tip=smiths]smiths[/tip] and armies. Its \
             price is on the [hl=market]market board[/hl].",
        ),
        (
            "smiths",
            "Smiths",
            "They turn [tip=iron]iron[/tip] into tools and blades. Every smith belongs to the \
             [tip=guild]guild[/tip].",
        ),
        (
            "guild",
            "Smiths' guild",
            "Sets the [tip=iron]iron[/tip] quotas and taxes every sale: the dues come out of \
             your [hl=purse]purse[/hl].",
        ),
        (
            "roads",
            "Northern roads",
            "The only way to the [tip=mines]mountain mines[/tip]. Bandits make every trip \
             riskier.",
        ),
        (
            "mines",
            "Mountain mines",
            "Where the [tip=iron]iron[/tip] comes from. Closed since the war; the \
             [tip=roads]roads[/tip] are watched.",
        ),
    ];
    let mut map = TooltipMap {
        map: HashMap::default(),
    };
    for (key, title, markup) in entries {
        map.insert(key.into(), tooltip(title, markup));
    }
    map
}

#[derive(Component)]
struct Mode;

/// Font handles for the tooltips, which bevy_nested_tooltips builds from plain text spans.
#[derive(Resource)]
struct TooltipFonts {
    regular: Handle<Font>,
    bold: Handle<Font>,
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(TooltipFonts {
        regular: assets.load("shared://fonts/DejaVuSans.ttf"),
        bold: assets.load("shared://fonts/DejaVuSans-Bold.ttf"),
    });
    commands.spawn(Camera2d);
    let paragraph = |text: &str| (RichText::literal(text), TextFont::from_font_size(22.0));
    commands
        .spawn(Node {
            column_gap: px(28),
            padding: UiRect::all(px(28)),
            ..default()
        })
        .with_children(|parent| {
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(16),
                    width: px(640),
                    ..default()
                })
                .with_children(|column| {
                    column.spawn((
                        RichText::literal("[b]Nested tooltips[/b]"),
                        TextFont::from_font_size(28.0),
                    ));
                    column.spawn(paragraph(
                        "The [icon=iron/] [tip=iron]iron[/tip] price keeps rising: the army buys \
                         everything, and the [tip=roads]northern roads[/tip] are not safe \
                         anymore.",
                    ));
                    column.spawn(paragraph(
                        "The [tip=guild][b]smiths' guild[/b][/tip] blames the war. Check the \
                         [hl=market]market board[/hl] and your [icon=gold/] [hl=purse]purse[/hl] \
                         before you buy.",
                    ));
                    column.spawn((
                        RichText::literal(
                            "[small]Hover an [u]underlined[/u] term: its tooltip has terms too. \
                             A tooltip closes when the pointer leaves it: middle click it to \
                             lock it, then explore its terms, or drag it. Hovering a \
                             [gold]gold[/gold] word highlights a panel.[/small]",
                        ),
                        TextFont::from_font_size(22.0),
                        TextColor(Color::srgb(0.65, 0.65, 0.65)),
                    ));
                    column.spawn((
                        Mode,
                        RichText::literal(""),
                        TextFont::from_font_size(18.0),
                        TextColor(Color::srgb(0.65, 0.65, 0.65)),
                    ));
                });
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(20),
                    width: px(300),
                    ..default()
                })
                .with_children(|column| {
                    panel(
                        column,
                        "market",
                        "[b]Market board[/b]\n[icon=iron/] Iron [red]+18%[/red]\n[icon=wheat/] Wheat \
                         [green]-3%[/green]",
                    );
                    panel(
                        column,
                        "purse",
                        "[b]Purse[/b]\n[icon=gold/] [gold]42[/gold] gold\n[small]Guild dues: \
                         [red]-5[/red] a week[/small]",
                    );
                });
        });
}

/// A panel that tooltips may highlight, by `key`.
fn panel(parent: &mut ChildSpawnerCommands, key: &str, text: &str) {
    parent
        .spawn((
            Node {
                padding: UiRect::all(px(14)),
                border: UiRect::all(px(2)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(PANEL_BORDER),
            TooltipHighlight(vec![key.to_owned()]),
        ))
        .with_child((RichText::literal(text), TextFont::from_font_size(20.0)));
}

/// bevy_nested_tooltips is headless: the look of a tooltip is set when it spawns.
fn style_tooltip(
    spawned: On<TooltipSpawned>,
    parts: TooltipEntitiesParam,
    fonts: Res<TooltipFonts>,
    mut commands: Commands,
) {
    let Some(parts) = parts.tooltip_child_entities(spawned.entity) else {
        return;
    };
    commands
        .entity(spawned.entity)
        .insert((BackgroundColor(TOOLTIP), BorderColor::all(TOOLTIP_BORDER)));
    let font = |handle: &Handle<Font>, size: f32| TextFont {
        font: handle.clone().into(),
        font_size: FontSize::Px(size),
        ..default()
    };
    commands
        .entity(parts.title_text)
        .insert((font(&fonts.bold, 19.0), TextColor(HIGHLIGHT)));
    commands
        .entity(parts.tooltip_text_node)
        .insert(font(&fonts.regular, 17.0));
    for &span in &parts.string_texts {
        commands.entity(span).insert(font(&fonts.regular, 17.0));
    }
    for &span in &parts.term_texts {
        commands
            .entity(span)
            .insert((font(&fonts.regular, 17.0), TextColor(TERM), Underline));
    }
    for &span in &parts.highlight_texts {
        commands
            .entity(span)
            .insert((font(&fonts.regular, 17.0), TextColor(HIGHLIGHT)));
    }
}

/// A locked tooltip stays until clicked again: a gold border says so.
fn lock(add: On<Add<TooltipLocked>>, mut borders: Query<&mut BorderColor>) {
    if let Ok(mut border) = borders.get_mut(add.entity) {
        *border = BorderColor::all(HIGHLIGHT);
    }
}

fn unlock(remove: On<Remove<TooltipLocked>>, mut borders: Query<&mut BorderColor>) {
    if let Ok(mut border) = borders.get_mut(remove.entity) {
        *border = BorderColor::all(TOOLTIP_BORDER);
    }
}

fn highlight(
    add: On<Add<TooltipHighlighting>>,
    mut panels: Query<(&mut BorderColor, &mut BackgroundColor)>,
) {
    if let Ok((mut border, mut background)) = panels.get_mut(add.entity) {
        *border = BorderColor::all(HIGHLIGHT);
        background.0 = Color::srgb(0.2, 0.17, 0.08);
    }
}

fn unhighlight(
    remove: On<Remove<TooltipHighlighting>>,
    mut panels: Query<(&mut BorderColor, &mut BackgroundColor)>,
) {
    if let Ok((mut border, mut background)) = panels.get_mut(remove.entity) {
        *border = BorderColor::all(PANEL_BORDER);
        background.0 = PANEL;
    }
}

fn toggle_activation(keys: Res<ButtonInput<KeyCode>>, mut config: ResMut<TooltipConfiguration>) {
    if keys.just_pressed(KeyCode::KeyM) {
        config.activation_method = match config.activation_method {
            ActivationMethod::Hover { .. } => ActivationMethod::MiddleMouse,
            ActivationMethod::MiddleMouse => hover(),
        };
    }
}

fn show_mode(config: Res<TooltipConfiguration>, mut text: Single<&mut RichText, With<Mode>>) {
    if config.is_changed() {
        let mode = match config.activation_method {
            ActivationMethod::Hover { .. } => "on hover",
            ActivationMethod::MiddleMouse => "on middle click",
        };
        **text = RichText::literal(format!("[b]M[/b]: switch. Tooltips open [b]{mode}[/b]."));
    }
}
