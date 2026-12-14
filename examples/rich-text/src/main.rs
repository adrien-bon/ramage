//! Rich text written in the code (`RichText::literal`), no localization: styles, fonts,
//! sizes, colors, decorations, inline icons (animated, tinted), escaping of untrusted values
//! and tag behaviors.
//!
//! ```sh
//! cargo run -p rich-text
//! ```
//!
//! Every tag is defined in `assets/ui/tags_base.jsonc` and `assets/ui/tags.jsonc`, fonts in
//! `assets/ui/fonts.jsonc`, icons in `assets/ui/icons.jsonc`. Edit them while the example runs:
//! the text changes without recompiling.

use bevy::{
    asset::{AssetPlugin, io::AssetSourceBuilder},
    ecs::change_detection::Tick,
    prelude::*,
    text::{ComputedTextBlock, PositionedGlyph, TextLayoutInfo},
    ui::UiSystems,
};
use ramage_bevy::{RichSpan, core::escape, prelude::*};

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
        // Tag behaviors: `"pulse": { "span": { "behavior": "pulse" } }` in the tag sheet, Rust
        // behavior here. The simplest form inserts a bundle on the spans of the tag...
        .register_tag_bundle("pulse", |args| Pulse {
            speed: args.num("speed", 3.0),
        })
        // ...the reference form applies a scene patch written with `bsn!`.
        .register_tag_behavior("shake", |args| {
            let amplitude = args.num("amp", 1.5);
            Box::new(bsn! { Shake { amplitude: {amplitude} } })
        })
        .add_systems(Startup, setup)
        .add_systems(Update, (pulse, track_shaking_texts))
        .add_systems(PostUpdate, shake.after(UiSystems::PostLayout))
        .run();
}

/// A name typed by a player: it may contain brackets.
const PLAYER_NAME: &str = "[b]Mallory[/b] the \\ sly";

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let sections: Vec<(&str, String)> = vec![
        (
            "Styles",
            "[b]Bold[/b], [u]underlined[/u], [s]struck[/s], [mark]highlighted[/mark], \
             [gold]gold[/gold], [red]red[/red], [green]green[/green], and \
             [b][u][gold]all at once[/gold][/u][/b]."
                .into(),
        ),
        (
            "Sizes",
            "Sizes are relative: [small]small (0.8 em)[/small], normal, and nested \
             [small]small [small]smaller[/small][/small]."
                .into(),
        ),
        (
            "Overlapping tags",
            "Tags may overlap: [b]bold [gold]bold gold[/b] gold only[/gold].".into(),
        ),
        (
            "Inline icons",
            "[icon=iron/] Iron, [icon=gold/] Gold and [icon=wheat/] Wheat (a tile cut from an \
             atlas). Icons follow the text size: [small]small [icon=iron/] iron[/small]."
                .into(),
        ),
        (
            "Animated and tinted icons",
            "A spinning [icon=coin/] Coin (atlas frames at 8 fps), and an icon tinted with the \
             text color, hover style included: [link][icon=ingot/] hover me[/link]."
                .into(),
        ),
        (
            "Escaping",
            format!(
                "Untrusted values are escaped before insertion: hello, {}! Literal brackets: \
                 \\[b\\] and a backslash \\\\.",
                escape(PLAYER_NAME)
            ),
        ),
        (
            "Tag behaviors",
            "Behaviors written in Rust, used from data: [pulse speed=4]pulsing[/pulse] and \
             [shake amp=2]shaking[/shake] text."
                .into(),
        ),
    ];
    let sections: Vec<_> = sections
        .into_iter()
        .map(|(title, text)| section(title, text))
        .collect();
    commands.spawn_scene(bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::all(px(24)),
            // A definite width: Bevy 0.20.1 can measure a text one line short when its
            // container only has a `max_width`.
            width: px(820),
        }
        Children [
            RichText::literal("[b]ramage[/b]: rich text from data")
            TextFont { font_size: FontSize::Px(30.0) }
            --
            {sections}
            --
            RichText::literal(
                "[small]Edit [u]assets/ui/tags.jsonc[/u] (colors) or \
                 [u]assets/ui/tags_base.jsonc[/u] (styles) while this runs.[/small]"
            )
            TextFont { font_size: FontSize::Px(22.0) }
            TextColor(Color::srgb(0.6, 0.6, 0.6))
            Node { margin: UiRect::top(px(10)) }
        ]
    });
}

/// A section: its title, then its text.
fn section(title: &str, text: String) -> impl Scene {
    let title = format!("[small][gold]{}[/gold][/small]", escape(title));
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            margin: UiRect::top(px(6)),
        }
        Children [
            RichText::literal(title)
            TextFont { font_size: FontSize::Px(20.0) }
            --
            RichText::literal(text)
            TextFont { font_size: FontSize::Px(22.0) }
        ]
    }
}

/// `[pulse]`: the span's alpha oscillates. Changing a color does not lay the text out again.
#[derive(Component, Default, Clone)]
struct Pulse {
    speed: f32,
}

fn pulse(time: Res<Time>, mut spans: Query<(&Pulse, &mut TextColor)>) {
    for (pulse, mut color) in &mut spans {
        color
            .0
            .set_alpha(0.55 + 0.45 * (time.elapsed_secs() * pulse.speed).sin());
    }
}

/// `[shake]`: the glyphs of the span jitter. Glyph positions are moved after the layout, so
/// the text is never laid out again.
#[derive(Component, Default, Clone)]
struct Shake {
    amplitude: f32,
}

/// Glyph positions of a text as laid out, and the tick of our last write (to tell our own
/// writes apart from a new layout). Captured on the first run too, since the component may be
/// added after the layout.
#[derive(Component, Default)]
struct GlyphOrigins(Vec<PositionedGlyph>, Option<Tick>);

fn track_shaking_texts(
    mut commands: Commands,
    spans: Query<&RichSpan, Added<Shake>>,
    tracked: Query<(), With<GlyphOrigins>>,
) {
    for span in &spans {
        if !tracked.contains(span.root) {
            commands.entity(span.root).insert(GlyphOrigins::default());
        }
    }
}

fn shake(
    time: Res<Time>,
    shaking: Query<&Shake>,
    mut texts: Query<(&ComputedTextBlock, &mut TextLayoutInfo, &mut GlyphOrigins)>,
) {
    let t = time.elapsed_secs();
    for (block, mut info, mut origins) in &mut texts {
        let relaid = info.is_changed() && Some(info.last_changed()) != origins.1;
        if origins.1.is_none() || relaid {
            origins.0 = info.glyphs.clone();
        }
        let amplitudes: Vec<f32> = block
            .entities()
            .iter()
            .map(|e| shaking.get(e.entity).map_or(0.0, |s| s.amplitude))
            .collect();
        if origins.0.len() != info.glyphs.len() {
            continue;
        }
        for (i, (glyph, origin)) in info.glyphs.iter_mut().zip(&origins.0).enumerate() {
            let amplitude = amplitudes
                .get(glyph.section_index as usize)
                .copied()
                .unwrap_or(0.0);
            if amplitude > 0.0 {
                let phase = t * 30.0 + i as f32 * 1.7;
                glyph.position =
                    origin.position + amplitude * Vec2::new(phase.sin(), (phase * 1.3).cos());
            }
        }
        origins.1 = Some(info.last_changed());
    }
}
