# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). All crates of
the workspace share the same version.

## [Unreleased]

### Changed

- Functions and builder methods whose only effect is their result are `#[must_use]`
  (`RamagePlugin::tags`, `Args::with`, `Locale::with_fallback`, `TagSheet::with`, `parse`,
  `escape`...): a builder call whose result is dropped is now a warning.
- `Args::escaped` returns a `Cow<Args>`, borrowed when no string needs escaping: composing a
  text or resolving a key no longer copies its arguments.
- Each problem found while composing (unknown tag, icon or behavior, missing key, broken
  markup) is logged once per `App`, instead of once per process for some and at every
  recomposition for the markup ones: a text with an unclosed tag updated every frame logs one
  warning.
- Composition no longer negotiates the font set's `overrides` language every frame, only when
  the language or the font set changes. A running reveal no longer rebuilds hash maps every
  frame: what it needs is computed once per layout.
- The parser computes the grapheme positions of the tags in one pass, instead of counting the
  text again at every tag: 80 times faster on 10 KB with 500 tags. `MarkedText::segments`
  sweeps the boundaries once (4 times faster). `cargo bench -p ramage-core` measures both.
- `IconAtlas::tiles` returns a `Cow<[u32]>`, borrowing the frames of an animation.
- `LoadError::Dependency` keeps the error of the referenced asset as its `source`, instead of
  a `message` string.
- `ramage check` warns when `--reference` names a language without any string, and shows
  Fluent syntax errors as sentences (`The select expression must have a default variant`)
  instead of their debug form.
- The published crates declare `rust-version = "1.97"`, the minimum of Bevy 0.20. The
  repository still builds with its pinned nightly; CI also checks the workspace on stable.

- The parser keeps the text as written: a self-closing tag that follows whitespace no longer
  removes the whitespace after it, as Yarn Spinner does. `trimwhitespace` is an ordinary
  property; `TRIM_WHITESPACE_PROPERTY` and `ParseErrorKind::TrimWhitespaceNotBool` are
  removed. Yarn Spinner dialogue is unchanged, since Yarn parses it. The examples put each
  icon before the term it stands for: `[icon=wheat/] wheat`.
- The JSONC asset files are written in camelCase: kinds (`style`, `span`, `inline`), fields
  (`hoverStyle`, `visitedStyle`, `onHover`, `onClick`, `boldItalic`) and values
  (`{ "variant": "bold" }`, `{ "em": 1.2 }`, `{ "emit": "…" }`, `"cursor": "pointer"`,
  `"source": "icon"`, `{ "image": … }`, `{ "atlas": … }`). The JSON Schemas follow.
- `Wrapper` and `Custom` tags are merged into one `span` kind whose fields are all optional,
  `behavior` included. A `span` is interactive when it has `onHover`, `onClick`, `cursor`,
  `hoverStyle` or `visitedStyle` (a former `Wrapper` with only a `style` is not anymore). Every
  self-closing `span` triggers `RevealReachedTag`, with or without a behavior.
- `FontVariant` replaces variant names given as strings: `FontVariant::ALL` replaces
  `FONT_VARIANTS`, `FontFamily::variant` takes a `FontVariant` and `FontFamily::files` yields
  them.
- Every validation `Issue` has an `IssueKind`, with a stable code (`unknown-tag`,
  `invalid-color`...) shown by `Display` and by `ramage check`.

- `RichText::arg` and `RichText::set_arg` are replaced by `RichText::literal_with` and
  `RichText::key_with`, which take `Args`, and `RichText::args_mut`, `None` for plain and
  attributed texts. `RichText` converts from `RichTextSource`.
- `ArgValue` keeps integers exact (`ArgValue::Integer(i64)`) and has `ArgValue::Bool`; it
  converts from every integer type, `bool`, `char`, `&String` and `Cow<str>`.
- `TagHovered::pointer` is a `Vec2`, like `TagClicked::pointer`. `RevealReachedTag` carries
  `tag`, `value`, `properties` and `position`, named like the fields of `TagInfo`. `TagInfo`
  and the tag and reveal events are no longer `#[non_exhaustive]`: tests can build them.
- The asset loaders claim the compound extensions `tags.jsonc`, `fonts.jsonc`, `icons.jsonc`
  and `strings.jsonc` only. ramage's own loads are typed and accept any file name.
- The prelude no longer re-exports `bsn`; it adds `Args`, `ArgValue`, `RamageAssets`,
  `RichTextSource`, `TagInfo`, `TagSheet`, `TagDef`, `SpanTag`, `TextStyle` and `HexColor`.
- Recomposing a text keeps the entities of unchanged spans. Spans are aligned by position: a
  span of the same kind (text or image) with the same behaviors keeps its entity, and only
  its changed components are written; the others are spawned again in place. A counter
  updated every frame no longer respawns the text, the components set by behaviors stay, and
  the `TagInfo::spans` already sent stay valid.
