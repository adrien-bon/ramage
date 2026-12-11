# ![ramage](branding/logo.svg)

Data-driven rich text for [Bevy](https://bevyengine.org) UI: hoverable and clickable terms, inline icons, fonts and styles declared in JSONC assets, localization through [Fluent](https://projectfluent.org), and [Yarn Spinner](https://yarnspinner.dev) dialogue rendered with the same markup.

```text
The [term=iron_price]iron[/term] price rises[icon=iron/] by [b][gold]+18%[/gold][/b].
```

## The name

*Ramage* (pronounced /ʁa.maʒ/) is a French noun with two meanings:

- **birdsong**: the warbling of birds among the branches;
- **a decorative pattern** of branches, leaves and flowers, as on a fabric "à ramages".

## Crates

| Crate | Role | Bevy |
| --- | --- | --- |
| [`ramage-core`](crates/ramage-core) | Markup parser (same output as Yarn Spinner's), marked text, `TextResolver`, asset formats, validation | No |
| [`ramage-bevy`](crates/ramage-bevy) | Bevy plugin: asset loaders, `RichText` component, composition, events | Yes |
| [`ramage-fluent`](crates/ramage-fluent) | Fluent localization (`TextResolver` on `fluent-bundle`) | Yes |
| [`ramage-yarn`](crates/ramage-yarn) | Yarn Spinner integration: line conversion, dialogue language | Yes |
| [`ramage-cli`](crates/ramage-cli) | `ramage check`: validates assets and localized strings in CI | No |
| [`ramage-compat-tests`](crates/ramage-compat-tests) | Checks the parser against Yarn Spinner (not published) | No |

## Markup

Square brackets, compatible with Yarn Spinner (curly braces belong to Fluent):

| Form | Example | Meaning |
| --- | --- | --- |
| Open / close | `[b]bold[/b]` | A range of text |
| Main value | `[term=iron_price]iron[/term]` | Stored under the tag name |
| Properties | `[shake amp=3 speed=2.5]` | Integers, floats, `true`/`false`, words or `"quoted strings"` |
| Self-closing | `[icon=gold/]` | A point (inline image, pause) |
| Close all | `[/]` | Closes every open tag |
| Escapes | `\[`, `\]`, `\\` | Literal characters |
| Raw text | `[nomarkup][b][/nomarkup]` | Shown verbatim |

Tags may nest and overlap. Positions count grapheme clusters. As in Yarn Spinner, a self-closing tag preceded by whitespace swallows one whitespace character after it (`rises [icon=iron/] by` reads "rises 🪙by"); write `[icon=iron trimwhitespace=false/]` or `rises[icon=iron/] by` to keep it. Names and bare values only contain letters, digits and `_`: quote anything else (`[term="iron-price"]`).

## Declaring tags

The markup only names tags: what each tag does is declared in JSONC assets, read from Bevy's asset folder by `RamagePlugin` from the paths it is given (it loads nothing by default), reloaded when they change on disk (Bevy's `file_watcher` feature) and checked by [`ramage check`](#validation). Each example's `assets/` folder follows the default layout, for instance [`examples/rich-text/assets/`](examples/rich-text/assets).

| File | Declares | Set with | Needed |
| --- | --- | --- | --- |
| `ui/tags.jsonc` | The tag sheet: what each tag name does | `RamagePlugin::tags`, `ramage check --tags` | For any tag; without it, texts show their content and every tag is unknown |
| A base sheet, e.g. `ui/tags_base.jsonc` | Tags shared by several sheets, pulled in with `extends` | `"extends": "…"` in the sheet | No |
| `ui/icons.jsonc` | Icons by name: `{ "image": "icons/gold.png" }` or `{ "atlas": { "image": …, "tile": [32, 32], "index": 0 } }`, with an optional `tint`, size and flip | `RamagePlugin::icons`, `--icons` | For `inline` tags with `"source": "icon"` |
| `ui/fonts.jsonc` | Font families by alias, the `default` alias, per-language `overrides`, `fallback` files | `RamagePlugin::fonts`, `--fonts` | For `"font": { "variant": … }` / `{ "alias": … }` styles; without it, bold and italic set the weight and style of the text's own `TextFont` |
| Rust code | Behaviors of `span` tags, reactions to `emit` | `App::register_tag_behavior`, observers on `TagHovered`, `TagUnhovered`, `TagClicked` | For `span` tags with a `behavior`, `onHover` or `onClick` |

A tag sheet maps tag names to one of three kinds, written `{ "kind": { fields } }`. Every name in the files is camelCase:

| Kind | Effect | Fields |
| --- | --- | --- |
| `style` | Changes how the covered text looks; nested styles stack, unset fields are inherited | `font` (`{ "variant": "bold" }`, `"italic"`, `"boldItalic"`, `"regular"`, or `{ "alias": "body" }`), `color` (`"#rgb[a]"`, `"#rrggbb[aa]"`), `size` (`{ "px": 16 }`, `{ "em": 1.2 }`, `{ "rem": 2 }`, or a percentage of the viewport: `{ "vw": 2 }`, `{ "vh": 3 }`, `{ "vmin": 2 }`, `{ "vmax": 2 }`), `underline`, `strikethrough`, `background` |
| `span` | Everything else, all fields optional: a style, interaction, a behavior written in Rust. Self-closing (`[pause=0.5/]`, `[sound=chime/]`), it marks a point that a progressive reveal announces | `style`, `hoverStyle` / `visitedStyle` (styles), `onHover` / `onClick` (`{ "emit": "name" }`), `cursor` (`"default"`, `"pointer"`, `"text"`, `"help"`, `"notAllowed"`), `behavior` (a name registered in Rust; `pause` is built in) |
| `inline` | Replaced by inline content, used self-closing (`[icon=gold/]`) | `"source": "icon"` (the icon named by the tag's value), `height`, `width` (the aspect ratio is kept when one is unset) |

Sizes stay in their unit: `em` scales the current size (`{ "em": 0.5 }` over a text in `FontSize::Vw(2.0)` gives `FontSize::Vw(1.0)`), and the other units replace it. Bevy evaluates them, so a text sized from the viewport follows the window without being composed again. Icons need pixels: theirs are computed from the viewport of the text's UI camera, and computed again when it changes.

```jsonc
// ui/tags_base.jsonc: the base vocabulary.
{
  "tags": {
    "b":     { "style": { "font": { "variant": "bold" } } },
    "small": { "style": { "size": { "em": 0.8 } } },
    "term":  { "span": {
      "style": { "color": "#7fb3ff", "underline": true },
      "hoverStyle": { "color": "#b3d1ff" },
      "onHover": { "emit": "term_hover" },
      "cursor": "help"
    } },
    "icon":  { "inline": { "source": "icon", "height": { "em": 1.0 } } },
    "shake": { "span": { "behavior": "shake" } },
    "tip":   { "span": { "behavior": "tip", "style": { "color": "#7fb3ff", "underline": true } } }
  }
}
```

```jsonc
// ui/tags.jsonc: a theme on top of it.
{
  "extends": "ui/tags_base.jsonc",
  "tags": {
    "gold": { "style": { "color": "#d4a017" } }
  }
}
```

```jsonc
// ui/icons.jsonc
{
  "icons": {
    "gold":  { "image": "icons/gold.png" },
    "wheat": { "atlas": { "image": "icons/goods.png", "tile": [32, 32], "index": 7 } },
    "coin":  { "atlas": { "image": "icons/coin.png", "tile": [16, 16], "frames": [0, 1, 2, 3], "fps": 8 } },
    "warn":  { "image": "icons/warn.png", "tint": "text" },
    "star":  { "image": "icons/star.png", "tint": "#ffd700", "height": { "em": 1.2 }, "flipX": true }
  }
}
```

An icon has exactly one source: `image`, a whole file, or `atlas`, a grid of tiles read row by row (`tile` is the tile size; `padding` the space between tiles and `offset` the space before the first one, both `[x, y]` in pixels). An atlas icon shows one tile (`index`) or an animation (`frames`, the tile indices in order, with `fps`, frames per second). Every icon can also have:

- `tint`: a color multiplied with the image, or `"text"` for the color of the text around the icon, which follows hover and visited styles;
- `height` and `width`: a size that replaces the one of the `inline` tag;
- `flipX` and `flipY`: mirror the image.

An animated icon carries an `AnimatedIcon` component; the reveal counts it as one character, like any icon.

About `extends`:

- the path is an asset path, from the root of the asset folder, not from the sheet's own folder;
- a tag defined in both sheets is **replaced as a whole** by the extending sheet, with no field-by-field merge: redefining `term` with only a color drops its `onHover`;
- tags defined only in the base are kept, and the base may itself extend another sheet; a cycle is an error;
- editing the base sheet reloads the sheets that extend it. The usual use is one base vocabulary and one sheet per theme, chosen with `RamagePlugin::tags`; to switch themes while the game runs, replace the handle in the `RamageAssets` resource.

Unknown fields are rejected, so a typo (`colour`) fails to load instead of being ignored.

### Editor support

The asset files are JSONC: JSON with `//` and `/* */` comments. Their JSON Schemas, generated from the Rust types, give completion of fields and tag kinds, documentation on hover and checks while typing (unknown fields, misspelled kinds, malformed colors). They are in [`schemas/`](schemas); `ramage schema DIR` writes them for a game's own repository. In VS Code, map the files to them in `.vscode/settings.json`, as this repository does:

```jsonc
"json.schemas": [
  { "fileMatch": ["**/ui/tags*.jsonc"], "url": "./schemas/tags.schema.json" },
  { "fileMatch": ["**/ui/fonts*.jsonc"], "url": "./schemas/fonts.schema.json" },
  { "fileMatch": ["**/ui/icons*.jsonc"], "url": "./schemas/icons.schema.json" },
  { "fileMatch": ["**/locales/*/*.jsonc"], "url": "./schemas/strings.schema.json" }
]
```

A `"$schema"` key inside an asset file would be rejected as an unknown field: map the schemas in the editor's settings instead.

Any editor that reads JSON Schema can use the same files. The color picker on color values and the readable messages for malformed values use keywords outside the standard, from the JSON language service of VS Code, which other editors also use through `vscode-json-languageserver`.

A malformed value (a color like `"red"`, a font variant like `{ "variant": "heavy" }`) does not stop the sheet from loading: `ramage check` reports it, the plugin logs it, and the rest of the tag still applies.

A sheet can also be written in Rust, for tests or small tools, with `RamagePlugin::tag_sheet` (its `extends` is ignored); `RamagePlugin::default()` alone shows texts without any sheet:

```rust
let sheet = TagSheet::default().with(
    "gold",
    TagDef::Style(TextStyle { color: Some("#d4a017".into()), ..Default::default() }),
);
app.add_plugins(RamagePlugin::default().tag_sheet(sheet));
```

## Texts

A `RichText` component holds the source of a text; ramage composes it into text spans and inline images on the same entity:

| Constructor | Source |
| --- | --- |
| `RichText::literal("The [b]iron[/b] price")` | Markup |
| `RichText::literal_with("Welcome, [b]{name}[/b]!", Args::new().with("name", player))` | Markup with `{name}` placeholders; arguments are escaped, so they cannot inject tags |
| `RichText::plain("[not a tag]")` | Text shown as written, brackets included (a player name, for instance) |
| `RichText::key_with("iron-price", Args::new().with("pct", 18))` | A localized string (see [Fluent](#fluent)) |
| `RichText::attributed(marked)` | A `MarkedText` already parsed |

`RichText::literal` and `RichText::key` take no argument. `args_mut()` changes the arguments in place (it is `None` for plain and attributed texts); setting the same source again composes nothing.

`Reveal` adds a typewriter effect to a `RichText`: pauses on `[pause=0.5/]` (a `{ "span": { "behavior": "pause" } }` tag), `skip()`, then `RevealFinished`. When it reaches a self-closing `span` tag (`[sound=chime/]` with `"sound": { "span": {} }`, pauses included), it triggers `RevealReachedTag` (with `tag`, `value`, `properties` and `position`, named like `TagInfo`'s fields), to play a sound or start an animation at that point of the line; after `skip()`, the tags not reached yet are announced in order before `RevealFinished`.

## Hover, clicks and tooltips

A `span` tag with `onHover`, `onClick`, `cursor`, `hoverStyle` or `visitedStyle` makes the text it covers interactive, and its `cursor` replaces the pointer over it (the innermost tag's, when tags are nested). ramage then triggers three events on the `RichText` entity:

| Event | When | Own fields |
| --- | --- | --- |
| `TagHovered` | The pointer enters the text | `pointer` |
| `TagUnhovered` | The pointer leaves it, the text changes or the entity goes away | |
| `TagClicked` | The text is clicked with the primary button; nested interactive tags each get one, outermost first | `pointer` |

They all deref to a `TagInfo`:

| Field | Content |
| --- | --- |
| `name` | The name given by `{ "emit": "…" }`: `term_hover` |
| `tag`, `value`, `properties` | The tag as written: `term`, `iron_price` for `[term=iron_price]`, every property |
| `spans` | The text spans the tag covers |
| `rects`, `anchor()` | The covered text on screen, one rectangle per line, and their union, in logical coordinates of the render target of the text's UI camera (the window, for the usual primary camera) |
| `camera` | The UI camera of the text, once the UI has computed it |

ramage draws no tooltip itself: observe the events and show your own node, holding a `RichText` so that tooltips are rich text too, at `anchor()`:

```rust
fn show_tooltip(
    event: On<TagHovered>,
    mut tooltip: Single<(&mut Node, &mut Visibility), With<Tooltip>>,
    mut text: Single<&mut RichText, With<TooltipText>>,
) {
    let (Some(anchor), Some(term)) = (event.anchor(), event.value.as_deref()) else {
        return;
    };
    if event.name != "term_hover" {
        return;
    }
    let (node, visibility) = &mut *tooltip;
    node.left = px(anchor.min.x);
    node.top = px(anchor.max.y + 6.0);
    **visibility = Visibility::Visible;
    // A Fluent message per term, so tooltips are translated: `tooltip-iron_price`.
    **text = RichText::key(format!("tooltip-{term}"));
}

fn hide_tooltip(event: On<TagUnhovered>, mut tooltip: Single<&mut Visibility, With<Tooltip>>) {
    if event.name == "term_hover" {
        **tooltip = Visibility::Hidden;
    }
}
```

With several UI cameras, put the tooltip on the camera of the text, so that `anchor()` is in its coordinates: insert `UiTargetCamera(camera)` on the tooltip node when `event.camera` is `Some(camera)`. The cursor set by `cursor` follows each window's own pointers: with several windows, only the window under the pointer changes. A UI rendered into a texture gets hover and click events from a virtual pointer whose target is that image, as in Bevy's `render_ui_to_texture` example; such a pointer sets no cursor.

The same observer serves every `RichText`, Yarn Spinner dialogue lines included. See the `interactive` and `fluent` examples. To use a tooltip crate instead, declare `span` tags with a `behavior` and register the behaviors in Rust: the `nested-tooltips` example drives [`bevy_nested_tooltips`](https://crates.io/crates/bevy_nested_tooltips) this way.

### Hover and visited styles

A `span` tag can change its look under the pointer with `hoverStyle`, and once the game has marked it as visited with `visitedStyle`. Both apply on top of `style`, hover last, and a tag nested inside keeps its own style. Only `color`, `underline`, `strikethrough` and `background` are used: `font` and `size` would lay the text out again, so validation reports them and they are ignored.

```jsonc
"link": { "span": {
  "style": { "color": "#5dade2", "underline": true },
  "visitedStyle": { "color": "#a98bd9" },
  "hoverStyle": { "color": "#aed6f1" },
  "onClick": { "emit": "link_click" },
  "cursor": "pointer"
} },
```

ramage tracks the hover itself. What "visited" means is up to the game: it marks tags in the `VisitedTags` resource, by tag name and value, and every text showing that tag, now or later, gets the `visitedStyle`. The tag events deref to `TagInfo`, so marking a clicked link takes one line:

```rust
fn links(event: On<TagClicked>, mut visited: ResMut<VisitedTags>) {
    if event.name == "link_click" {
        visited.mark(&event);
    }
}
```

Outside events, use `mark_key("link", "ledger")`, `unmark_key` and `clear`. Save the set with `iter()` and restore it with `collect()`.

## Fluent

[`ramage-fluent`](crates/ramage-fluent) resolves the texts of `RichText::key` with Fluent:

```rust
App::new()
    .add_plugins((
        DefaultPlugins,
        RamagePlugin::default().tags("ui/tags.jsonc").icons("ui/icons.jsonc"),
        RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
    ))
    .insert_resource(Locale::new("fr").with_fallback("en"));

// Later, in a system:
commands.spawn(RichText::key_with("iron-price", Args::new().with("pct", 18)));
```

- Files: path patterns where `{lang}` stands for the language, `locales/{lang}/ui.ftl` by default (`RamageFluentPlugin::default()`); several files per language if needed.
- Keys are message ids (`iron-price`) or attributes (`iron-price-breakdown.tooltip`); missing messages fall back to the next language of the `Locale`.
- Changing the `Locale` resource loads the new language and composes every text again.
- Languages match folder names exactly. To start from the player's languages, negotiate among the shipped ones: `Locale::negotiate(["fr-CA"], ["en", "fr"], "en")` gives `fr`, then `en` (`en-GB` would find `en-US`, `fr` would find `fr-FR`). The same matching picks the font set's per-language `overrides` (`ja-JP` uses `ja`) and the Yarn Spinner translation; `best_language` exposes it.
- Markup goes through Fluent untouched: `{ }` belongs to Fluent, `[ ]` to ramage. String arguments are escaped, so a player named `[b]Ada[/b]` is shown as written.

```ftl
iron-price = The [term=iron_price]iron[/term] price rises[icon=iron/] by [b][gold]+{ $pct }%[/gold][/b].
tooltip-iron_price = [b]Iron[/b]: used by smiths and armies.
```

Without Fluent, the `strings-jsonc` feature of `ramage-bevy` reads plain string tables, `locales/<language>/*.jsonc` (key → string, `{name}` arguments, no plural rules): see the `string-tables` example. In both cases, `ramage check` verifies that every translation uses the same `[term=…]` and icon tags and the same variables as the others.

## Yarn Spinner

[`ramage-yarn`](crates/ramage-yarn) connects [`bevy_yarnspinner`](https://crates.io/crates/bevy_yarnspinner) to ramage. Yarn Spinner runs and translates the dialogue; `convert_line` turns each Yarn line into rich text, and `RamageYarnPlugin` keeps the dialogue language in step with ramage's `Locale`.

```rust
App::new().add_plugins((
    DefaultPlugins,
    YarnSpinnerPlugin::with_yarn_source(YarnFileSource::file("dialogue/merchant.yarn")),
    RamagePlugin::default().tags("ui/tags.jsonc").icons("ui/icons.jsonc"),
    RamageYarnPlugin,
))
.add_observer(|present: On<PresentLine>, mut commands: Commands, line: Single<Entity, With<DialogueLine>>| {
    let (_speaker, marked) = convert_line(&present.line);
    commands.entity(*line).insert(RichText::attributed(marked));
});
```

- Write the dialogue in `.yarn` files with the same tags as the interface: lines use the same tag sheet, fonts and icons, and trigger the same tag events, so one tooltip observer covers both.
- Translations are Yarn string tables (`dialogue/*.csv`), declared on `YarnSpinnerPlugin` with `Localizations`; the dialogue language follows ramage's `Locale`, from the next line on.
- The dialogue box belongs to each game: the `yarn` example has one in [`examples/yarn/src/dialogue.rs`](examples/yarn/src/dialogue.rs), to copy and adapt. It shows the speaker's name in its own box and reveals each line progressively with `Reveal`; declare `"pause": { "span": { "behavior": "pause" } }` in the tag sheet for `[pause=0.5/]`. `Space`, `Enter` or a click shows the whole line, then continues; options are clickable, or chosen with the number keys.

See the `yarn` example. `ramage check` also checks the string tables under `dialogue/`.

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

## Validation

```sh
# In a game, on its asset folder:
cargo run -p ramage-cli -- check assets
# A path written `shared://…` in a JSONC file is read from the folder given for `shared`:
cargo run -p ramage-cli -- check examples/rich-text/assets --source shared=examples/shared
```

Checks the tag sheet, fonts and icons, every Fluent message and every Yarn Spinner string table: tags exist and are closed, icons exist, translations use the same `[term=…]` and icon tags and the same variables. The expected layout is described in [Declaring tags](#declaring-tags), and followed by every example's `assets/` folder. `--source NAME=DIR` resolves the paths of an asset source registered in Bevy with `register_asset_source`; `just check-assets` checks every example.

## Development

The toolchain is pinned in `rust-toolchain.toml`. `just ci` runs what the CI runs.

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
