# ramage-compat-tests

Checks that `ramage-core` parses markup exactly like [Yarn Spinner](https://yarnspinner.dev).
Not published.

Each test line is compiled and run by Yarn Spinner, then parsed by `ramage_core::parse`.
Both must give the same plain text and the same attributes, or both must fail. A few
deliberate differences, on inputs Yarn mishandles, are listed and checked too. See
`tests/equivalence.rs`.

The `compare` binary prints how both parse the given lines:

```sh
just compare "[b]bold[/b]" "a \[b] c"
```
