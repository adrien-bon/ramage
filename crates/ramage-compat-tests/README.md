# ramage-compat-tests

Checks that `ramage-core` parses markup like [Yarn Spinner](https://yarnspinner.dev), except
the documented differences.
Not published.

Each test line is compiled and run by Yarn Spinner, then parsed by `ramage_core::parse`.
Both must give the same plain text and the same attributes, or both must fail. A few
deliberate differences are listed and checked too: ramage keeps the text as written, where
Yarn removes the whitespace after a self-closing tag that follows whitespace, and it handles
some inputs Yarn mishandles. See
`tests/equivalence.rs`.

The `compare` binary prints how both parse the given lines:

```sh
just compare "[b]bold[/b]" "a \[b] c"
```
