# Runs what the CI runs.
ci: fmt clippy test core docs check-assets

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --workspace --all-features

# Tests the core crate without its optional features, then with each one.
core:
    cargo test -p ramage-core --no-default-features
    for feature in serde assets schema; do cargo test -p ramage-core --no-default-features --features "$feature" || exit 1; done

# Builds the documentation as docs.rs does: every feature, feature badges, warnings denied.
docs:
    RUSTDOCFLAGS="--cfg docsrs -D warnings" cargo doc --workspace --all-features --no-deps --exclude ramage-compat-tests

# Checks that the workspace builds on its minimum Rust version (`rust-version`), with no
# nightly feature, as users of the published crates build it.
# (The dev container's cargo config passes nightly flags: run it outside, or in CI.)
msrv:
    cargo +1.97.1 check --workspace --all-features --all-targets

# Checks the assets of every example; their fonts come from the `shared://` source.
# The showcase themes are checked as the tag sheet of the `rich-text` example they replace.
check-assets:
    for dir in examples/*/assets; do cargo run -q -p ramage-cli -- check "$dir" --source shared=examples/shared || exit 1; done
    for theme in tools/showcase/themes/*.tags.jsonc; do cargo run -q -p ramage-cli -- check examples/rich-text/assets --tags "$theme" --source shared=examples/shared || exit 1; done

# Records a showcase GIF into media/ from its timeline, tools/showcase/<scene>.txt.
gif scene:
    tools/showcase/record.sh {{scene}}

# Records every showcase GIF.
gifs:
    for timeline in tools/showcase/*.txt; do tools/showcase/record.sh "$(basename "$timeline" .txt)" || exit 1; done

# Rewrites the JSON Schemas of the asset formats, used by editors (see .vscode/settings.json).
schemas:
    cargo run -q -p ramage-cli -- schema schemas

# Measures parsing and segmenting a long text.
bench:
    cargo bench -p ramage-core

# Compares how ramage and Yarn Spinner parse the given lines.
compare *lines:
    cargo run -q -p ramage-compat-tests --bin compare -- {{lines}}
