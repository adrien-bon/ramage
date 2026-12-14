# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). All crates of
the workspace share the same version.

## [Unreleased]

## v0.2.0

### Changed

- **Breaking:** the arguments of a text are given with the builder `RichText::with(name,
  value)`, chained after `RichText::literal` or `RichText::key`:
  `RichText::key("greeting").with("name", name).with("gold", 42)`. `RichText::literal_with`
  and `RichText::key_with` are removed. On plain and attributed texts, which have no
  arguments, `with` logs a warning and does nothing.
- The guide, the getting started and every example spawn their interface with `bsn!` scenes.

### Added

- `RichText` and `Reveal` implement `Default` (an empty literal text; a reveal at the new
  `Reveal::DEFAULT_SPEED`, 30 units per second), also reflected: both can be written in
  `bsn!`, with their constructors (`RichText::literal("…")`, `Reveal::per_second(25.0)`),
  as is, or patched (`Reveal { speed: 45.0 }`).

## v0.1.0

### Added

- Cargo workspace with six crates: `ramage-core`, `ramage-bevy`, `ramage-fluent`,
  `ramage-yarn`, `ramage-cli` and `ramage-compat-tests`. The published crates declare
  `rust-version = "1.97.1"`, the minimum of Bevy 0.20; the repository builds with its
  pinned nightly, and CI also checks the workspace on that minimum version. No crate, test
  or example enables Bevy's default features: the libraries list the ones they need, and
  the examples use the `ui` profile.
- Functions and builder methods whose only effect is their result are `#[must_use]`
  (`RamagePlugin::tags`, `Args::with`, `Locale::with_fallback`, `TagSheet::with`, `parse`,
  `escape`...). Public enums and error types that will grow are `#[non_exhaustive]`.
- `ramage-core`, with no Bevy dependency:
  - Markup parser (`parse`, `parse_with_warnings`, `parse_lenient`) compatible with Yarn
    Spinner's markup syntax: opening, closing and self-closing tags, main values
    (`[term=iron_price]`), typed properties (integer, float, bool, string), close-all tag
    `[/]`, `[nomarkup]`, and `\[`, `\]` and `\\` escapes. Input is NFC-normalized and
    positions count grapheme clusters, computed in one pass. The text is kept as written:
    unlike Yarn Spinner, a self-closing tag does not remove the whitespace after it, and
    `trimwhitespace` is an ordinary property. `ramage_core::source_location` gives the line,
    column and byte offset of a parser source position.
  - `MarkedText`: plain text plus possibly overlapping attribute ranges, parsed with
    `FromStr` (`"[b]iron[/b]".parse::<MarkedText>()`). `MarkedText::segments` cuts it at
    every attribute boundary. A self-closing tag lists the ranges around it by where its tags
    are written (`Attribute::encloses`, using `Attribute::close_source_position`):
    `[term]wheat[icon/][/term]` puts the icon inside the term, `[term]wheat[/term][icon/]`
    does not. `cargo bench -p ramage-core` measures the parser and `segments`.
  - `Args`, the arguments of a text (`with`, `len`, `remove`, `FromIterator` and `Extend` of
    `(name, value)` pairs, `IntoIterator` by reference), and `ArgValue`, which keeps integers
    exact (`Integer(i64)`), has `Bool`, and converts from every integer type, `bool`, `char`,
    `&String` and `Cow<str>`.
  - `escape` and `Args::escaped` (a `Cow`, borrowed when nothing needs escaping), so that
    inserted values cannot inject tags.
  - `TextResolver` trait, the single point of contact with localization crates (`resolve`,
    and `revision`, 0 by default), and `NullResolver`.
  - `interpolate` and `placeholders`, for `{name}` placeholders.
  - `Value::as_u32` and `TagArgs::int`, for integer properties.
  - `strings` module (`assets` feature): JSONC string tables with `{name}` placeholders, and
    `TableResolver` over them, with fallback languages.
  - `assets` feature: asset formats `TagSheet` (with `extends`), `FontSet` and `IconSet`,
    written in JSONC (JSON with `//` and `/* */` comments) and in camelCase, loaded with
    `from_jsonc`, whose `JsoncError` gives the line and column.
    - A tag (`TagDef`) is a `style`, a `span` or an `inline`. A `span` (`SpanTag`) has a
      `behavior` written in Rust, a `style`, `onHover`, `onClick`, a `cursor`, a
      `hoverStyle` and a `visitedStyle`, all optional; it is interactive when it has
      `onHover`, `onClick`, `cursor`, `hoverStyle` or `visitedStyle`.
    - Sizes in `px`, `em`, `rem` and viewport units (`{ "vw": 2 }`, `{ "vh": 3 }`,
      `{ "vmin": 2 }`, `{ "vmax": 2 }`, `Size::Vw`, `Vh`, `Vmin`, `Vmax`).
    - Colors (`HexColor`) and font variants (`FontVariant`, `FontVariant::ALL`) are typed,
      but a malformed one does not make the file fail: it is kept, reported by validation,
      and ignored when rendering.
    - Icons are flat objects with one source, `image` or `atlas`; an atlas has `padding` and
      `offset` around its tiles, and shows one tile (`index`) or an animation (`frames` and
      `fps`). Every icon can have a `tint` (a color, or `"text"` for the color of the text
      around it), a `height` and `width` that take precedence over the `inline` tag's, and
      `flipX` / `flipY`. `IconAtlas::tiles` borrows the frames of an animation.
  - `schema` feature: `assets::json_schemas`, the JSON Schemas (draft-07) of the tag sheet,
    font set, icon set and string tables, generated from the Rust types and tuned for
    editors: completion of fields and tag kinds, documentation on hover, checks of unknown
    fields and malformed colors.
  - `validate` module: checks of texts (`check_text`: unknown or unclosed tags, inline tags
    that are not self-closing, unknown icons), tag sheets (`check_tag_sheet`, including the
    ignored `font` and `size` of `hoverStyle` and `visitedStyle`), font sets and icon sets
    (`check_icon_set`: no or two sources, malformed animations, invalid tints), and tag
    signatures to compare translations. Every `Issue` has an `IssueKind` with a stable code
    (`unknown-tag`, `invalid-color`...), shown by `Display`.
