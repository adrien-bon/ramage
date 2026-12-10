# ramage-fluent

[Fluent](https://projectfluent.org) localization for [ramage](../../README.md) rich text.

`RamageFluentPlugin` loads the `.ftl` files of the active `Locale` and its fallbacks, and
installs a `TextResolver` backed by `fluent-bundle`: `RichText::key("iron-price")` shows the
localized message, with plurals, selectors and message attributes. The resolver is rebuilt
when the language or a file changes.

```rust
App::new()
    .add_plugins((
        DefaultPlugins,
        RamagePlugin::default().tags("ui/tags.jsonc"),
        RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
    ))
    .insert_resource(Locale::new("fr").with_fallback("en"));

commands.spawn(RichText::key_with("iron-price", Args::new().with("pct", 18)));
```

Markup goes through Fluent untouched: `{ }` belongs to Fluent, `[ ]` to ramage. String
arguments are escaped first, so a player named `[b]Ada[/b]` is shown as written.

See the `fluent` and `fluent-yarn` [examples](../../examples/README.md).
