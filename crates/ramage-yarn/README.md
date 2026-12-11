# ramage-yarn

[Yarn Spinner](https://yarnspinner.dev) integration for [ramage](../../README.md), on `bevy_yarnspinner`. Yarn Spinner runs and translates the dialogue; this crate holds the glue that follows ramage's internals:

- `convert_line` turns a Yarn line into the speaker's name and a `MarkedText`, shown with `RichText::attributed`: dialogue lines use the same tag sheet, fonts, icons and tag events as the rest of the interface. Yarn's own markers (`character`, `nomarkup`, `select`...) are dropped.
- `RamageYarnPlugin` keeps the language of every dialogue runner in step with ramage's `Locale`, from the next line on.

The dialogue box itself (layout, colors, keys) belongs to each game. The `yarn` [example](../../examples/README.md) has one in [`examples/yarn/src/dialogue.rs`](../../examples/yarn/src/dialogue.rs): the speaker's name, the line revealed progressively, options as clickable rich texts. Copy it and adapt it.
