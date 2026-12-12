//! Fluent and Yarn Spinner together, as in a game: the interface (a market board) comes from
//! Fluent, the dialogue from Yarn, both share one tag sheet, one language and one tooltip.
//! The tooltip of a term is a localized Fluent message, whether the term is in the interface
//! or in a dialogue line. The dialogue box is in `dialogue.rs`, made to be copied and adapted.
//!
//! ```sh
//! cargo run -p yarn
//! ```
//!
//! `L`: English / French, for the interface and the dialogue at once. `Space` / click:
//! dialogue, `1` / `2`: choose, `R`: talk to the merchant again, `↑` / `↓`: crates of wheat.

use bevy::{
    asset::{AssetPlugin, io::AssetSourceBuilder},
    prelude::*,
};
use bevy_yarnspinner::prelude::*;
use ramage_bevy::prelude::*;
use ramage_fluent::RamageFluentPlugin;
use ramage_yarn::RamageYarnPlugin;

mod dialogue;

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
            YarnSpinnerPlugin::with_yarn_source(YarnFileSource::file("dialogue/merchant.yarn"))
                .with_localizations(Localizations {
                    base_localization: "en".into(),
                    translations: vec![
                        Localization::with_language("fr")
                            .with_strings_file("dialogue/merchant-fr.csv"),
                    ],
                })
                .with_development_file_generation(DevelopmentFileGeneration::None),
            RamagePlugin::default()
                .tags("ui/tags.jsonc")
                .fonts("ui/fonts.jsonc")
                .icons("ui/icons.jsonc"),
            // Interface strings.
            RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
            // The dialogue language follows the same `Locale`.
            RamageYarnPlugin,
            // The dialogue box.
            dialogue::DialoguePlugin,
        ))
        // Records the README's GIFs when SHOWCASE is set (see tools/showcase); does nothing otherwise.
        .add_plugins(showcase::ShowcasePlugin)
        .insert_resource(Locale::new("en"))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (spawn_runner.run_if(resource_added::<YarnProject>), keys),
        )
        .add_observer(show_tooltip)
        .add_observer(hide_tooltip)
        .run();
}

#[derive(Component)]
struct Stock(u32);

#[derive(Component)]
struct Tooltip;

#[derive(Component)]
struct TooltipText;

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let font = || TextFont::from_font_size(22.0);
    commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                margin: UiRect::all(px(24)),
                padding: UiRect::all(px(18)),
                width: px(760),
                ..default()
            },
            BackgroundColor(Color::srgb(0.11, 0.11, 0.14)),
        ))
        .with_children(|board| {
            board.spawn((RichText::key("hud-title"), TextFont::from_font_size(28.0)));
            board.spawn((
                RichText::key_with("hud-purse", Args::new().with("gold", 42)),
                font(),
            ));
            board.spawn((
                RichText::key_with("iron-price", Args::new().with("pct", 18)),
                font(),
            ));
            board.spawn((
                RichText::key_with(
                    "iron-price-breakdown",
                    Args::new().with("military", 12).with("roads", 6),
                ),
                font(),
            ));
            board.spawn((
                Stock(3),
                RichText::key_with("stock", Args::new().with("count", 3)),
                font(),
            ));
            board.spawn((
                RichText::key("hud-help"),
                font(),
                TextColor(Color::srgb(0.6, 0.6, 0.6)),
            ));
        });
    commands
        .spawn((
            Tooltip,
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::all(px(10)),
                max_width: px(380),
                ..default()
            },
            BackgroundColor(Color::srgba(0.16, 0.16, 0.24, 0.97)),
            Visibility::Hidden,
            GlobalZIndex(10),
            Pickable::IGNORE,
        ))
        .with_child((
            TooltipText,
            RichText::key("tooltip-iron_price"),
            TextFont::from_font_size(18.0),
            Pickable::IGNORE,
        ));
}

fn spawn_runner(mut commands: Commands, project: Res<YarnProject>) {
    let mut runner = project.create_dialogue_runner(&mut commands);
    runner.start_node("Merchant");
    commands.spawn(runner);
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut locale: ResMut<Locale>,
    mut runners: Query<&mut DialogueRunner>,
    mut stock: Single<(&mut Stock, &mut RichText)>,
) {
    if keys.just_pressed(KeyCode::KeyL) {
        *locale = match locale.language.as_str() {
            "en" => Locale::new("fr").with_fallback("en"),
            _ => Locale::new("en"),
        };
    }
    if keys.just_pressed(KeyCode::KeyR) {
        for mut runner in &mut runners {
            if runner.is_running() {
                runner.stop();
            }
            runner.start_node("Merchant");
        }
    }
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

/// One tooltip for every term, in the interface or in the dialogue: the Fluent message
/// `tooltip-<term>`, in the active language.
fn show_tooltip(
    event: On<TagHovered>,
    windows: Query<&Window>,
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
    // Under the term, or above it in the lower half of the screen (the dialogue).
    let height = windows.iter().next().map_or(720.0, |w| w.height());
    node.left = px(anchor.min.x);
    if anchor.max.y < height / 2.0 {
        node.top = px(anchor.max.y + 6.0);
        node.bottom = Val::Auto;
    } else {
        node.top = Val::Auto;
        node.bottom = px(height - anchor.min.y + 6.0);
    }
    **visibility = Visibility::Visible;
    **text = RichText::key(format!("tooltip-{term}"));
}

fn hide_tooltip(event: On<TagUnhovered>, mut tooltip: Single<&mut Visibility, With<Tooltip>>) {
    if event.name == "term_hover" {
        **tooltip = Visibility::Hidden;
    }
}
