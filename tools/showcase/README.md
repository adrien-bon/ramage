# showcase

Records the GIFs of the [Showcase](../../README.md#showcase) section from the examples themselves.

Each filmed example adds `ShowcasePlugin` in one line. Without the `SHOWCASE` environment variable, the plugin does nothing. With `SHOWCASE=<timeline>`, the app runs with a fixed time step (30 frames per second, whatever the speed of the machine), replays the timeline, saves every recorded frame as a PNG file, and exits.

## Recording

```sh
just gif interactive   # tools/showcase/record.sh interactive
just gifs              # every timeline of this folder
```

`record.sh <scene>` builds the example named in `<scene>.txt`, runs it with the timeline, and encodes `target/showcase/<scene>/frame_*.png` into `media/<scene>.gif` with `make_gif.sh`, which needs [gifski](https://gif.ski) (`cargo binstall gifski`). The example opens a window: recording needs a display.

The files a timeline overwrites with `copy` are saved before the run and put back afterwards.

## Timelines

A scene is a file `<scene>.txt` in this folder: one event per line, `<seconds> <action> [args...]`, `#` starts a comment. Events are sorted by time; events at the same time keep their order. The header gives:

```text
# example: interactive        package of the example to run (required)
# args: ...                   arguments passed to the example (optional)
# gif: 20 900 80              GIF frame rate, width and quality (default: 20 720 70)
```

The GIF frame rate should divide 30 (10, 15 or 30), or be 20, which drops one frame out of three.

| Action | Effect |
| --- | --- |
| `window <w> <h>` | Window size, in logical pixels. If the window manager makes it smaller, the scale factor is adjusted so the layout stays the same |
| `record` | Start saving frames |
| `caption <text…>` | Caption at the bottom of the window, in ramage markup with the example's tag sheet (escape brackets: `\[`); empty to hide it |
| `caption_at <top\|bottom> [pixels]` | Where the caption is shown: its distance to the top or bottom of the window (default 16) |
| `press <KeyCode>` / `release <KeyCode>` | Press or release a key (`KeyL`, `Space`, `ArrowUp`, `Digit1`…), shown in a badge |
| `tap <KeyCode>` | Press a key, release it on the next frame |
| `move <seconds> span <text…>` | Move the pointer, smoothly, to the first span (in reading order) whose text is `<text…>` |
| `move <seconds> nth_span <n> <text…>` | Same, to the `n`-th such span, from 0 |
| `move <seconds> icon <n>` | Same, to the `n`-th inline image on screen, from 0 |
| `move <seconds> point <x> <y>` | Same, to a point of the window |
| `click` / `middle_click` | Press and release a pointer button where the pointer is |
| `copy <src> <dst>` | Copy a file, paths relative to the repository root: an asset copied over an example's asset is reloaded while it runs |
| `end` | Stop recording and exit |

The pointer enters from below the window on its first `move`. A cursor is drawn in its place, since a screenshot does not show the system one, with the arrow, hand or help image of the cursor ramage sets over a tag. The window's cursor position follows the pointer too, for code that reads it (`bevy_nested_tooltips` places its tooltips with it): the system cursor moves with it, so leave the mouse alone while a scene records.