- The `cursor` of a tag is set per window, from the pointers over that window: with several
  windows, only the one under the pointer changes, and each window gets its own cursor back.
  A pointer whose target is not a window (UI rendered into a texture) sets no cursor.

### Added

- Documentation: the full markup syntax, and its differences with Yarn Spinner, in the
  `ramage-core` crate docs; guide sections on writing a localization adapter and on
  scheduling and performance (what composes a text again); examples on `interpolate`,
  `placeholders`, `MarkedText::segments`, `Value`, `TableResolver`, `check_text`,
  `check_tag_sheet`, `FluentResolver::new`, `RichTextState` and `AnimatedIcon`; the API items
  cited by the READMEs link to their documentation.
- docs.rs builds every crate with all its features, and marks the items that need one
  (`assets`, `schema`, `strings-jsonc`...).
- `TagBehaviors` implements `Debug` (the names of the registered behaviors).
- `Args::len` and `Args::remove`; `Args` implements `FromIterator` and `Extend` of
  `(name, value)` pairs, and `IntoIterator` by reference.
- `RamageSystems`, the public system sets of ramage (`Hover`, `Reveal`, `Animate`, `Compose`,
  `RevealLayout`), to order a game's systems around them: a `RichText` changed in `PostUpdate`
  before `RamageSystems::Compose` shows on the same frame. In the prelude.
- `RichText`, `RichSpan`, `AnimatedIcon`, `Reveal`, `Locale`, `VisitedTags` and
  `RamageAssets` derive `Reflect` and are registered: inspectors show them. `RichTextSource`
  is reflected as an opaque value.
- `RamagePlugin::with_default_paths`: the tag sheet, font set and icon set at
  `ui/tags.jsonc`, `ui/fonts.jsonc` and `ui/icons.jsonc`, the defaults of `ramage check`.
- `MarkedText` implements `FromStr`: `"[b]iron[/b]".parse::<MarkedText>()`.
- `Value::as_u32` and `TagArgs::int`, for integer properties.
- `Reveal::restart`: reveals the same text again from the start, its pauses and self-closing
  tags included. Marking the `RichText` changed does not restart a reveal, since its content is
  the same.
- `TagInfo::camera`: the UI camera of the text, to put a tooltip on the same camera
  (`UiTargetCamera`). `TagInfo::rects` and `anchor()` are documented in logical coordinates of
  the render target of that camera, which they already were.
- Sizes relative to the viewport: `{ "vw": 2 }`, `{ "vh": 3 }`, `{ "vmin": 2 }` and
  `{ "vmax": 2 }` (`Size::Vw`, `Vh`, `Vmin`, `Vmax`). Sizes stay symbolic: `em` scales the
  current size in its own unit (a base in `FontSize::Vw` stays in `vw`), so Bevy evaluates them
  and resizing the window needs no recomposition. Icons sized from the viewport are computed
  again when the viewport of the text's UI camera changes. A base `TextFont` in a viewport unit
  is no longer silently treated as `1 rem`, and `rem` sizes stay `FontSize::Rem`.
- Richer icons. An icon is a flat object with one source, `image` or `atlas`; an atlas has
  `padding` and `offset` around its tiles, and shows one tile (`index`) or an animation
  (`frames` and `fps`, played by the `AnimatedIcon` component). Every icon can have a `tint`
  (a color, or `"text"` for the color of the text around it, hover and visited styles
  included), a `height` and `width` that replace the `inline` tag's, and `flipX` / `flipY`.
  `IconSetAsset` keeps the icon set as written (`data`) and its icons as `IconAsset`s.
  `validate::check_icon_set` reports icons with no or two sources (`icon-source`), malformed
  animations (`icon-frames`) and invalid tints (`invalid-color`), in `ramage check` and when
  the icon set loads. The frames of an animation are labeled `name/0`, `name/1`...
- `ramage_core::source_location` gives the line, column and byte offset of a parser source
  position.
- `App::register_tag_bundle`: a tag behavior that inserts a bundle, next to the `bsn!` form
  of `register_tag_behavior`.
- A `behavior` named in the tag sheet but not registered in Rust is reported when the sheet
  loads.
- Cargo workspace with six crates: `ramage-core`, `ramage-bevy`, `ramage-fluent`,
  `ramage-yarn`, `ramage-cli` and `ramage-compat-tests`.