- `ramage-bevy`, the Bevy plugin:
  - `RamagePlugin`, with `.tags()`, `.fonts()` and `.icons()`, `.tag_sheet()` for a tag
    sheet written in Rust (`TagSheet::with`), and `with_default_paths` for `ui/tags.jsonc`,
    `ui/fonts.jsonc` and `ui/icons.jsonc`, the defaults of `ramage check`.
    `RamagePlugin::default()` loads no asset, and texts show without them.
  - Asset loaders for tag sheets (`extends` included), font sets and icon sets (atlas tiles
    are cut into their own images, labeled `name/0`, `name/1`... for an animation;
    `IconSetAsset` keeps the icon set as written in `data` and its icons as `IconAsset`s).
    They claim the extensions `tags.jsonc`, `fonts.jsonc`, `icons.jsonc` and `strings.jsonc`;
    ramage's own loads are typed and accept any file name. `LoadError::Dependency` keeps the
    error of the referenced asset as its `source`. Problems of the loaded assets (unknown
    font, invalid color, a `behavior` not registered in Rust...) are logged when they load.
    Editing any of them on disk (Bevy's `file_watcher` feature), or replacing a handle of
    `RamageAssets` (switching themes while the game runs), composes every text again.
  - `RichText` component: `RichText::literal`, `literal_with` (with `Args`), `key`,
    `key_with`, `plain` for text without markup, `attributed`, and `args_mut`, `None` for
    plain and attributed texts; it converts from `RichTextSource`. The markup becomes text
    spans and inline images, styled from the tag sheet (font variant or alias, color, size,
    underline, strikethrough, background) on top of the entity's own `TextFont` and
    `TextColor`. String arguments are escaped before they are inserted.
  - Composition: a text is composed again when its source, its base style, `RemSize`, the
    assets or the language change; setting the same source again does nothing, and removing
    `RichText` removes its spans. Spans are aligned by position: a span of the same kind
    (text or image) with the same behaviors keeps its entity and only its changed components
    are written, so a counter updated every frame keeps its entities, the components set by
    behaviors and the `TagInfo::spans` already sent. Sizes stay symbolic (`em` scales the
    current size in its own unit), so Bevy evaluates them and resizing the window needs no
    recomposition; icons sized from the viewport are computed again when the viewport of the
    text's UI camera changes. Each problem found while composing (unknown tag, icon or
    behavior, missing key, broken markup) is logged once per `App`.
  - `RamageSystems`, the public system sets (`Hover`, `Reveal`, `Animate`, `Compose`,
    `RevealLayout`), to order a game's systems around them: a `RichText` changed in
    `PostUpdate` before `RamageSystems::Compose` shows on the same frame.
  - `TagHovered`, `TagUnhovered` and `TagClicked` on interactive spans. They deref to a
    `TagInfo`: the tag's name, value, properties, spans, on-screen rectangles and `camera`
    (the UI camera of the text, to put a tooltip on the same camera; rectangles and
    `anchor()` are in logical coordinates of its render target, whatever the `UiScale`, like
    pointer positions); inline images inside a tag
    count too. `pointer` is a `Vec2`. Only the primary button clicks. A hovered tag gets
    `TagUnhovered` when it disappears (new text, `RichText` removed, entity despawned), but
    stays hovered, without events, when the text is recomposed and the same tag is still
    there. `TagInfo` and the tag and reveal events can be built by tests.
  - The `cursor` of the innermost hovered tag is set per window, from the pointers over that
    window; each window gets its own cursor back, and a pointer whose target is not a window
    (UI rendered into a texture) sets no cursor.
  - `hoverStyle` applied while a tag is hovered, `visitedStyle` while it is marked in the
    `VisitedTags` resource (`visited.mark(&event)` from a tag event, or `mark_key`), in every
    text, including texts composed later and texts recomposed under the pointer.
  - Behaviors: `register_tag_behavior` maps a span's `behavior` to a BSN patch applied to
    the spans it covers, and `App::register_tag_bundle` to a bundle; `TagBehaviors`
    implements `Debug`. Self-closing spans are kept in `RichTextState::points`.
  - Localization hooks: keyed texts are resolved in the active `Locale` (language and
    fallbacks) by the `Resolver` resource that adapters fill; a missing key shows the key.
    Changing the locale rebuilds every text and picks the font set's per-language
    `overrides`, negotiated only when the language or the font set changes.
    `LanguageFiles` helps adapters load per-language files. `Locale::negotiate` picks among
    the shipped languages those matching the player's (`fr-CA` finds `fr`, `en-GB` finds
    `en-US`), with `fluent-langneg`; `best_language` applies the same matching to one
    language, for the font set's `overrides` and the Yarn Spinner translation (`ja-JP` finds
    `ja`, `fr` finds `fr-FR`).
  - `strings-jsonc` feature: `RamageStringsPlugin`, a resolver over
    `locales/{lang}/strings.jsonc` string tables, reloaded when they change.
  - `Reveal` (typewriter effect): reveals a text at a given speed, one unit per grapheme or
    inline image, pauses on `[pause=…/]` (a span with `"behavior": "pause"`; consecutive
    pauses add up), `skip()`, `restart()` (marking the `RichText` changed does not restart
    it, since its content is the same), and emits `RevealFinished`. Self-closing spans,
    pauses included, trigger `RevealReachedTag` (`tag`, `value`, `properties`, `position`)
    when reached; after `skip()`, the remaining ones are announced in order, before
    `RevealFinished`. The text is laid out once and what the reveal needs is computed once
    per layout; glyphs, underlines, backgrounds and inline images are cut after layout.
  - `AnimatedIcon` plays animated icons.
  - `RichText`, `RichSpan`, `AnimatedIcon`, `Reveal`, `Locale`, `VisitedTags` and
    `RamageAssets` derive `Reflect` and are registered, so inspectors show them;
    `RichTextSource` is reflected as an opaque value.
  - The prelude exports the plugin, components, events and resources, `RamageSystems`,
    `Args`, `ArgValue`, `RichTextSource`, `TagInfo`, `TagSheet`, `TagDef`, `SpanTag`,
    `TextStyle` and `HexColor`.
