//! Localized rich text with Fluent: press `L` to switch between English and French, the up
//! and down arrows to change the number of crates (plural rules).
//!
//! ```sh
//! cargo run -p ramage-fluent --example fluent
//! ```
//!
//! The player's name contains markup (`[b]Mallory[/b]`): it is shown as written, never bold.
//! Editing `assets/locales/*/ui.ftl` while the example runs updates the texts.

use bevy::{asset::AssetPlugin, prelude::*};
use ramage_bevy::prelude::*;
use ramage_fluent::RamageFluentPlugin;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(AssetPlugin {
                // Examples run from the crate directory; the assets are at the workspace root.
                file_path: "../../assets".into(),
                ..default()
            }),
            RamagePlugin::default()
                .tags("ui/tags.ron")
                .fonts("ui/fonts.ron")
                .icons("ui/icons.ron"),
            RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
        ))
        .insert_resource(Locale::new("en"))
        .add_systems(Startup, setup)
        .add_systems(Update, (switch_language, change_stock))
        .run();
}

/// The text showing the stock, whose `count` argument changes.
#[derive(Component)]
struct Stock;

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let text = |rich: RichText| (rich, TextFont::from_font_size(24.0));
    commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(16),
            padding: UiRect::all(px(32)),
            // A definite width: see the `basic` example of ramage-bevy.
            width: px(760),
            ..default()
        })
        .with_children(|parent| {
            parent.spawn(text(
                RichText::key("greeting")
                    .arg("name", "[b]Mallory[/b]")
                    .arg("gold", 42),
            ));
            parent.spawn(text(RichText::key("iron-price").arg("pct", 18)));
            parent.spawn(text(
                RichText::key("iron-price-breakdown")
                    .arg("military", 12)
                    .arg("roads", 6),
            ));
            parent.spawn(text(RichText::key("iron-price-breakdown.tooltip")));
            parent.spawn((text(RichText::key("stock").arg("count", 1)), Stock));
            parent.spawn((
                RichText::literal("[small][b]L[/b]: language, [b]↑[/b] [b]↓[/b]: crates[/small]"),
                TextFont::from_font_size(24.0),
                TextColor(Color::srgb(0.6, 0.6, 0.6)),
            ));
        });
}

fn switch_language(keys: Res<ButtonInput<KeyCode>>, mut locale: ResMut<Locale>) {
    if keys.just_pressed(KeyCode::KeyL) {
        *locale = match locale.language.as_str() {
            "en" => Locale::new("fr").with_fallback("en"),
            _ => Locale::new("en"),
        };
        info!("language: {}", locale.language);
    }
}

fn change_stock(
    keys: Res<ButtonInput<KeyCode>>,
    mut count: Local<Option<u32>>,
    mut stock: Single<&mut RichText, With<Stock>>,
) {
    let current = count.get_or_insert(1);
    let next = if keys.just_pressed(KeyCode::ArrowUp) {
        *current + 1
    } else if keys.just_pressed(KeyCode::ArrowDown) {
        current.saturating_sub(1)
    } else {
        return;
    };
    *current = next;
    stock.set_arg("count", next);
}
