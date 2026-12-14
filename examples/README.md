# Examples

Each example is a standalone binary, a crate of its own in this folder. Run one from anywhere
in the workspace:

```sh
cargo run -p <name>
```

Each example reads its own `assets/` folder (tag sheet, icon set, string tables, Fluent
files, Yarn dialogue), with only what it uses, whatever directory it is started from. The
fonts and icon images, used by several of them, live once in [`shared/`](shared): each
example registers that folder as the `shared` asset source, and its `ui/fonts.jsonc` and
`ui/icons.jsonc` name `shared://fonts/DejaVuSans.ttf` or `shared://icons/iron.png`.
Bevy's `file_watcher` feature is on: edit an asset while an example runs and the texts
follow, without recompiling.

Every example builds its interface with `bsn!` scenes (`commands.spawn_scene`), the way the
[guide](../crates/ramage-bevy/README.md#texts-in-scenes) recommends.

`just check-assets` validates the assets of every example with `ramage check`.

Most examples add `showcase::ShowcasePlugin`: it records the animations of the main README
when the `SHOWCASE` environment variable is set, and does nothing otherwise. Ignore it when
copying an example (see [`tools/showcase`](../tools/showcase)).

| Example | Text source | Shows |
|---|---|---|
| [`rich-text`](#rich-text) | Literal markup | Styles, sizes, icons, escaping, tag behaviors |
| [`interactive`](#interactive) | Literal markup | Tooltips, links, cursors, tag events |
| [`typewriter`](#typewriter) | Literal markup | Progressive reveal |
| [`nested-tooltips`](#nested-tooltips) | Literal markup | Tooltips from `bevy_nested_tooltips` |
| [`string-tables`](#string-tables) | JSONC string tables | Localization without Fluent |
| [`fluent`](#fluent) | Fluent | Localized rich text, plurals |
| [`yarn`](#yarn) | Fluent and Yarn Spinner | Both together, as in a game; a dialogue box to copy |

## Plain markup

### `rich-text`

Rich text written in the code with `RichText::literal`, no localization. It shows:

- styles (bold, underline, strikethrough, highlight, colors);
- relative and nested sizes, and overlapping tags (`[b]bold [gold]bold gold[/b] gold[/gold]`);
- inline icons, including a tile cut from an atlas, that follow the text size, an animated icon (atlas frames) and an icon tinted with the text color of a hoverable link;
- `escape` of an untrusted value (a player name containing `[b]`), and literal `\[`, `\\`;
- two tags whose behavior is written in Rust and registered with
  `register_tag_behavior`: `[pulse]` changes the alpha of the span, `[shake]` moves its glyphs
  after layout, so the text is never laid out again.

Try editing `rich-text/assets/ui/tags.jsonc` (colors) or `rich-text/assets/ui/tags_base.jsonc`
(styles, pulled in with `extends`) while it runs.

### `interactive`

Interactive tags, whose behavior is data (`interactive/assets/ui/tags.jsonc`):

- hover a `[term]` to get a tooltip, itself rich text, placed under the term's rectangles. A
  term may hold an icon, or wrap over two lines and still have one tooltip;
- click a `[link]`: the game decides what it does (here, a status line), and marks it in
  `VisitedTags` so it keeps the `visitedStyle` color;
- terms and links light up under the pointer (`hoverStyle`, from the tag sheet alone);
- the cursor changes over terms and links;
- the right panel lists every tag event (`TagHovered`, `TagUnhovered`, `TagClicked`) as it happens.

### `typewriter`

`Reveal` displays a text character by character. Icons count as one character, `[pause=…/]`
waits, and underlines and highlights grow with the text. A counter shows `RevealFinished`
events.

| Key | Action |
|---|---|
| `Space` | Show everything, or start over once finished |
| `↑` / `↓` | Faster / slower |

### `nested-tooltips`

ramage with the [`bevy_nested_tooltips`](https://crates.io/crates/bevy_nested_tooltips) crate:
terms open tooltips, tooltips have terms of their own, and some words highlight a panel. The
bridge is two `span` tags with a Rust behavior, declared in `nested-tooltips/assets/ui/tags.jsonc` and written in
Rust in the example:

- `[tip=iron]iron[/tip]` puts the crate's `TooltipTermLink` on the span;
- `[hl=market]market board[/hl]` puts its `TooltipHighlightLink`, which highlights the panel
  carrying `TooltipHighlight(["market"])`.

The tooltip contents are written with the same markup and turned into the crate's
`TooltipsContent` with `ramage_bevy::core::parse`. The crate is headless: the example styles each
tooltip when it spawns (fonts, colors, border) and shows locked tooltips and highlighted panels
with a gold border.

A tooltip closes when the pointer has left it and its nested tooltips: the example closes the
parents the crate leaves open. Tooltips open on hover only: the crate's other activation, middle
click, is also the button that locks a tooltip.

| Key / button | Action |
|---|---|
| Hover a term | Open its tooltip (after 0.4 s) |
| Middle click a tooltip | Lock / unlock it; a locked tooltip can be dragged |

## Localization

### `string-tables`

The built-in resolver of the `strings-jsonc` feature: `RichText::key` looks up
`string-tables/assets/locales/{lang}/strings.jsonc`, `{name}` placeholders take the text's arguments (escaped).
German has no table, so it falls back to English. The last line is a missing key, shown as the
key itself.

| Key | Action |
|---|---|
| `L` | Next language: English, French, German (falls back to English) |

### `fluent`

`ramage-fluent`: the markup lives in `fluent/assets/locales/{lang}/ui.ftl`, Fluent inserts the
arguments.

- a player name with brackets is shown as written, and cannot inject tags;
- plural rules come from Fluent (in French, 0 is singular);
- a message attribute is read with the `message.attribute` key;
- hovering a term shows the Fluent message `tooltip-<term>`, localized rich text too.

| Key | Action |
|---|---|
| `L` | English / French |
| `↑` / `↓` | Number of crates (plurals) |

## Dialogue

### `yarn`

Fluent and Yarn Spinner together, as in a game: a market board from Fluent
(`yarn/assets/locales/{lang}/ui.ftl`) and a merchant dialogue from Yarn
(`yarn/assets/dialogue/merchant.yarn` and its French string table) share one tag sheet, one
`Locale` and one tooltip. The tooltip of a term is the Fluent message `tooltip-<term>`, whether
the term is on the board or in a dialogue line. It opens under the term in the upper half of
the screen, above it in the lower half.

`ramage-yarn` converts the lines and keeps the dialogue language in step with the `Locale`.
The dialogue box, in [`yarn/src/dialogue.rs`](yarn/src/dialogue.rs), is made to be copied
into a game and adapted: it shows the speaker, the line revealed progressively (markup, icons
and pauses included), and the options as clickable rich texts.

| Key | Action |
|---|---|
| `L` | English / French, for the board and the dialogue at once |
| `Space`, `Enter` or click | Show the whole line, then continue |
| `1`, `2`, … or click | Choose an option |
| `R` | Talk to the merchant again |
| `↑` / `↓` | Crates of wheat (plurals) |
