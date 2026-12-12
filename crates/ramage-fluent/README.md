# ramage-fluent

[Fluent](https://projectfluent.org) localization for [ramage](https://github.com/adrien-bon/ramage) rich text.

[`RamageFluentPlugin`] loads the `.ftl` files of the active [`Locale`] and its fallbacks, and installs a [`TextResolver`] backed by `fluent-bundle`: `RichText::key("iron-price")` shows the localized message, with plurals, selectors and message attributes. The resolver is rebuilt when the language or a file changes.

```rust
use bevy::prelude::*;
use ramage_bevy::prelude::*;
use ramage_fluent::RamageFluentPlugin;

App::new()
    .add_plugins((
        DefaultPlugins,
        RamagePlugin::default().tags("ui/tags.jsonc"),
        RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
    ))
    .insert_resource(Locale::new("fr").with_fallback("en"))
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn(RichText::key_with("iron-price", Args::new().with("pct", 18)));
    });
```

`RichText::key` takes no argument; `RichText::key_with` takes [`Args`], which `args_mut()` changes in place later on.

Markup goes through Fluent untouched: `{ }` belongs to Fluent, `[ ]` to ramage. String arguments are escaped first, so a player named `[b]Ada[/b]` is shown as written.

See the `fluent` and `yarn` [examples](https://github.com/adrien-bon/ramage/blob/main/examples/README.md).

<!-- Links to the API documentation, for GitHub and docs.rs alike. -->

[`Args`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/struct.Args.html
[`Locale`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/localization/struct.Locale.html
[`RamageFluentPlugin`]: https://docs.rs/ramage-fluent/latest/ramage_fluent/struct.RamageFluentPlugin.html
[`TextResolver`]: https://docs.rs/ramage-bevy/latest/ramage_bevy/trait.TextResolver.html