- `ramage-core`, with no Bevy dependency:
  - Markup parser (`parse`, `parse_with_warnings`, `parse_lenient`) compatible with Yarn
    Spinner's markup syntax: opening, closing and self-closing tags, main values
    (`[term=iron_price]`), typed properties (integer, float, bool, string), close-all tag
    `[/]`, `[nomarkup]`, and `\[`, `\]` and `\\` escapes. Input is
    NFC-normalized and positions count grapheme clusters.
  - `MarkedText`: plain text plus possibly overlapping attribute ranges, and
    `MarkedText::segments` to cut it at every attribute boundary. A self-closing tag lists the
    ranges around it by where its tags are written (`Attribute::encloses`, using
    `Attribute::close_source_position`): `[term]wheat[icon/][/term]` puts the icon inside the
    term, `[term]wheat[/term][icon/]` does not.
  - `escape` and `Args::escaped`, so that inserted values cannot inject tags.
  - `TextResolver` trait, the single point of contact with localization crates (`resolve`,
    and `revision`, 0 by default), and `NullResolver`.
  - `interpolate` and `placeholders`, for `{name}` placeholders.
  - `strings` module (`assets` feature): JSONC string tables with `{name}` placeholders, and
    `TableResolver` over them, with fallback languages.
  - `assets` feature: asset formats `TagSheet` (with `extends`), `FontSet` and `IconSet`,
    written in JSONC (JSON with `//` and `/* */` comments) and loaded with `from_jsonc`, whose
    `JsoncError` gives the line and column. Tags are `Style`, `Wrapper`, `Inline` or `Custom`
    (with a `behavior` name); a custom tag can also have a style, `on_hover`, `on_click` and a cursor. `Wrapper` and
    `Custom` tags can have a `hover_style` and a `visited_style`; validation warns that their
    `font` and `size` are ignored. Colors
    (`HexColor`) and font variants (`FontVariant`) are typed, but a malformed one does not
    make the file fail: it is kept, reported by validation, and ignored when rendering.
  - `schema` feature: `assets::json_schemas`, the JSON Schemas (draft-07) of the tag sheet,
    font set, icon set and string tables, generated from the Rust types and tuned for
    editors: completion of fields and tag kinds, documentation on hover, checks of unknown
    fields and malformed colors.
  - Public enums and error types that will grow are `#[non_exhaustive]`.
  - `validate` module: checks of texts (unknown or unclosed tags, inline tags that are not
    self-closing, unknown icons), tag sheets and font sets, and tag signatures to compare
    translations.
- `ramage-bevy`, the Bevy plugin:
  - `RamagePlugin`, with `.tags()`, `.fonts()` and `.icons()`, and asset loaders for tag
    sheets (`extends` included), font sets and icon sets (atlas tiles are cut into their own
    images). Editing any of them on disk recomposes every text (Bevy's `file_watcher`
    feature). Problems of the tag sheet and the font set (unknown font, invalid color...) are
    logged when they load.
  - `RichText` component (`RichText::literal`, `RichText::plain` for text without markup,
    `RichText::attributed`): the markup becomes
    text spans and inline images, styled from the tag sheet (font variant or alias, color,
    size in px, em or rem, underline, strikethrough, background) on top of the entity's own
    `TextFont` and `TextColor`. A text is composed again when its source, its base style,
    `RemSize`, the assets or the language change; setting the same source again does nothing.
    Removing `RichText` removes its spans. Literal texts take `{name}` arguments too
    (`.arg("name", value)`), escaped like those of localized texts.
  - `RamagePlugin::tag_sheet` for a tag sheet written in Rust (`TagSheet::with`).
    `RamagePlugin::default()` loads no asset: the tag sheet, fonts and icons are given with
    `.tags()`, `.fonts()` and `.icons()`, and texts show without them.
  - Replacing a handle of `RamageAssets` composes every text again, even when the new asset
    is already loaded (switching themes while the game runs).
  - `TagHovered`, `TagUnhovered` and `TagClicked` on wrapper tags, and custom tags with
    `on_hover` or `on_click`. They deref to a `TagInfo`: the tag's name, value, properties,
    spans and on-screen rectangles; inline images inside a tag count too. Only the primary
    button clicks. A hovered tag gets `TagUnhovered` when it disappears (new text, `RichText`
    removed, entity despawned), but stays hovered, without events, when the text is
    recomposed and the same tag is still there. The window cursor follows the `cursor` of the
    innermost hovered tag.
  - `hover_style` applied while a tag is hovered, `visited_style` while it is marked in the
    `VisitedTags` resource (`visited.mark(&event)` from a tag event, or `mark_key`), in every
    text, including texts composed later and texts recomposed under the pointer.
  - Custom tags: `register_tag_behavior` maps a `Custom(behavior: "…")` tag to a BSN patch
    applied to the spans it covers; self-closing custom tags are kept in `RichTextState::points`.
  - Localization hooks: `RichText::key("…").arg("…", value)`, resolved in the active
    `Locale` (language and fallbacks) by the `Resolver` resource that adapters fill. String
    arguments are escaped first, so they cannot inject tags. Changing the locale rebuilds
    every text and picks the font set's per-language `overrides`; a missing key shows the
    key. `LanguageFiles` helps adapters load per-language files. `Locale::negotiate`
    picks among the shipped languages those matching the player's (`fr-CA` finds `fr`,
    `en-GB` finds `en-US`), with `fluent-langneg`. `best_language` applies the same
    matching to one language: the font set's `overrides` and the Yarn Spinner translation
    use it (`ja-JP` finds `ja`, `fr` finds `fr-FR`).
  - `strings-jsonc` feature: `RamageStringsPlugin`, a resolver over
    `locales/{lang}/strings.jsonc` string tables, reloaded when they change.
  - `Reveal` (typewriter effect): reveals a text at a given speed, one unit per grapheme or
    inline image, pauses on `[pause=…/]` (a `Custom(behavior: "pause")` tag; consecutive
    pauses add up), `skip()`, and emits `RevealFinished`. Self-closing custom tags, pauses
    included, trigger `RevealReachedTag` when reached; after `skip()`, the remaining ones are announced
    in order, before `RevealFinished`. The text is laid out once; glyphs, underlines, backgrounds and inline
    images are cut after layout, so revealing never lays the text out again.
