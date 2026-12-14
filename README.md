# ![ramage](branding/logo.svg)

[![Crates.io](https://img.shields.io/crates/v/ramage-bevy)](https://crates.io/crates/ramage-bevy)
[![docs](https://docs.rs/ramage-bevy/badge.svg)](https://docs.rs/ramage-bevy/)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/adrien-bon/ramage#license)
[![Crates.io](https://img.shields.io/crates/d/ramage-bevy)](https://crates.io/crates/ramage-bevy)
[![Following released Bevy versions](https://img.shields.io/badge/Bevy%20tracking-released%20version-lightblue)](https://bevyengine.org/learn/quick-start/plugin-development/#main-branch-tracking)
[![ci](https://github.com/adrien-bon/ramage/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/adrien-bon/ramage/actions/workflows/ci.yml)

Data-driven rich text for [Bevy](https://bevyengine.org) UI: hoverable and clickable terms, inline icons, fonts and styles declared in JSONC assets, localization through [Fluent](https://projectfluent.org), and [Yarn Spinner](https://yarnspinner.dev) dialogue rendered with the same markup.

```text
The [icon=iron/] [term=iron_price]iron[/term] price rises by [b][gold]+18%[/gold][/b].
```

## The name

*Ramage* (pronounced /ʁa.maʒ/) is a French noun with two meanings:

- **birdsong**: the warbling of birds among the branches;
- **a decorative pattern** of branches, leaves and flowers, as on a fabric "à ramages".

## Showcase

Each animation is recorded from one of the [examples](examples), run with `cargo run -p <name>` (see [`tools/showcase`](tools/showcase) for how they are made).

### Terms, tooltips and links (`interactive`)

Hovered terms light up and show a tooltip, itself rich text; a term can hold an icon or wrap over two lines. Links change the cursor, and keep a visited color once clicked. Every tag event reaches the game.

![Hovering terms and clicking links](media/interactive.gif)

### Progressive reveal (`typewriter`)

`Reveal` shows a text character by character: `[pause=…/]` waits, icons count as one character, underlines and highlights grow with the text.

![A text revealed character by character](media/typewriter.gif)

### Localization with Fluent (`fluent`)

The markup lives in `.ftl` files: Fluent inserts the arguments and picks the plural form, tooltips are localized rich text too.

![Plurals and a language switch](media/localization.gif)

### Yarn Spinner dialogue (`yarn`)

Dialogue lines use the same markup, tag sheet and tooltips as the interface, and follow the same language.

![A dialogue with a merchant](media/dialogue.gif)

### Themes, reloaded while the game runs (`rich-text`)

Styles are data: editing the tag sheet restyles every text, without recompiling.

![Three themes applied in turn](media/themes.gif)

### Nested tooltips (`nested-tooltips`)

Tag behaviors written in Rust drive [`bevy_nested_tooltips`](https://crates.io/crates/bevy_nested_tooltips): tooltips with terms of their own, locked with a middle click, and words that highlight a panel.

![Nested tooltips and a highlighted panel](media/nested-tooltips.gif)

## Getting started

Add Bevy and `ramage-bevy` to your `Cargo.toml`:

```toml
[dependencies]
bevy = "0.20"
ramage-bevy = "0.1"
```

Declare your tags in a tag sheet, `assets/ui/tags.jsonc`:

```jsonc
{
  "tags": {
    "b":    { "style": { "font": { "variant": "bold" } } },
    "gold": { "style": { "color": "#d4a017" } },
    "term": { "span": {
      "style": { "color": "#7fb3ff", "underline": true },
      "hoverStyle": { "color": "#b3d1ff" },
      "cursor": "help"
    } }
  }
}
```

Then add `RamagePlugin` and spawn a `RichText` in a scene, in `src/main.rs`:

```rust
use bevy::prelude::*;
use ramage_bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, RamagePlugin::default().tags("ui/tags.jsonc")))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn_scene(bsn! {
        Node { padding: UiRect::all(px(24)) }
        Children [
            RichText::literal(
                "The [term=iron_price]iron[/term] price rises by [b][gold]+18%[/gold][/b]."
            )
            TextFont { font_size: FontSize::Px(24.0) }
            on(|event: On<TagHovered>| info!("hovered {}", event.name))
        ]
    });
}
```

Run it with `cargo run`: hovering "iron" highlights it and logs the event. With no font file, `[b]` sets the weight of the text's own font; fonts and icons are declared in two more JSONC files, given to `.fonts(…)` and `.icons(…)`. Enable Bevy's `file_watcher` feature to edit the sheet while the game runs. The [guide](#guide) covers the rest, and the [`rich-text`](examples/rich-text/assets) example has a complete asset folder.

## Crates

| Crate | Role | Bevy |
| --- | --- | --- |
| [`ramage-core`](crates/ramage-core) | Markup parser (Yarn Spinner's syntax), marked text, `TextResolver`, asset formats, validation | No |
| [`ramage-bevy`](crates/ramage-bevy) | Bevy plugin: asset loaders, `RichText` component, composition, events | Yes |
| [`ramage-fluent`](crates/ramage-fluent) | Fluent localization (`TextResolver` on `fluent-bundle`) | Yes |
| [`ramage-yarn`](crates/ramage-yarn) | Yarn Spinner integration: line conversion, dialogue language | Yes |
| [`ramage-cli`](crates/ramage-cli) | `ramage check`: validates assets and localized strings in CI (`cargo install ramage-cli`) | No |
| [`ramage-compat-tests`](crates/ramage-compat-tests) | Checks the parser against Yarn Spinner (not published) | No |

## Guide

The guide is the documentation of [`ramage-bevy`](crates/ramage-bevy/README.md), also on docs.rs:

- [Markup](crates/ramage-bevy/README.md#markup): the tag syntax, shared with Yarn Spinner;
- [Declaring tags](crates/ramage-bevy/README.md#declaring-tags): the tag sheet, fonts and icons in JSONC, with editor support;
- [Assets and loaders](crates/ramage-bevy/README.md#assets-and-loaders), and switching themes while the game runs;
- [Texts](crates/ramage-bevy/README.md#texts): `RichText`, arguments, progressive reveal, [texts in `bsn!` scenes](crates/ramage-bevy/README.md#texts-in-scenes);
- [Behaviors](crates/ramage-bevy/README.md#behaviors): tags whose effect is written in Rust;
- [Hover, clicks and tooltips](crates/ramage-bevy/README.md#hover-clicks-and-tooltips), hover and visited styles;
- [Fluent](crates/ramage-bevy/README.md#fluent), [another localization engine](crates/ramage-bevy/README.md#writing-a-localization-adapter) and [Yarn Spinner](crates/ramage-yarn/README.md);
- [Scheduling and performance](crates/ramage-bevy/README.md#scheduling-and-performance): system sets, and what composes a text again;
- [Validation](crates/ramage-bevy/README.md#validation) with `ramage check`.

## Examples

Each example is a standalone binary in [`examples/`](examples), run with `cargo run -p <name>`, presented in [`examples/README.md`](examples/README.md). Each one reads its own `assets/` folder, with only what it uses: edit them while an example runs. The fonts and icon images, which several of them use, live once in [`examples/shared/`](examples/shared), read through a `shared://` asset source.

| Example | Shows |
| --- | --- |
| `rich-text` | Literal markup: styles, sizes, overlapping tags, inline icons, escaping, tag behaviors written in Rust |
| `interactive` | Hovered terms with rich tooltips, links, cursors, every tag event |
| `typewriter` | `Reveal`: progressive display, pauses, skip, speed |
| `nested-tooltips` | `span` tags with Rust behaviors driving [`bevy_nested_tooltips`](https://crates.io/crates/bevy_nested_tooltips): nested, lockable tooltips and highlights |
| `string-tables` | JSONC string tables (`strings-jsonc` feature), language switch and fallback |
| `fluent` | Fluent messages: arguments, plurals, attributes, localized tooltips |
| `yarn` | A Fluent interface and a Yarn dialogue sharing one language and one tooltip, with a dialogue box to copy: speaker, reveal, options |

## Development

The toolchain is pinned in `rust-toolchain.toml`. `just ci` runs what the CI runs: formatting, clippy, the tests and doctests of the whole workspace (the guide's examples included), and `just check-assets`, which runs `ramage check` on every example from the repository:

```sh
cargo run -p ramage-cli -- check examples/rich-text/assets --source shared=examples/shared
```

`just schemas` writes the JSON Schemas of [`schemas/`](schemas) again after a change of an asset format.

## Bevy compatibility

| ramage-bevy | Bevy |
| --- | --- |
| 0.1 | 0.20 |

## AI disclaimer

This project is developed with the help of an LLM-based coding agent, which assists in writing both the code and the documentation.

However, every commit is reviewed and validated by a human before being merged.

Contributors are welcome to use LLM tools as well, but they must fully understand their contribution and be able to explain and justify the choices they made.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The example fonts in `examples/shared/fonts` are DejaVu fonts, under their own [license](examples/shared/fonts/LICENSE-DejaVu.txt).
