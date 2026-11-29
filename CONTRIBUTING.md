# Contributing

Thanks for helping improve `indus`.

## Getting started

```bash
git clone https://github.com/sudhi001/indus && cd indus
cargo build
cargo run -- --help
```

You need the stable Rust toolchain. The minimum supported version is set by `rust-version`
in `Cargo.toml`. On Linux, building with keychain support needs `libdbus-1-dev` and
`pkg-config`. Use `--no-default-features` to skip them.

## Before opening a pull request

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --no-default-features -- -D warnings
cargo test
```

CI runs the same checks on Linux, macOS and Windows.

## Guidelines

- Tests for new commands go in `tests/cli.rs` and run the binary against the
  `mockito` server. Tests must never call the real Indus API or touch the OS keychain.
- The Indus API is undocumented. If you add an endpoint, link your source (official
  docs, PhonePe's GitHub Action, or a captured request) in the pull request.
- Never log or print API keys or keystore passwords. Secret-holding types implement
  `Debug` by hand so they stay redacted.
- Add a line under `## [Unreleased]` in `CHANGELOG.md` for user-visible changes.
- Keep commits focused, and describe *why* in the message.
