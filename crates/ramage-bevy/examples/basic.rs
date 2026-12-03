//! Rich text from the example assets: styles, hoverable terms with a tooltip, clickable links,
//! inline icons and a custom tag.
//!
//! ```sh
//! cargo run -p ramage-bevy --example basic
//! ```
//!
//! Hot reload: while it runs, edit `assets/ui/tags.ron` (say, the color of `gold`) or
//! `assets/ui/tags_base.ron` (the style of `term`), and save: the text changes without
//! recompiling.

use bevy::{asset::AssetPlugin, prelude::*};
use ramage_bevy::prelude::*;

// As in Yarn Spinner, a self-closing tag between two spaces eats the second one: attach the
// icon to a word, or add `trimwhitespace=false`.
const LINES: &[&str] = &[
    "Welcome, [b]traveller[/b]. The [term=iron_price]iron[/term] price rises \
     [icon=iron trimwhitespace=false/] [red]+12%[/red] this week.",
    "[term=wheat]Wheat[/term][icon=wheat/] costs [gold]3 gold[/gold][icon=gold/] instead of \
     [s]5[/s] [small](since the harvest)[/small].",
    "Open the [link=ledger]market ledger[/link], or [pulse speed=4]hurry[/pulse]!",
    "[mark]Hot reload:[/mark] edit [u]assets/ui/tags.ron[/u] while this runs.",
];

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
        ))
        .register_tag_behavior("pulse", |args| {
            let speed = args.num("speed", 3.0);
            Box::new(bsn! { Pulse { speed: {speed} } })
        })
        .add_systems(Startup, setup)
        .add_systems(Update, pulse)
        .add_observer(on_tag_event)
        .run();
}

/// The tooltip box.
#[derive(Component)]
struct Tooltip;

/// Custom tag: the span's alpha oscillates.
#[derive(Component, Default, Clone)]
struct Pulse {
    speed: f32,
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(16),
            padding: UiRect::all(px(32)),
            // A definite width: in a column with only a `max_width`, Bevy 0.20.1 can measure
            // a text one line short when it barely fits.
            width: px(720),
            ..default()
        })
        .with_children(|parent| {
            for line in LINES {
                parent.spawn((RichText::literal(*line), TextFont::from_font_size(24.0)));
            }
        });
    commands
        .spawn((
            Tooltip,
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::all(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.1, 0.1, 0.15, 0.95)),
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

fn on_tag_event(
    event: On<TagEvent>,
    mut tooltip: Single<(&mut Node, &mut Visibility, &Children), With<Tooltip>>,
    mut texts: Query<&mut Text>,
) {
    info!(
        "{:?} `{}` on [{}={}] at {:?}",
        event.kind,
        event.name,
        event.tag,
        event.value.as_deref().unwrap_or(""),
        event.anchor()
    );
    let (node, visibility, children) = &mut *tooltip;
    match (event.kind, event.name.as_str()) {
        (TagEventKind::Hover, "term_hover") => {
            let Some(anchor) = event.anchor() else {
                return;
            };
            node.left = px(anchor.min.x);
            node.top = px(anchor.max.y + 4.0);
            **visibility = Visibility::Visible;
            if let Ok(mut text) = texts.get_mut(children[0]) {
                text.0 = format!("About {}", event.value.as_deref().unwrap_or("this term"));
            }
        }
        (TagEventKind::Unhover, "term_hover") => **visibility = Visibility::Hidden,
        _ => {}
    }
}

fn pulse(time: Res<Time>, mut spans: Query<(&Pulse, &mut TextColor)>) {
    for (pulse, mut color) in &mut spans {
        let alpha = 0.55 + 0.45 * (time.elapsed_secs() * pulse.speed).sin();
        color.0.set_alpha(alpha);
    }
}
