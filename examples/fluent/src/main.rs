//! Localized rich text with Fluent (`ramage-fluent`): markup lives in the `.ftl` files,
//! arguments are inserted by Fluent (plural rules included), and tooltips of terms are
//! localized rich texts too.
//!
//! ```sh
//! cargo run -p fluent
//! ```
//!
//! `L`: English / French. `↑` / `↓`: number of crates (plurals). Hover the terms. Edit
//! `assets/locales/*/ui.ftl` while the example runs: the texts follow.

use bevy::{
    asset::{AssetPlugin, io::AssetSourceBuilder},
    prelude::*,
};
use ramage_bevy::prelude::*;
use ramage_fluent::RamageFluentPlugin;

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
            RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
        ))
        // Records the README's GIFs when SHOWCASE is set (see tools/showcase); does nothing otherwise.
        .add_plugins(showcase::ShowcasePlugin)
        .insert_resource(Locale::new("en"))
        .add_systems(Startup, setup)
        .add_systems(Update, (switch_language, change_stock))
        .add_observer(show_tooltip)
        .add_observer(hide_tooltip)
        .run();
}

#[derive(Component, Default, Clone)]
struct Stock(u32);

#[derive(Component, Default, Clone)]
struct Tooltip;

#[derive(Component, Default, Clone)]
struct TooltipText;

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn_scene(bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(16),
            padding: UiRect::all(px(32)),
            width: px(780),
        }
        Children [
            // `{ $name }` is a player's name: escaped, its brackets are shown as written.
            RichText::key("greeting").with("name", "[b]Mallory[/b]").with("gold", 42) @body()
            --
            RichText::key("iron-price").with("pct", 18) @body()
            --
            RichText::key("iron-price-breakdown").with("military", 12).with("roads", 6) @body()
            --
            // A message attribute: `iron-price-breakdown.tooltip`.
            RichText::key("iron-price-breakdown.tooltip") @body()
            --
            // Plural rules: `[one]` / `[other]` in the `.ftl` (in French, 0 is singular).
            Stock(1) RichText::key("stock").with("count", 1) @body()
            --
            RichText::literal(
                "[small][b]L[/b]: language   [b]↑[/b] [b]↓[/b]: crates   hover the \
                 underlined terms[/small]"
            )
            @body()
            TextColor(Color::srgb(0.6, 0.6, 0.6))
        ]
    });
    commands.spawn_scene(bsn! {
        Tooltip
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::all(px(10)),
            max_width: px(380),
        }
        BackgroundColor(Color::srgba(0.16, 0.16, 0.24, 0.97))
        Visibility::Hidden
        GlobalZIndex(10)
        Pickable::IGNORE
        Children [
            TooltipText
            RichText::key("tooltip-iron_price")
            TextFont { font_size: FontSize::Px(18.0) }
            Pickable::IGNORE
        ]
    });
}

/// The style of every line.
fn body() -> impl Scene {
    bsn! { TextFont { font_size: FontSize::Px(24.0) } }
}

fn switch_language(keys: Res<ButtonInput<KeyCode>>, mut locale: ResMut<Locale>) {
    if keys.just_pressed(KeyCode::KeyL) {
        *locale = match locale.language.as_str() {
            "en" => Locale::new("fr").with_fallback("en"),
            _ => Locale::new("en"),
        };
    }
}

fn change_stock(keys: Res<ButtonInput<KeyCode>>, mut stock: Single<(&mut Stock, &mut RichText)>) {
    let (count, text) = &mut *stock;
    let next = if keys.just_pressed(KeyCode::ArrowUp) {
        count.0 + 1
    } else if keys.just_pressed(KeyCode::ArrowDown) {
        count.0.saturating_sub(1)
    } else {
        return;
    };
    count.0 = next;
    if let Some(args) = text.args_mut() {
        args.set("count", next);
    }
}

/// The tooltip of a term is the Fluent message `tooltip-<term>`: localized, with markup.
fn show_tooltip(
    event: On<TagHovered>,
    mut tooltip: Single<(&mut Node, &mut Visibility), With<Tooltip>>,
    mut text: Single<&mut RichText, With<TooltipText>>,
) {
    if event.name != "term_hover" {
        return;
    }
    let (node, visibility) = &mut *tooltip;
    let (Some(anchor), Some(term)) = (event.anchor(), event.value.as_deref()) else {
        return;
    };
    node.left = px(anchor.min.x);
    node.top = px(anchor.max.y + 6.0);
    **visibility = Visibility::Visible;
    **text = RichText::key(format!("tooltip-{term}"));
}

fn hide_tooltip(event: On<TagUnhovered>, mut tooltip: Single<&mut Visibility, With<Tooltip>>) {
    if event.name == "term_hover" {
        **tooltip = Visibility::Hidden;
    }
}
