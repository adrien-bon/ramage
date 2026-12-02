# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). All crates of
the workspace share the same version.

## [Unreleased]

### Added

- Cargo workspace with six crates: `gildtext-core`, `gildtext`, `gildtext-fluent`,
  `gildtext-yarn`, `gildtext-cli` and `gildtext-compat-tests`.
- `gildtext-core`, with no Bevy dependency:
  - Markup parser (`parse`, `parse_with_warnings`, `parse_lenient`) ported from Yarn Spinner's
    markup parser: opening, closing and self-closing tags, main values (`[term=iron_price]`),
    typed properties (integer, float, bool, string), close-all tag `[/]`, `[nomarkup]`,
    `\[`, `\]` and `\\` escapes, and Yarn's whitespace trimming after self-closing tags
    (`trimwhitespace`). Input is NFC-normalized and positions count grapheme clusters.
  - `MarkedText`: plain text plus possibly overlapping attribute ranges, and
    `MarkedText::segments` to cut it at every attribute boundary.
  - `escape` and `Args::escaped`, so that inserted values cannot inject tags.
  - `TextResolver` trait, the single point of contact with localization crates, and
    `NullResolver`.
  - `strings` module (`assets` feature): RON string tables with `{name}` placeholders, and
    `TableResolver` over them, with fallback languages.
  - `assets` feature: RON asset formats `TagSheet` (with `extends`), `FontSet` and `IconSet`,
    loaded with `from_ron`.
  - `validate` module: checks of texts (unknown or unclosed tags, inline tags that are not
    self-closing, unknown icons), tag sheets and font sets, and tag signatures to compare
    translations.
- `gildtext`, the Bevy plugin:
  - `GildTextPlugin`, with `.tags()`, `.fonts()` and `.icons()`, and asset loaders for tag
    sheets (`extends` included), font sets and icon sets (atlas tiles are cut into their own
    images). Editing any of them on disk recomposes every text (Bevy's `file_watcher`
    feature).
  - `RichText` component (`RichText::literal`, `RichText::attributed`): the markup becomes
    text spans and inline images, styled from the tag sheet (font variant or alias, color,
    size in px, em or rem, underline, strikethrough, background) on top of the entity's own
    `TextFont` and `TextColor`.
  - `TagEvent` (hover, unhover, click) on wrapper tags, with the tag's value, properties,
    spans and on-screen rectangles; inline images inside a tag count too. The window cursor
    follows the tag's `cursor`.
  - Custom tags: `register_tag_behavior` maps a `Custom("…")` tag to a BSN patch applied to
    the spans it covers; self-closing custom tags are kept in `RichTextState::points`.
  - Localization hooks: `RichText::key("…").arg("…", value)`, resolved in the active
    `Locale` (language and fallbacks) by the `Resolver` resource that adapters fill. String
    arguments are escaped first, so they cannot inject tags. Changing the locale rebuilds
    every text and picks the font set's per-language `overrides`; a missing key shows the
    key. `LanguageFiles` helps adapters load per-language files.
  - `strings-ron` feature: `GildTextStrings`, a resolver over
    `locales/{lang}/strings.ron` string tables, reloaded when they change.
  - `Reveal` (typewriter effect): reveals a text at a given speed, one unit per grapheme or
    inline image, pauses on `[pause=…/]` (a `Custom("pause")` tag), `skip()`, and emits
    `RevealFinished`. The text is laid out once; glyphs, underlines, backgrounds and inline
    images are cut after layout, so revealing never lays the text out again.
  - `basic` example: styles, a tooltip on hovered terms, links, icons and a custom tag.
- `gildtext-fluent`: `GildTextFluent` loads `locales/{lang}/*.ftl` files for the active
  locale and its fallbacks and installs a `FluentResolver` (on `fluent-bundle`: plurals,
  selectors, message attributes as `id.attribute` keys, no Unicode isolation marks). The
  resolver is rebuilt when the locale or a file changes. `fluent` example: language switch
  and plurals at runtime.
- `pulse` custom tag in the example tag sheet.
- `gildtext-yarn`, a Yarn Spinner dialogue view for `bevy_yarnspinner` 0.10:
  `convert_line` (Yarn line → speaker name + `MarkedText`, Yarn's own markers dropped) and
  `GildTextYarnPlugin`: a dialogue box with the speaker's name, the line revealed
  progressively, `Space` / `Enter` / click to show all then continue, options as clickable
  rich texts (also number keys), styled by `DialogueStyle`. Terms in dialogue lines emit the
  usual `TagEvent`s. The dialogue language follows gildtext's `Locale`. `dialogue` example.
- `gildtext-cli`, providing the `gildtext check` command for CI: checks the tag sheet,
  fonts, icons and the files they reference, Fluent messages (select variants included), RON
  string tables and Yarn Spinner string tables, then compares translations (missing keys, different behavior
  tags, different style tags, undefined Fluent variables). Exits with status 1 on error, or
  on warning with `--deny-warnings`.
- `gildtext-compat-tests`: runs each test line through Yarn Spinner 0.10 (compiler and
  runtime) and through `gildtext-core`, and checks that both agree. Five deliberate
  differences, on inputs Yarn mishandles or rejects, are listed and checked too.
- Standalone example binaries in `examples/` (`cargo run -p <name>`): `rich-text` (styles,
  sizes, overlapping tags, icons, escaping, custom `pulse` and `shake` tags), `interactive`
  (tooltips, links, cursors, `TagEvent` log), `typewriter` (`Reveal`), `nested-tooltips`
  (custom tags driving `bevy_nested_tooltips`), `string-tables` (RON string tables with a
  fallback language), `fluent`, `yarn`, and `fluent-yarn` (a Fluent interface and a Yarn
  dialogue sharing one language and one tooltip).
- Example assets in `assets/`: tag sheets, DejaVu fonts (with their license), icons, Fluent
  files and RON string tables in English and French, a Yarn Spinner dialogue and its string
  tables.
- CI workflow (format, Clippy, tests, asset check), `justfile` (`just ci` runs the same
  steps locally), pinned toolchain, README and MIT / Apache-2.0 licenses.
