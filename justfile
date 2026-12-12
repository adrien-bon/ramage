# Runs what the CI runs.
ci: fmt clippy test core check-assets

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --workspace --all-features

# Tests the core crate without its optional features.
core:
    cargo test -p ramage-core --no-default-features

# Checks the assets of every example; their fonts come from the `shared://` source.
check-assets:
    for dir in examples/*/assets; do cargo run -q -p ramage-cli -- check "$dir" --source shared=examples/shared || exit 1; done

# Rewrites the JSON Schemas of the asset formats, used by editors (see .vscode/settings.json).
schemas:
    cargo run -q -p ramage-cli -- schema schemas

# Compares how ramage and Yarn Spinner parse the given lines.
compare *lines:
    cargo run -q -p ramage-compat-tests --bin compare -- {{lines}}
