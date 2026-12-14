//! Localized text without Fluent: the `strings-jsonc` feature of ramage-bevy reads simple string
//! tables, `assets/locales/<language>/strings.jsonc` (key → markup, `{name}` for arguments).
//!
//! ```sh
//! cargo run -p string-tables
//! ```
//!
//! `L`: English → French → German (no German table: every key falls back to English).

use bevy::{
    asset::{AssetPlugin, io::AssetSourceBuilder},
    prelude::*,
};
use ramage_bevy::{prelude::*, strings::RamageStringsPlugin};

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
            RamageStringsPlugin::new(["locales/{lang}/strings.jsonc"]),
        ))
        .insert_resource(Locale::new("en"))
        .add_systems(Startup, setup)
        .add_systems(Update, (switch_language, show_language))
        .run();
}

#[derive(Component, Default, Clone)]
struct LanguageLabel;

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn_scene(bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(16),
            padding: UiRect::all(px(32)),
            width: px(760),
        }
        Children [
            LanguageLabel RichText @body()
            --
            // A key and its arguments; the string comes from the active language's table.
            RichText::key("iron-price").with("pct", 18) @body()
            --
            // String arguments are escaped: the brackets of this name are shown as is.
            RichText::key("greeting").with("name", "[b]Mallory[/b]") @body()
            --
            RichText::key("menu-quit") @body()
            --
            // A key no table has: the key itself is shown (and a warning logged once).
            RichText::key("missing-key") @body()
            --
            RichText::literal("[small][b]L[/b]: next language[/small]")
            @body()
            TextColor(Color::srgb(0.6, 0.6, 0.6))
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
            "fr" => Locale::new("de").with_fallback("en"),
            _ => Locale::new("en"),
        };
    }
}

fn show_language(locale: Res<Locale>, mut label: Single<&mut RichText, With<LanguageLabel>>) {
    if locale.is_changed() {
        **label = RichText::literal(format!(
            "[small][gold]Language: [b]{}[/b], fallbacks: {}[/gold][/small]",
            locale.language,
            if locale.fallbacks.is_empty() {
                "none".to_owned()
            } else {
                locale.fallbacks.join(", ")
            }
        ));
    }
}
