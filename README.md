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
- [Texts](crates/ramage-bevy/README.md#texts): `RichText`, arguments, progressive reveal;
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
