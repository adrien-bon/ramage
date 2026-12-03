# Runs what the CI runs.
ci: fmt clippy test check-assets

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --workspace --all-features

check-assets:
    cargo run -p ramage-cli -- check assets

# Compares how ramage and Yarn Spinner parse the given lines.
compare *lines:
    cargo run -q -p ramage-compat-tests --example compare -- {{lines}}
