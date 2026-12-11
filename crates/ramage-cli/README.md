# ramage-cli

`ramage check`, the validation tool of [ramage](https://github.com/adrien-bon/ramage), meant for CI, and `ramage schema`, which writes the JSON Schemas of the asset files. The binary is called `ramage`:

```sh
cargo install ramage-cli
ramage check assets/
```

It checks the tag sheet, fonts and icons and the files they reference, then every Fluent message, JSONC string table and Yarn Spinner string table under the asset root:

- tags exist and are closed;
- icons exist and are well formed (one source, a valid animation and tint);
- every translation of a string uses the same behavior tags (`[term=…]`, icons) and the same variables.

Each issue shows a stable code in brackets, such as `[unknown-tag]`, `[invalid-color]` or `[missing-translation]`, to filter a category of issues. It exits with status 1 on errors, or on warnings with `--deny-warnings`. Paths written `name://…` are read from the folder given with `--source name=DIR`, as Bevy reads them from an asset source. `ramage check --help` lists the other options.

`ramage schema DIR` writes the JSON Schemas of the asset files into `DIR`, for completion and checks in editors (see "Editor support" in the [`ramage-bevy` guide](https://github.com/adrien-bon/ramage/blob/main/crates/ramage-bevy/README.md#editor-support)).