- `ramage-fluent`: `RamageFluentPlugin` loads Fluent files, given as path patterns
  (`locales/{lang}/ui.ftl` by default), for the active locale and its fallbacks and installs a `FluentResolver` (on `fluent-bundle`: plurals,
  selectors, message attributes as `id.attribute` keys, no Unicode isolation marks). The
  resolver is rebuilt when the locale or a file changes.
- `ramage-yarn`, a Yarn Spinner integration for `bevy_yarnspinner` 0.10:
  `convert_line` (Yarn line → speaker name + `MarkedText`, Yarn's own markers dropped), so
  that terms in dialogue lines emit the usual tag events, and `RamageYarnPlugin`, which keeps
  the language of every dialogue runner in step with ramage's `Locale`. The dialogue box is
  left to each game: the `yarn` example has one to copy.
- `ramage-cli`, providing the `ramage check` command for CI: checks the tag sheet,
  fonts, icons and the files they reference, Fluent messages (select variants included), JSONC
  string tables and Yarn Spinner string tables, then compares translations (missing keys, different behavior
  tags, different style tags, undefined Fluent variables). Exits with status 1 on error, or
  on warning with `--deny-warnings`. `--source NAME=DIR` resolves `NAME://` paths, like a
  Bevy asset source registered under that name. `ramage schema DIR` writes the JSON Schemas
  of the asset files.
- `ramage-compat-tests`: runs each test line through Yarn Spinner 0.10 (compiler and
  runtime) and through `ramage-core`, and checks that both agree. Five deliberate
  differences, on inputs Yarn mishandles or rejects, are listed and checked too. Its
  `compare` binary (`just compare <lines>`) prints how both parse the given lines.
- Standalone example binaries in `examples/` (`cargo run -p <name>`): `rich-text` (styles,
  sizes, overlapping tags, icons, escaping, custom `pulse` and `shake` tags), `interactive`
  (tooltips, links, cursors, tag event log), `typewriter` (`Reveal`), `nested-tooltips`
  (custom tags driving `bevy_nested_tooltips`), `string-tables` (JSONC string tables with a
  fallback language), `fluent`, and `yarn` (a Fluent interface and a Yarn dialogue
  sharing one language and one tooltip; its dialogue box, in `src/dialogue.rs`, shows the
  speaker's name, reveals the line progressively, and offers options as clickable rich texts
  and number keys, to be copied and adapted).
- Each example has its own `assets/` folder, with only what it uses: tag sheet, icon set,
  and depending on the example Fluent files or JSONC string tables in English and French, or
  a Yarn Spinner dialogue and its string tables. The DejaVu fonts (with their license) and
  the icon images live once in `examples/shared/`, read through a `shared://` asset source.
- CI workflow (format, Clippy, tests, check of every example's assets), `justfile` (`just ci` runs the same
  steps locally), pinned toolchain, README and MIT / Apache-2.0 licenses.
- JSON Schemas of the asset files in `schemas/` (rewritten by `just schemas`, checked by a
  test), mapped to the asset files in `.vscode/settings.json`.

### Documentation

- The guide moves from the root README to the `ramage-bevy` README, which is also the crate
  documentation on docs.rs: its Rust examples are compiled as doctests. It gains sections on
  behaviors (both registration forms, negative numbers), assets and loaders (types,
  extensions, theme switch), nested interactive tags, `source_location`, installing
  `ramage-cli` and the issue codes. The root README keeps the presentation and points to it.
- The crates declare the repository, `https://github.com/adrien-bon/ramage`, and their READMEs
  link to it with absolute URLs.
