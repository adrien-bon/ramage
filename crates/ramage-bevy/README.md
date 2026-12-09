# ramage-bevy

Data-driven rich text for Bevy UI, the main crate of [ramage](../../README.md).

Add `RamagePlugin`, then spawn `RichText` entities. A JSONC tag sheet declares what each tag
does: style, hoverable or clickable term, inline icon, or custom behavior written in Rust.
Fonts and icons are declared in two more JSONC files. All three are Bevy assets, reloaded when
they change on disk.

```rust
App::new()
    .add_plugins((
        DefaultPlugins,
        RamagePlugin::default()
            .tags("ui/tags.jsonc")
            .fonts("ui/fonts.jsonc")
            .icons("ui/icons.jsonc"),
    ))
    .add_observer(|event: On<TagHovered>| info!("hovered {}", event.name));

commands.spawn(RichText::literal("The [term=iron_price]iron[/term] price rises"));
```

It also provides tag events (`TagHovered`, `TagUnhovered`, `TagClicked`), visited links,
progressive reveal (`Reveal`), and the `Locale` resource used by localization crates. The
`strings-jsonc` feature adds a built-in resolver over JSONC string tables, for games that do not
use Fluent.

See the [examples](../../examples/README.md).
