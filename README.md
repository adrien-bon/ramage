<h1><img src="branding/logo.svg" alt="ramage" width="480"></h1>

Data-driven rich text for [Bevy](https://bevyengine.org) UI: hoverable and clickable terms, inline icons, fonts and styles declared in RON assets, localization through [Fluent](https://projectfluent.org), and [Yarn Spinner](https://yarnspinner.dev) dialogue rendered with the same markup.

```text
The [term=iron_price]iron[/term] price rises[icon=iron/] by [b][gold]+18%[/gold][/b].
```

> **Status:** early development, not yet published on crates.io; the API may still change. The
> parser, the validation tool, the Bevy plugin, the Fluent and RON localization and the Yarn
> Spinner dialogue view all work: see the [examples](#examples).

## The name

*Ramage* (pronounced /ʁa.maʒ/) is a French noun with two meanings:

- **birdsong**: the warbling of birds among the branches;
- **a decorative pattern** of branches, leaves and flowers, as on a fabric "à ramages".

Both fit the project: voices, with its dialogue, and ornament, with its decorated text.

The birds were chosen to go with Bevy: in English, a *bevy* is a group of birds.

## Crates

| Crate | Role | Bevy |
|---|---|---|
| [`ramage-core`](crates/ramage-core) | Markup parser (same output as Yarn Spinner's), marked text, `TextResolver`, asset formats, validation | No |
| [`ramage-bevy`](crates/ramage-bevy) | Bevy plugin: asset loaders, `RichText` component, composition, events | Yes |
| [`ramage-fluent`](crates/ramage-fluent) | Fluent localization (`TextResolver` on `fluent-bundle`) | Yes |
| [`ramage-yarn`](crates/ramage-yarn) | Yarn Spinner dialogue view | Yes |
| [`ramage-cli`](crates/ramage-cli) | `ramage check`: validates assets and localized strings in CI | No |
| [`ramage-compat-tests`](crates/ramage-compat-tests) | Checks the parser against Yarn Spinner (not published) | No |

## Markup

Square brackets, compatible with Yarn Spinner (curly braces belong to Fluent):

| Form | Example | Meaning |
|---|---|---|
| Open / close | `[b]bold[/b]` | A range of text |
| Main value | `[term=iron_price]iron[/term]` | Stored under the tag name |
| Properties | `[shake amp=3 speed=2.5]` | Integers, floats, `true`/`false`, words or `"quoted strings"` |
| Self-closing | `[icon=gold/]` | A point (inline image, pause) |
| Close all | `[/]` | Closes every open tag |
| Escapes | `\[`, `\]`, `\\` | Literal characters |
| Raw text | `[nomarkup][b][/nomarkup]` | Shown verbatim |

Tags may nest and overlap. Positions count grapheme clusters. As in Yarn Spinner, a
self-closing tag preceded by whitespace swallows one whitespace character after it
(`rises [icon=iron/] by` reads "rises 🪙by"); write `[icon=iron trimwhitespace=false/]` or
`rises[icon=iron/] by` to keep it. Names and bare values only contain letters, digits and
`_`: quote anything else (`[term="iron-price"]`).

## Examples

Each example is a standalone binary in [`examples/`](examples), run with
`cargo run -p <name>`, presented in [`examples/README.md`](examples/README.md). They read
the workspace's [`assets/`](assets): edit them while an example runs.

| Example | Shows |
|---|---|
| `rich-text` | Literal markup: styles, sizes, overlapping tags, inline icons, escaping, custom tags written in Rust |
| `interactive` | Hovered terms with rich tooltips, links, cursors, every `TagEvent` |
| `typewriter` | `Reveal`: progressive display, pauses, skip, speed |
| `nested-tooltips` | Custom tags driving [`bevy_nested_tooltips`](https://crates.io/crates/bevy_nested_tooltips): nested, lockable tooltips and highlights |
| `string-tables` | RON string tables (`strings-ron` feature), language switch and fallback |
| `fluent` | Fluent messages: arguments, plurals, attributes, localized tooltips |
| `yarn` | Yarn Spinner dialogue view: speaker, reveal, options, terms in lines |
| `fluent-yarn` | Both: a Fluent interface and a Yarn dialogue sharing one language and one tooltip |

## Validation

```sh
cargo run -p ramage-cli -- check assets
```

Checks the tag sheet, fonts and icons, every Fluent message and every Yarn Spinner string
table: tags exist and are closed, icons exist, translations use the same `[term=…]` and
icon tags and the same variables. See [`assets/`](assets) for the expected layout.

## Development

The toolchain is pinned in `rust-toolchain.toml`. `just ci` runs what the CI runs.

## Bevy compatibility

| ramage-bevy | Bevy |
|---|---|
| 0.1 | 0.20 |

## AI disclaimer

This project is developed with the help of an LLM-based coding agent, which assists in writing both the code and the documentation.

However, every commit is reviewed and validated by a human before being merged.

Contributors are welcome to use LLM tools as well, but they must fully understand their contribution and be able to explain and justify the choices they made.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
The example fonts in `assets/fonts` are DejaVu fonts, under their own
[license](assets/fonts/LICENSE-DejaVu.txt).
