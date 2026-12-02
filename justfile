# Runs what the CI runs.
ci: fmt clippy test check-assets

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --workspace --all-features

check-assets:
    cargo run -p gildtext-cli -- check assets

# Compares how gildtext and Yarn Spinner parse the given lines.
compare *lines:
    cargo run -q -p gildtext-compat-tests --example compare -- {{lines}}
