# ramage-bevy

Data-driven rich text for Bevy UI, the main crate of [ramage](https://github.com/adrien-bon/ramage).

Add [`RamagePlugin`], then spawn [`RichText`] entities, in scenes written with `bsn!`. A JSONC tag sheet declares what each tag does: style, hoverable or clickable term, inline icon, or custom behavior written in Rust. Fonts and icons are declared in two more JSONC files. All three are Bevy assets, reloaded when they change on disk (with Bevy's `file_watcher` feature).

```rust,no_run
use bevy::prelude::*;
use ramage_bevy::prelude::*;

App::new()
    .add_plugins((
        DefaultPlugins,
        RamagePlugin::default()
            .tags("ui/tags.jsonc")
            .fonts("ui/fonts.jsonc")
            .icons("ui/icons.jsonc"),
    ))
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn(Camera2d);
        commands.spawn_scene(bsn! {
            RichText::literal("The [term=iron_price]iron[/term] price rises")
            on(|event: On<TagHovered>| info!("hovered {}", event.name))
        });
    })
    .run();
```

It also provides tag events ([`TagHovered`], [`TagUnhovered`], [`TagClicked`]), visited links, progressive reveal ([`Reveal`]), and the [`Locale`] resource used by localization crates. The `strings-jsonc` feature adds a built-in resolver over JSONC string tables, for games that do not use Fluent. See the [examples](https://github.com/adrien-bon/ramage/tree/main/examples) and their [presentation](https://github.com/adrien-bon/ramage/blob/main/examples/README.md).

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

Tags may nest and overlap. Positions count grapheme clusters. Text is kept as written: whitespace around a tag stays, so `[icon=iron/] iron` shows a space between the icon and the word, and `[icon=iron/]iron` does not. (Yarn Spinner dialogue follows Yarn's own rule, applied by Yarn: a self-closing tag that follows whitespace removes the whitespace after it, unless it has `trimwhitespace=false`.) Names and bare values only contain letters, digits and `_`: quote anything else (`[term="iron-price"]`).

The full rules (names, values, nesting, errors) and the few deliberate differences with Yarn Spinner are in the [`ramage-core` documentation](https://docs.rs/ramage-core/latest/ramage_core/#markup).

The parser gives every tag its position in the source text (`Attribute::source_position`, in characters of the NFC-normalized input); [`ramage_core::source_location`] turns it into a line, a column and a byte offset, to point at a tag in an error message or an editor.

## Declaring tags

The markup only names tags: what each tag does is declared in JSONC assets, read from Bevy's asset folder by [`RamagePlugin`] from the paths it is given (it loads nothing by default), reloaded when they change on disk (Bevy's `file_watcher` feature) and checked by [`ramage check`](#validation). `RamagePlugin::with_default_paths()` loads the three files at their usual paths, `ui/tags.jsonc`, `ui/fonts.jsonc` and `ui/icons.jsonc`, the defaults of `ramage check` too. Each example's `assets/` folder follows the default layout, for instance [`examples/rich-text/assets/`](https://github.com/adrien-bon/ramage/tree/main/examples/rich-text/assets).

| File | Declares | Set with | Needed |
| --- | --- | --- | --- |
| `ui/tags.jsonc` | The tag sheet: what each tag name does | `RamagePlugin::tags`, `ramage check --tags` | For any tag; without it, texts show their content and every tag is unknown |
| A base sheet, e.g. `ui/tags_base.jsonc` | Tags shared by several sheets, pulled in with `extends` | `"extends": "…"` in the sheet | No |
| `ui/icons.jsonc` | Icons by name: `{ "image": "icons/gold.png" }` or `{ "atlas": { "image": …, "tile": [32, 32], "index": 0 } }`, with an optional `tint`, size and flip | `RamagePlugin::icons`, `--icons` | For `inline` tags with `"source": "icon"` |
| `ui/fonts.jsonc` | Font families by alias, the `default` alias, per-language `overrides`, `fallback` files | `RamagePlugin::fonts`, `--fonts` | For `"font": { "variant": … }` / `{ "alias": … }` styles; without it, bold and italic set the weight and style of the text's own `TextFont` |
| Rust code | Behaviors of `span` tags, reactions to `emit` | `App::register_tag_behavior` or `register_tag_bundle` (see [Behaviors](#behaviors)), observers on [`TagHovered`], [`TagUnhovered`], [`TagClicked`] | For `span` tags with a `behavior`, `onHover` or `onClick` |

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

An animated icon carries an [`AnimatedIcon`] component; the reveal counts it as one character, like any icon.

About `extends`:

- the path is an asset path, from the root of the asset folder, not from the sheet's own folder;
- a tag defined in both sheets is **replaced as a whole** by the extending sheet, with no field-by-field merge: redefining `term` with only a color drops its `onHover`;
- tags defined only in the base are kept, and the base may itself extend another sheet; a cycle is an error;
- editing the base sheet reloads the sheets that extend it. The usual use is one base vocabulary and one sheet per theme, chosen with `RamagePlugin::tags`; to switch themes while the game runs, replace the handle in the [`RamageAssets`] resource (see [Assets and loaders](#assets-and-loaders)).

Unknown fields are rejected, so a typo (`colour`) fails to load instead of being ignored.

### Editor support

The asset files are JSONC: JSON with `//` and `/* */` comments. Their JSON Schemas, generated from the Rust types, give completion of fields and tag kinds, documentation on hover and checks while typing (unknown fields, misspelled kinds, malformed colors). They are in [`schemas/`](https://github.com/adrien-bon/ramage/tree/main/schemas); `ramage schema DIR` writes them for a game's own repository. In VS Code, map the files to them in `.vscode/settings.json`, as this repository does:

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

```rust,no_run
use bevy::prelude::*;
use ramage_bevy::prelude::*;

let sheet = TagSheet::default().with(
    "gold",
    TagDef::Style(TextStyle { color: Some("#d4a017".into()), ..default() }),
);
App::new()
    .add_plugins((DefaultPlugins, RamagePlugin::default().tag_sheet(sheet)))
    .run();
```

## Assets and loaders

[`RamagePlugin`] registers one asset type and one loader per file format:

| Asset | Loader | Extension |
| --- | --- | --- |
| [`TagSheetAsset`] | [`TagSheetLoader`] | `tags.jsonc` |
| [`FontSetAsset`] | [`FontSetLoader`] | `fonts.jsonc` |
| [`IconSetAsset`] | [`IconSetLoader`] | `icons.jsonc` |
| [`StringTableAsset`] (feature `strings-jsonc`) | [`StringTableLoader`] | `strings.jsonc` |

ramage loads its own assets by type, `extends` included, so any file name works: `ui/tags.jsonc` as well as `ui/theme.jsonc`. The extensions only matter to loads that do not name a type (`load_untyped`, `load_folder`): name the files `*.tags.jsonc`, `*.fonts.jsonc`, `*.icons.jsonc` and `*.strings.jsonc` for those. No loader claims `.jsonc` alone, so ramage does not compete with another crate's `.jsonc` loader.

The loaded handles live in the [`RamageAssets`] resource. Replacing one composes every text again, which is how a game switches themes while it runs:

```rust,no_run
use bevy::prelude::*;
use ramage_bevy::prelude::*;

fn use_dark_theme(server: Res<AssetServer>, mut assets: ResMut<RamageAssets>) {
    assets.tags = Some(server.load("ui/tags_dark.jsonc"));
}
```

## Texts

A [`RichText`] component holds the source of a text; ramage composes it into text spans and inline images on the same entity:

| Constructor | Source |
| --- | --- |
| `RichText::literal("The [b]iron[/b] price")` | Markup |
| `RichText::literal("Welcome, [b]{name}[/b]!").with("name", player)` | Markup with `{name}` placeholders; arguments are escaped, so they cannot inject tags |
| `RichText::plain("[not a tag]")` | Text shown as written, brackets included (a player name, for instance) |
| `RichText::key("iron-price").with("pct", 18)` | A localized string (see [Fluent](#fluent)) |
| `RichText::attributed(marked)` | A [`MarkedText`] already parsed |

Arguments are added one by one with `.with(name, value)`; plain and attributed texts have none, and ignore them with a warning. `args_mut()` changes the arguments in place (it is `None` for plain and attributed texts); setting the same source again composes nothing.

[`Reveal`] adds a typewriter effect to a [`RichText`]: pauses on `[pause=0.5/]` (a `{ "span": { "behavior": "pause" } }` tag), `skip()`, then [`RevealFinished`]. When it reaches a self-closing `span` tag (`[sound=chime/]` with `"sound": { "span": {} }`, pauses included), it triggers [`RevealReachedTag`] (with `tag`, `value`, `properties` and `position`, named like [`TagInfo`]'s fields), to play a sound or start an animation at that point of the line; after `skip()`, the tags not reached yet are announced in order before [`RevealFinished`].

### Texts in scenes

Texts are spawned in scenes written with `bsn!`, like the rest of a Bevy UI; [`RichText`] and [`Reveal`] are written with their constructors, or as is for their defaults (an empty text, [`Reveal::DEFAULT_SPEED`]):

```rust,no_run
use bevy::prelude::*;
use ramage_bevy::prelude::*;

/// A line of the board: the style is shared, the text is given.
fn body() -> impl Scene {
    bsn! { TextFont { font_size: FontSize::Px(22.0) } }
}

fn setup(mut commands: Commands) {
    let gold = 42;
    commands.spawn_scene(bsn! {
        Node { flex_direction: FlexDirection::Column, row_gap: px(12) }
        Children [
            RichText::key("hud-purse").with("gold", gold) @body()
            --
            RichText::literal("Well…[pause=0.8/] the [b]iron[/b] price rises.")
            @body()
            Reveal { speed: 45.0 }
            on(|finished: On<RevealFinished>| info!("{} is shown", finished.entity))
        ]
    });
}
```

- Scenes compose: `@body()` includes a scene, and what follows patches it (`TextFont { font_size: … }` after it replaces only the size).
- `on(…)` observes the events of that text: [`TagHovered`], [`TagUnhovered`], [`TagClicked`], [`RevealReachedTag`], [`RevealFinished`]. Observers that serve every text stay on the `App`.
- Values in `bsn!` are not converted: write `FontSize::Px(22.0)`, and compute arithmetic (`size * 0.7`) in a variable before the scene, or in `{ }`.
- The spans of a text are children of its entity: give a [`RichText`] entity no `Children` of its own, and put it inside a `Node` instead.
- A scene spawned with `spawn_scene` is composed on the next `PostUpdate`; one queued with `queue_spawn_scene` is applied once resolved, a frame later, and composed on that frame.

[`RichText`] is an ordinary component: `commands.spawn(RichText::literal("…"))` works too, and so do `insert` and `Single<&mut RichText>` to change a text later.

## Behaviors

A `span` tag with `"behavior": "name"` runs Rust code on every text span it covers. Register the behavior on the `App`, in one of two forms:

- `register_tag_behavior`, the reference form: it returns a scene patch written with `bsn!`, which can set fields of existing components, add children, and everything scenes can do;
- `register_tag_bundle`, the simplest form, for a behavior that only inserts components.

```rust,no_run
use bevy::{prelude::*, scene::bsn};
use ramage_bevy::prelude::*;

#[derive(Component, Default, Clone)]
struct Shake {
    amplitude: f32,
}

#[derive(Component)]
struct Pulse {
    speed: f32,
}

App::new()
    // `"shake": { "span": { "behavior": "shake" } }`, used as `[shake amp=2]text[/shake]`.
    .register_tag_behavior("shake", |args| {
        let amplitude = args.num("amp", 1.5);
        Box::new(bsn! { Shake { amplitude: {amplitude} } })
    })
    .register_tag_bundle("pulse", |args| Pulse { speed: args.num("speed", 3.0) });
```

The closure receives the tag's [`TagArgs`]: `num`, `int`, `str`, `bool`, `get` and `value` read its properties. The markup has no negative numbers, like Yarn Spinner's: `[shake amp=-3]` is a syntax error. Write the value quoted, `amp="-3"`, read it with `args.str("amp", "0")` and parse it, or use a property whose meaning carries the sign.

When a text is composed again (an argument changes, a language switch), a span that keeps its behaviors keeps its entity, so the components a behavior inserted stay, with their state. A behavior named in the tag sheet but not registered is reported when the sheet loads. `pause` is built in: see [`Reveal`] in [Texts](#texts).

## Hover, clicks and tooltips

A `span` tag with `onHover`, `onClick`, `cursor`, `hoverStyle` or `visitedStyle` makes the text it covers interactive, and its `cursor` replaces the pointer over it (the innermost tag's, when tags are nested). ramage then triggers three events on the [`RichText`] entity:

| Event | When | Own fields |
| --- | --- | --- |
| [`TagHovered`] | The pointer enters the text | `pointer` |
| [`TagUnhovered`] | The pointer leaves it, the text changes or the entity goes away | |
| [`TagClicked`] | The text is clicked with the primary button; nested interactive tags each get one, outermost first | `pointer` |

They all deref to a [`TagInfo`]:

| Field | Content |
| --- | --- |
| `name` | The name given by `{ "emit": "…" }`: `term_hover` |
| `tag`, `value`, `properties` | The tag as written: `term`, `iron_price` for `[term=iron_price]`, every property |
| `spans` | The text spans the tag covers |
| `rects`, `anchor()` | The covered text on screen, one rectangle per line, and their union, in logical coordinates of the render target of the text's UI camera (the window, for the usual primary camera) |
| `camera` | The UI camera of the text, once the UI has computed it |

When interactive tags are nested, each one is a zone of its own: the pointer entering the inner tag triggers a [`TagHovered`] for it while the outer one stays hovered, and a click triggers one [`TagClicked`] per zone under the pointer, from the outermost tag to the innermost, with no way to stop the propagation. Observers that only care about one tag filter on `event.name`.

ramage draws no tooltip itself: observe the events and show your own node, holding a [`RichText`] so that tooltips are rich text too, at `anchor()`:

```rust,no_run
use bevy::prelude::*;
use ramage_bevy::prelude::*;

#[derive(Component, Default, Clone)]
struct Tooltip;

#[derive(Component, Default, Clone)]
struct TooltipText;

/// The tooltip, hidden until a term is hovered.
fn tooltip() -> impl Scene {
    bsn! {
        Tooltip
        Node { position_type: PositionType::Absolute, padding: UiRect::all(px(10)) }
        BackgroundColor(Color::srgba(0.16, 0.16, 0.24, 0.97))
        Visibility::Hidden
        GlobalZIndex(10)
        Pickable::IGNORE
        Children [
            TooltipText
            RichText
            Pickable::IGNORE
        ]
    }
}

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

The same observer serves every [`RichText`], Yarn Spinner dialogue lines included. See the [`interactive`](https://github.com/adrien-bon/ramage/tree/main/examples/interactive) and [`fluent`](https://github.com/adrien-bon/ramage/tree/main/examples/fluent) examples. To use a tooltip crate instead, declare `span` tags with a `behavior` and register the behaviors in Rust: the `nested-tooltips` example drives [`bevy_nested_tooltips`](https://crates.io/crates/bevy_nested_tooltips) this way.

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

ramage tracks the hover itself. What "visited" means is up to the game: it marks tags in the [`VisitedTags`] resource, by tag name and value, and every text showing that tag, now or later, gets the `visitedStyle`. The tag events deref to [`TagInfo`], so marking a clicked link takes one line:

```rust,no_run
use bevy::prelude::*;
use ramage_bevy::prelude::*;

fn links(event: On<TagClicked>, mut visited: ResMut<VisitedTags>) {
    if event.name == "link_click" {
        visited.mark(&event);
    }
}
```

Outside events, use `mark_key("link", "ledger")`, `unmark_key` and `clear`. Save the set with `iter()` and restore it with `collect()`.

## Fluent

[`ramage-fluent`](https://github.com/adrien-bon/ramage/tree/main/crates/ramage-fluent) resolves the texts of `RichText::key` with Fluent:

```rust,no_run
use bevy::prelude::*;
use ramage_bevy::prelude::*;
use ramage_fluent::RamageFluentPlugin;

App::new()
    .add_plugins((
        DefaultPlugins,
        RamagePlugin::default().tags("ui/tags.jsonc").icons("ui/icons.jsonc"),
        RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
    ))
    .insert_resource(Locale::new("fr").with_fallback("en"))
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn_scene(bsn! { RichText::key("iron-price").with("pct", 18) });
    })
    .run();
```

- Files: path patterns where `{lang}` stands for the language, `locales/{lang}/ui.ftl` by default (`RamageFluentPlugin::default()`); several files per language if needed.
- Keys are message ids (`iron-price`) or attributes (`iron-price-breakdown.tooltip`); missing messages fall back to the next language of the [`Locale`].
- Changing the [`Locale`] resource loads the new language and composes every text again.
- Languages match folder names exactly. To start from the player's languages, negotiate among the shipped ones: `Locale::negotiate(["fr-CA"], ["en", "fr"], "en")` gives `fr`, then `en` (`en-GB` would find `en-US`, `fr` would find `fr-FR`). The same matching picks the font set's per-language `overrides` (`ja-JP` uses `ja`) and the Yarn Spinner translation; [`best_language`] exposes it.
- Markup goes through Fluent untouched: `{ }` belongs to Fluent, `[ ]` to ramage. String arguments are escaped, so a player named `[b]Ada[/b]` is shown as written.

```ftl
iron-price = The [icon=iron/] [term=iron_price]iron[/term] price rises by [b][gold]+{ $pct }%[/gold][/b].
tooltip-iron_price = [b]Iron[/b]: used by smiths and armies.
```

Without Fluent, the `strings-jsonc` feature of `ramage-bevy` reads plain string tables, `locales/<language>/*.jsonc` (key → string, `{name}` arguments, no plural rules): see the [`string-tables`](https://github.com/adrien-bon/ramage/tree/main/examples/string-tables) example. In both cases, `ramage check` verifies that every translation uses the same `[term=…]` and icon tags and the same variables as the others.

## Writing a localization adapter

`ramage-fluent` and the `strings-jsonc` feature are two adapters; another localization engine takes three pieces:

- a [`TextResolver`]: `resolve(key, args)` returns the string of a key in the active language, markup included. String arguments arrive already escaped, so inserting them as they are is safe;
- a system that installs it in the [`Resolver`] resource with `Resolver::set` whenever the language or the files change: every `RichText::key` text is then resolved again;
- optionally [`LanguageFiles`], which loads per-language files (`locales/{lang}/…`) for the [`Locale`] and its fallbacks, and tells when they are all loaded.

```rust,no_run
use bevy::{platform::collections::HashMap, prelude::*};
use ramage_bevy::{Args, LanguageFiles, Locale, Resolver, TextResolver};

/// A file of the game's own format: key → string. Its asset loader is left out.
#[derive(Asset, TypePath)]
struct StringsFile(HashMap<String, String>);

/// The strings of the active language, then of its fallbacks.
struct MapResolver(Vec<HashMap<String, String>>);

impl TextResolver for MapResolver {
    fn resolve(&self, key: &str, args: &Args) -> Option<String> {
        let template = self.0.iter().find_map(|strings| strings.get(key))?;
        Some(ramage_bevy::core::interpolate(template, args))
    }
}

#[derive(Resource)]
struct Files(LanguageFiles<StringsFile>);

fn update_resolver(
    locale: Res<Locale>,
    server: Res<AssetServer>,
    assets: Res<Assets<StringsFile>>,
    mut events: MessageReader<AssetEvent<StringsFile>>,
    mut files: ResMut<Files>,
    mut resolver: ResMut<Resolver>,
) {
    // `true` once the files of the locale's languages changed and are all loaded.
    if !files.0.update(&locale, &server, &assets, &mut events) {
        return;
    }
    let strings = files
        .0
        .files(&assets)
        .into_iter()
        .flat_map(|(_language, files)| files)
        .map(|file| file.0.clone())
        .collect();
    resolver.set(MapResolver(strings));
}

App::new()
    .init_asset::<StringsFile>()
    .insert_resource(Files(LanguageFiles::new(["locales/{lang}/strings.txt"])))
    // Before ramage composes the texts, so that they show the new strings on the same frame.
    .add_systems(PreUpdate, update_resolver);
```

A resolver whose strings change without being replaced (an editor that edits them in place) returns a new number from `TextResolver::revision` after each change.

## Yarn Spinner

[`ramage-yarn`](https://github.com/adrien-bon/ramage/tree/main/crates/ramage-yarn) connects [`bevy_yarnspinner`](https://crates.io/crates/bevy_yarnspinner) to ramage. Yarn Spinner runs and translates the dialogue; [`convert_line`] turns each Yarn line into rich text shown with `RichText::attributed`, and [`RamageYarnPlugin`] keeps the dialogue language in step with [`Locale`]. Dialogue lines use the same tag sheet, fonts and icons, and trigger the same tag events, so one tooltip observer covers both. See its README and the [`yarn`](https://github.com/adrien-bon/ramage/tree/main/examples/yarn) example, whose dialogue box is meant to be copied.

## Scheduling and performance

ramage's systems belong to the [`RamageSystems`] sets: hover events in `PreUpdate` (`Hover`), reveals in `PreUpdate` ([`Reveal`]), composition in `PostUpdate` before the UI layout (`Compose`). A [`RichText`], [`Locale`] or [`VisitedTags`] changed before `RamageSystems::Compose` shows on the same frame; order a system that runs in `PostUpdate` with `.before(RamageSystems::Compose)`.

A text is composed again only when something it shows changed:

| Change | Texts composed again |
| --- | --- |
| Its [`RichText`] source, set to a different value (an argument through `args_mut`, for instance) | That text |
| Its own `TextFont` or `TextColor` | That text |
| The tag sheet, font set or icon set: loaded, edited on disk, or replaced in [`RamageAssets`] | Every text |
| The [`Locale`], or `RemSize` | Every text |
| A new resolver, or a new `TextResolver::revision` | Every `RichText::key` text |
| The viewport of the text's camera | Texts with icons sized in `vw`, `vh`, `vmin` or `vmax` |

Writing the same source again composes nothing, and frames without such a change cost a few comparisons per text. Composing again keeps the entity of every span that keeps its kind and behaviors, and writes only the components that changed, so a counter updated every frame costs one changed span. Hover and visited styles restyle the spans of a tag without composing anything. [`Reveal`] lays the text out once, in full: revealing more of it only hides fewer glyphs, whatever the length of the text.

## Validation

`ramage check`, from the [`ramage-cli`](https://github.com/adrien-bon/ramage/tree/main/crates/ramage-cli) crate, checks a game's assets, in CI for instance:

```sh
cargo install ramage-cli
# On the game's asset folder:
ramage check assets
# A path written `shared://…` in a JSONC file is read from the folder given for `shared`:
ramage check assets --source shared=../shared
```

It checks the tag sheet, fonts and icons, every Fluent message and every Yarn Spinner string table: tags exist and are closed, icons exist and are well formed, translations use the same `[term=…]` and icon tags and the same variables. The expected layout is described in [Declaring tags](#declaring-tags). `--source NAME=DIR` resolves the paths of an asset source registered in Bevy with `register_asset_source`. Every issue shows a stable code, such as `[unknown-tag]`, `[invalid-color]` or `[missing-translation]` (`IssueKind::code`), to filter or silence a category. The plugin logs the same issues of the tag sheet, fonts and icons when they load.

<!-- Links to the API documentation, for GitHub and docs.rs alike. -->

[`AnimatedIcon`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/rich_text/struct.AnimatedIcon.html
[`FontSetAsset`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/assets/struct.FontSetAsset.html
[`FontSetLoader`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/assets/struct.FontSetLoader.html
[`IconSetAsset`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/assets/struct.IconSetAsset.html
[`IconSetLoader`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/assets/struct.IconSetLoader.html
[`LanguageFiles`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/localization/struct.LanguageFiles.html
[`Locale`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/localization/struct.Locale.html
[`MarkedText`]: https://docs.rs/ramage-core/latest/ramage_core/struct.MarkedText.html
[`RamageAssets`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/struct.RamageAssets.html
[`RamagePlugin`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/struct.RamagePlugin.html
[`RamageSystems`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/enum.RamageSystems.html
[`RamageYarnPlugin`]: https://docs.rs/ramage-yarn/latest/ramage_yarn/struct.RamageYarnPlugin.html
[`Resolver`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/localization/struct.Resolver.html
[`Reveal`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/reveal/struct.Reveal.html
[`RevealFinished`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/reveal/struct.RevealFinished.html
[`RevealReachedTag`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/reveal/struct.RevealReachedTag.html
[`RichText`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/rich_text/struct.RichText.html
[`StringTableAsset`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/strings/struct.StringTableAsset.html
[`StringTableLoader`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/strings/struct.StringTableLoader.html
[`TagArgs`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/behaviors/struct.TagArgs.html
[`TagClicked`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/events/struct.TagClicked.html
[`TagHovered`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/events/struct.TagHovered.html
[`TagInfo`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/events/struct.TagInfo.html
[`TagSheetAsset`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/assets/struct.TagSheetAsset.html
[`TagSheetLoader`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/assets/struct.TagSheetLoader.html
[`TagUnhovered`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/events/struct.TagUnhovered.html
[`TextResolver`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/trait.TextResolver.html
[`VisitedTags`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/visited/struct.VisitedTags.html
[`best_language`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/localization/fn.best_language.html
[`convert_line`]: https://docs.rs/ramage-yarn/latest/ramage_yarn/fn.convert_line.html
[`ramage_core::source_location`]: https://docs.rs/ramage-core/latest/ramage_core/fn.source_location.html
