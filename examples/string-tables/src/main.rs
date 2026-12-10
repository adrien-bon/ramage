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

#[derive(Component)]
struct LanguageLabel;

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let font = || TextFont::from_font_size(24.0);
    commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(16),
            padding: UiRect::all(px(32)),
            width: px(760),
            ..default()
        })
        .with_children(|parent| {
            parent.spawn((LanguageLabel, RichText::literal(""), font()));
            // A key and its arguments; the string comes from the active language's table.
            parent.spawn((
                RichText::key_with("iron-price", Args::new().with("pct", 18)),
                font(),
            ));
            // String arguments are escaped: the brackets of this name are shown as is.
            parent.spawn((
                RichText::key_with("greeting", Args::new().with("name", "[b]Mallory[/b]")),
                font(),
            ));
            parent.spawn((RichText::key("menu-quit"), font()));
            // A key no table has: the key itself is shown (and a warning logged once).
            parent.spawn((RichText::key("missing-key"), font()));
            parent.spawn((
                RichText::literal("[small][b]L[/b]: next language[/small]"),
                font(),
                TextColor(Color::srgb(0.6, 0.6, 0.6)),
            ));
        });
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
