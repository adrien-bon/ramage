# ramage-yarn

[Yarn Spinner](https://yarnspinner.dev) integration for [ramage](https://github.com/adrien-bon/ramage), on [`bevy_yarnspinner`](https://crates.io/crates/bevy_yarnspinner). Yarn Spinner runs and translates the dialogue; this crate holds the glue that follows ramage's internals:

- [`convert_line`] turns a Yarn line into the speaker's name and a [`MarkedText`], shown with `RichText::attributed`: dialogue lines use the same tag sheet, fonts, icons and tag events as the rest of the interface, so one tooltip observer covers both. Yarn's own markers (`character`, `nomarkup`, `select`...) are dropped.
- [`RamageYarnPlugin`] keeps the language of every dialogue runner in step with ramage's [`Locale`], from the next line on.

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

- Write the dialogue in `.yarn` files with the same tags as the interface.
- Translations are Yarn string tables (`dialogue/*.csv`), declared on `YarnSpinnerPlugin` with `Localizations`. `ramage check` also checks them.
- The dialogue box itself (layout, colors, keys) belongs to each game. The [`yarn` example](https://github.com/adrien-bon/ramage/tree/main/examples/yarn) has one in [`examples/yarn/src/dialogue.rs`](https://github.com/adrien-bon/ramage/blob/main/examples/yarn/src/dialogue.rs): the speaker's name in its own box, the line revealed progressively with [`Reveal`] (declare `"pause": { "span": { "behavior": "pause" } }` in the tag sheet for `[pause=0.5/]`), options as clickable rich texts. `Space`, `Enter` or a click shows the whole line, then continues. Copy it and adapt it.

The rest of the markup, tags and events is described in the [`ramage-bevy` guide](https://github.com/adrien-bon/ramage/blob/main/crates/ramage-bevy/README.md).

<!-- Links to the API documentation, for GitHub and docs.rs alike. -->

[`Locale`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/localization/struct.Locale.html
[`MarkedText`]: https://docs.rs/ramage-core/latest/ramage_core/struct.MarkedText.html
[`RamageYarnPlugin`]: https://docs.rs/ramage-yarn/latest/ramage_yarn/struct.RamageYarnPlugin.html
[`Reveal`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/reveal/struct.Reveal.html
[`convert_line`]: https://docs.rs/ramage-yarn/latest/ramage_yarn/fn.convert_line.html
