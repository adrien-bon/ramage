# Runs what the CI runs.
ci: fmt clippy test check-assets

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --workspace --all-features

# Checks the assets of every example; their fonts come from the `shared://` source.
check-assets:
    for dir in examples/*/assets; do cargo run -q -p ramage-cli -- check "$dir" --source shared=examples/shared || exit 1; done

# Compares how ramage and Yarn Spinner parse the given lines.
compare *lines:
    cargo run -q -p ramage-compat-tests --bin compare -- {{lines}}