- `ramage-fluent`: `RamageFluentPlugin` loads Fluent files, given as path patterns
  (`locales/{lang}/ui.ftl` by default), for the active locale and its fallbacks and installs
  a `FluentResolver` (on `fluent-bundle`: plurals, selectors, message attributes as
  `id.attribute` keys, no Unicode isolation marks). The resolver is rebuilt when the locale
  or a file changes.
- `ramage-yarn`, a Yarn Spinner integration for `bevy_yarnspinner` 0.10: `convert_line`
  (Yarn line → speaker name + `MarkedText`, Yarn's own markers dropped), so that terms in
  dialogue lines emit the usual tag events, and `RamageYarnPlugin`, which keeps the language
  of every dialogue runner in step with ramage's `Locale`. The dialogue box is left to each
  game: the `yarn` example has one to copy.
- `ramage-cli`, providing the `ramage check` command for CI: checks the tag sheet, fonts,
  icons and the files they reference, Fluent messages (select variants included), JSONC
  string tables and Yarn Spinner string tables, then compares translations (missing keys,
  different behavior tags, different style tags, undefined Fluent variables). Issues show
  their code; Fluent syntax errors are written as sentences (`The select expression must
  have a default variant`); `--reference` warns when it names a language without any
  string. Exits with status 1 on error, or on warning with `--deny-warnings`.
  `--source NAME=DIR` resolves `NAME://` paths, like a Bevy asset source registered under
  that name. `ramage schema DIR` writes the JSON Schemas of the asset files.
- `ramage-compat-tests`: runs each test line through Yarn Spinner 0.10 (compiler and
  runtime) and through `ramage-core`, and checks that both agree. Five deliberate
  differences, on inputs Yarn mishandles or rejects, are listed and checked too. Its
  `compare` binary (`just compare <lines>`) prints how both parse the given lines.
- Standalone example binaries in `examples/` (`cargo run -p <name>`): `rich-text` (styles,
  sizes, overlapping tags, icons, escaping, custom `pulse` and `shake` tags), `interactive`
  (tooltips, links, cursors, tag event log), `typewriter` (`Reveal`), `nested-tooltips`
  (spans driving `bevy_nested_tooltips`), `string-tables` (JSONC string tables with a
  fallback language), `fluent`, and `yarn` (a Fluent interface and a Yarn dialogue sharing
  one language and one tooltip; its dialogue box, in `src/dialogue.rs`, shows the speaker's
  name, reveals the line progressively, and offers options as clickable rich texts and
  number keys, to be copied and adapted). Each icon is written before the term it stands
  for: `[icon=wheat/] wheat`.
- Each example has its own `assets/` folder, with only what it uses: tag sheet, icon set,
  and depending on the example Fluent files or JSONC string tables in English and French, or
  a Yarn Spinner dialogue and its string tables. The DejaVu fonts (with their license) and
  the icon images live once in `examples/shared/`, read through a `shared://` asset source.
- CI workflow (format, Clippy, tests, check of every example's assets), `justfile` (`just ci`
  runs the same steps locally), pinned toolchain, README and MIT / Apache-2.0 licenses.
- JSON Schemas of the asset files in `schemas/` (rewritten by `just schemas`, checked by a
  test), mapped to the asset files in `.vscode/settings.json`.

### Documentation

- The root README presents the project and points to the guide, in the `ramage-bevy`
  README, which is also the crate documentation on docs.rs: its Rust examples are compiled
  as doctests. It covers behaviors (both registration forms, negative numbers), assets and
  loaders (types, extensions, theme switch), nested interactive tags, `source_location`,
  writing a localization adapter, scheduling and performance (what composes a text again),
  installing `ramage-cli` and the issue codes.
- The `ramage-core` crate docs describe the full markup syntax and its differences with
  Yarn Spinner. Examples cover `interpolate`, `placeholders`, `MarkedText::segments`,
  `Value`, `TableResolver`, `check_text`, `check_tag_sheet`, `FluentResolver::new`,
  `RichTextState` and `AnimatedIcon`; the API items cited by the READMEs link to their
  documentation.
- docs.rs builds every crate with all its features, and marks the items that need one
  (`assets`, `schema`, `strings-jsonc`...).
- The crates declare the repository, `https://github.com/adrien-bon/ramage`, and their
  READMEs link to it with absolute URLs.
