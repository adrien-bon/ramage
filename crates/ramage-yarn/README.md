# ramage-yarn

A [Yarn Spinner](https://yarnspinner.dev) dialogue view for [ramage](../../README.md), on
`bevy_yarnspinner`.

Yarn Spinner runs and translates the dialogue; `RamageYarnPlugin` displays it as rich text,
with the same tag sheet, fonts, icons and tag events as the rest of the interface:

- the speaker's name in its own box, and the line revealed progressively, `[pause=…/]`
  included;
- `Space`, `Enter` or a click shows the whole line, then continues;
- options are clickable rich texts, also chosen with the number keys;
- the dialogue language follows ramage's `Locale`.

See the `yarn` and `fluent-yarn` [examples](../../examples/README.md).
