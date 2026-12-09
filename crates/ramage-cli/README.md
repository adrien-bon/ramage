# ramage-cli

`ramage check`, the validation tool of [ramage](../../README.md), meant for CI, and
`ramage schema`, which writes the JSON Schemas of the asset files.

```sh
ramage check assets/
```

It checks the tag sheet, fonts and icons and the files they reference, then every Fluent
message, JSONC string table and Yarn Spinner string table under the asset root:

- tags exist and are closed;
- icons exist;
- every translation of a string uses the same behavior tags (`[term=…]`, icons) and the same
  variables.

It exits with status 1 on errors, or on warnings with `--deny-warnings`. Paths written
`name://…` are read from the folder given with `--source name=DIR`, as Bevy reads them from
an asset source. `ramage check --help` lists the other options.

`ramage schema DIR` writes the JSON Schemas of the asset files into `DIR`, for completion
and checks in editors (see "Editor support" in the [main README](../../README.md)).
