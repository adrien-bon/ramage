//! A Yarn Spinner dialogue shown with gildtext: terms with a tooltip, an icon, a pause, and
//! clickable options. `Space` (or a click) shows the whole line, then continues; `1` / `2`
//! choose; `L` switches between English and French (from the next line on).
//!
//! ```sh
//! cargo run -p gildtext-yarn --example dialogue
//! ```

use bevy::{asset::AssetPlugin, prelude::*};
use bevy_yarnspinner::prelude::*;
use gildtext::prelude::*;
use gildtext_yarn::GildTextYarnPlugin;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(AssetPlugin {
                // Examples run from the crate directory; the assets are at the workspace root.
                file_path: "../../assets".into(),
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
                // Yarn would otherwise rewrite the dialogue files in debug builds.
                .with_development_file_generation(DevelopmentFileGeneration::None),
            GildTextPlugin::default()
                .tags("ui/tags.ron")
                .fonts("ui/fonts.ron")
                .icons("ui/icons.ron"),
            GildTextYarnPlugin,
        ))
        .insert_resource(Locale::new("en"))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                start_dialogue.run_if(resource_added::<YarnProject>),
                switch_language,
            ),
        )
        .add_observer(tooltip)
        .run();
}

#[derive(Component)]
struct Tooltip;

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        RichText::literal(
            "[small][b]Space[/b]: next   [b]1[/b] [b]2[/b]: choose   [b]L[/b]: language[/small]",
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
                padding: UiRect::all(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.15, 0.15, 0.22, 0.97)),
            Visibility::Hidden,
            GlobalZIndex(10),
            Pickable::IGNORE,
        ))
        .with_child((
            Text::default(),
            TextFont::from_font_size(18.0),
            Pickable::IGNORE,
        ));
}

fn start_dialogue(mut commands: Commands, project: Res<YarnProject>) {
    let mut runner = project.create_dialogue_runner(&mut commands);
    runner.start_node("Merchant");
    commands.spawn(runner);
}

fn switch_language(keys: Res<ButtonInput<KeyCode>>, mut locale: ResMut<Locale>) {
    if keys.just_pressed(KeyCode::KeyL) {
        *locale = Locale::new(if locale.language == "en" { "fr" } else { "en" });
    }
}

/// The same tooltip as in the interface: anchored under the hovered term.
fn tooltip(
    event: On<TagEvent>,
    mut tooltip: Single<(&mut Node, &mut Visibility, &Children), With<Tooltip>>,
    mut texts: Query<&mut Text>,
) {
    let (node, visibility, children) = &mut *tooltip;
    match (event.kind, event.name.as_str()) {
        (TagEventKind::Hover, "term_hover") => {
            let Some(anchor) = event.anchor() else {
                return;
            };
            node.left = px(anchor.min.x);
            node.top = px(anchor.min.y - 40.0);
            **visibility = Visibility::Visible;
            if let Ok(mut text) = texts.get_mut(children[0]) {
                text.0 = format!("About {}", event.value.as_deref().unwrap_or("this"));
            }
        }
        (TagEventKind::Unhover, "term_hover") => **visibility = Visibility::Hidden,
        _ => {}
    }
}
