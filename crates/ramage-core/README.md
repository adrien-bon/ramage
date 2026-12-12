# ramage-core

The Bevy-free core of [ramage](https://github.com/adrien-bon/ramage): it parses rich text markup and holds the asset formats.

- `parse` turns a string with BBCode-like markup (`The [b]iron[/b] price rises`) into a `MarkedText`: plain text plus possibly overlapping attribute ranges. Its syntax and output match the [Yarn Spinner](https://yarnspinner.dev) markup parser, except that the text is kept as written: Yarn removes the whitespace after a self-closing tag that follows whitespace.
- `escape` and `interpolate` insert untrusted values and fill `{name}` placeholders.
- `TextResolver` is the single point of contact with localization crates.
- With the `assets` feature: the JSONC formats (`TagSheet`, `FontSet`, `IconSet`), their validation, and simple string tables.

The full markup syntax, and the few points where it deliberately differs from Yarn Spinner's, are described in the [crate documentation](https://docs.rs/ramage-core/latest/ramage_core/#markup).

```rust
let marked = ramage_core::parse("The [b]iron[/b] price rises").unwrap();
assert_eq!(marked.text(), "The iron price rises");
```

| Feature | Adds |
|---|---|
| `serde` | Serialization of `MarkedText`, `Attribute` and `Value` |
| `assets` | Asset formats, JSONC loading and validation (implies `serde`) |
| `schema` | JSON Schemas of the asset formats, for editors (implies `assets`) |
