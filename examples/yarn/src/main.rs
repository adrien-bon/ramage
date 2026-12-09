//! A Yarn Spinner dialogue shown by ramage (`ramage-yarn`): Yarn runs and translates the
//! dialogue, ramage displays it with the same tags as the interface. Terms show a tooltip,
//! the icon and the pause are part of the lines.
//!
//! ```sh
//! cargo run -p yarn
//! ```
//!
//! `Space` or a click: show the whole line, then continue. `1` / `2` or a click: choose.
//! `L`: English / French (Yarn string tables; from the next line on). `R`: start over.

use bevy::{
    asset::{AssetPlugin, io::AssetSourceBuilder},
    prelude::*,
};
use bevy_yarnspinner::prelude::*;
use ramage_bevy::prelude::*;
use ramage_yarn::RamageYarnPlugin;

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
                // The `.yarn` file is in English; French comes from a Yarn string table.
                .with_localizations(Localizations {
                    base_localization: "en".into(),
                    translations: vec![
                        Localization::with_language("fr")
                            .with_strings_file("dialogue/merchant-fr.csv"),
                    ],
                })
                // In debug builds, Yarn would otherwise rewrite the dialogue files.
                .with_development_file_generation(DevelopmentFileGeneration::None),
            RamagePlugin::default()
                .tags("ui/tags.jsonc")
                .fonts("ui/fonts.jsonc")
                .icons("ui/icons.jsonc"),
            RamageYarnPlugin,
        ))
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
struct Tooltip;

#[derive(Component)]
struct TooltipText;

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        RichText::literal(
            "[small][b]Space[/b]: next   [b]1[/b] [b]2[/b]: choose   [b]L[/b]: language   \
             [b]R[/b]: start over   hover the [u]terms[/u][/small]",
        ),
        TextFont::from_font_size(22.0),
        TextColor(Color::srgb(0.6, 0.6, 0.6)),
        Node {
            margin: UiRect::all(px(24)),
            ..default()
        },
    ));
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
            RichText::literal(""),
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
) {
    if keys.just_pressed(KeyCode::KeyL) {
        *locale = Locale::new(if locale.language == "en" { "fr" } else { "en" });
    }
    if keys.just_pressed(KeyCode::KeyR) {
        for mut runner in &mut runners {
            if runner.is_running() {
                runner.stop();
            }
            runner.start_node("Merchant");
        }
    }
}

/// Tooltip text of each term (no localization crate here: English only).
fn tooltip_text(term: &str) -> &'static str {
    match term {
        "iron_price" => "[b]Iron[/b]: used by smiths and armies. Its price follows the war.",
        "road_danger" => "[b]Roads[/b]: bandits make every trip [red]riskier[/red].",
        _ => "[small]No entry.[/small]",
    }
}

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
    // Above the term: the dialogue box is at the bottom of the screen.
    let height = windows.iter().next().map_or(720.0, |w| w.height());
    node.left = px(anchor.min.x);
    node.bottom = px(height - anchor.min.y + 6.0);
    **visibility = Visibility::Visible;
    **text = RichText::literal(tooltip_text(term));
}

fn hide_tooltip(event: On<TagUnhovered>, mut tooltip: Single<&mut Visibility, With<Tooltip>>) {
    if event.name == "term_hover" {
        **tooltip = Visibility::Hidden;
    }
}
