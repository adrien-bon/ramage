//! Typewriter effect with `Reveal`: text appears character by character, icons count as one
//! character, `[pause=…/]` waits, underlines and highlights grow with the text.
//!
//! ```sh
//! cargo run -p typewriter
//! ```
//!
//! `Space`: show everything (skip), or start over once finished. `↑` / `↓`: speed.

use bevy::{
    asset::{AssetPlugin, io::AssetSourceBuilder},
    prelude::*,
};
use ramage_bevy::prelude::*;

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
        ))
        // Records the README's GIFs when SHOWCASE is set (see tools/showcase); does nothing otherwise.
        .add_plugins(showcase::ShowcasePlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, (controls, show_status))
        .add_observer(finished)
        .run();
}

const STORY: &str = "Well…[pause=0.8/] the [icon=iron/] [term=iron_price]iron[/term] price rises \
     again. [pause=0.4/]The army buys [u]every ingot[/u] it can find, and the \
     [mark]northern roads[/mark] are closed.[pause=0.6/] [icon=wheat/] Wheat is next, \
     they say. [pause=1.0/][b][gold]Buy now.[/gold][/b]";

#[derive(Component)]
struct Story;

#[derive(Component)]
struct Status;

/// How many times the reveal finished.
#[derive(Component, Default)]
struct Finished(u32);

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(20),
            padding: UiRect::all(px(32)),
            width: px(760),
            ..default()
        })
        .with_children(|parent| {
            parent.spawn((
                RichText::literal("[b]Typewriter[/b]"),
                TextFont::from_font_size(28.0),
            ));
            parent.spawn((
                Story,
                RichText::literal(STORY),
                TextFont::from_font_size(26.0),
                Reveal::per_second(25.0),
                Finished::default(),
            ));
            parent.spawn((
                Status,
                RichText::literal(""),
                TextFont::from_font_size(18.0),
                TextColor(Color::srgb(0.6, 0.6, 0.6)),
            ));
        });
}

fn controls(keys: Res<ButtonInput<KeyCode>>, mut reveal: Single<&mut Reveal, With<Story>>) {
    if keys.just_pressed(KeyCode::Space) {
        if reveal.is_finished() {
            reveal.restart();
        } else {
            reveal.skip();
        }
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        reveal.speed = (reveal.speed * 1.5).min(400.0);
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        reveal.speed = (reveal.speed / 1.5).max(2.0);
    }
}

fn finished(event: On<RevealFinished>, mut counts: Query<&mut Finished>) {
    if let Ok(mut count) = counts.get_mut(event.entity) {
        count.0 += 1;
    }
}

fn show_status(
    story: Single<(&Reveal, &Finished), With<Story>>,
    mut status: Single<&mut RichText, (With<Status>, Without<Story>)>,
) {
    let (reveal, finished) = *story;
    let state = if reveal.is_finished() {
        "finished: [b]Space[/b] to start over".to_owned()
    } else {
        format!("revealing ({} shown): [b]Space[/b] to skip", reveal.shown())
    };
    let text = RichText::literal(format!(
        "{state}\n[b]↑[/b] [b]↓[/b] speed: {:.0} per second   RevealFinished × {}",
        reveal.speed, finished.0
    ));
    if **status != text {
        **status = text;
    }
}
