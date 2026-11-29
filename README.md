# indus: Indus Appstore CLI

[![CI](https://github.com/sudhi001/indus/actions/workflows/ci.yml/badge.svg)](https://github.com/sudhi001/indus/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/indus-cli.svg)](https://crates.io/crates/indus-cli)
[![Release](https://img.shields.io/github/v/release/sudhi001/indus)](https://github.com/sudhi001/indus/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

A fast, scriptable CLI for the [Indus Appstore](https://www.indusappstore.com) (PhonePe)
developer API, written in Rust. It's modelled on
[App-Store-Connect-CLI](https://github.com/rorkai/App-Store-Connect-CLI). Use it to upload
builds and inspect your apps from a terminal or a CI pipeline.

> Unofficial: this project is not affiliated with or endorsed by PhonePe or Indus Appstore.

## Contents

- [Install](#install)
- [Authenticate](#authenticate)
- [Commands](#commands)
- [GitHub Actions example](#github-actions-example)
- [API coverage](#api-coverage)
- [Development](#development)

## Install

```bash
# crates.io (needs a Rust toolchain)
cargo install indus-cli

# Homebrew (pending review in homebrew-core)
brew install indus

# From source
cargo install --git https://github.com/sudhi001/indus
```

Prebuilt binaries for macOS (Apple silicon and Intel), Linux x86_64 and Windows x86_64 are
attached to each [GitHub release](https://github.com/sudhi001/indus/releases/latest).

On headless Linux without D-Bus/Secret Service, build without keychain support
(`cargo install indus-cli --no-default-features`) and log in with `--bypass-keychain`.

Check the install with `indus --version`.

## Authenticate

Get an API key from the **Developer Tools** page of the Indus developer console, then run:

```bash
indus auth login --default-package com.example.app      # prompts for the key; stores it in the OS keychain
echo "$INDUS_KEY" | indus auth login --name ci --bypass-keychain   # CI / headless: key goes in the config file
indus auth status --validate                             # checks that the key works
indus auth list
indus auth use ci
indus auth logout --name ci
```

Credentials are resolved in this order:

1. `INDUS_API_KEY`
2. `--profile` / `INDUS_PROFILE`
3. The default profile

Profiles live in `~/.indus/config.toml`. Set `INDUS_CONFIG` to use a different file.

## Commands

```bash
indus apps details  -p com.example.app
indus apps versions -p com.example.app -o table
indus apps stats    -p com.example.app -o json --pretty

# Upload. The build type comes from the extension (.apk / .aab / .apks); override it with --type.
indus upload app-release.apk -p com.example.app -n "Bug fixes"
indus upload app-release.aab -p com.example.app --release-notes-file whatsnew.txt \
  --keystore upload.jks --key-alias upload            # passwords from INDUS_KEYSTORE_PASSWORD / INDUS_KEY_PASSWORD
indus upload app.aab --dry-run                         # validates inputs and prints the request without sending it

indus completions zsh > ~/.zfunc/_indus
```

> Your app must be **published once through the web console** before you can upload builds via the API.

### Output

`-o table|json|markdown`. With no flag, output is `table` on a terminal and `json` when piped.
Set `INDUS_DEFAULT_OUTPUT` to change that default.

### Exit codes

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | Bad input, config or I/O error |
| 2 | Invalid command-line usage |
| 3 | API rejected the credentials (401/403) |
| 4 | Other API or network error |

### Environment variables

| Variable | Purpose |
|---|---|
| `INDUS_API_KEY` | API key (overrides profiles) |
| `INDUS_PROFILE` | Profile name |
| `INDUS_PACKAGE` | Default `--package` |
| `INDUS_DEFAULT_OUTPUT` | Default output format |
| `INDUS_CONFIG` | Config file path |
| `INDUS_KEYSTORE` / `INDUS_KEYSTORE_BASE64` | Signing keystore (path or base64) |
| `INDUS_KEYSTORE_PASSWORD`, `INDUS_KEY_ALIAS`, `INDUS_KEY_PASSWORD` | Keystore secrets |

## GitHub Actions example

```yaml
- name: Upload to Indus Appstore
  env:
    INDUS_API_KEY: ${{ secrets.INDUS_API_KEY }}
    INDUS_KEYSTORE_BASE64: ${{ secrets.KEYSTORE_BASE64 }}
    INDUS_KEYSTORE_PASSWORD: ${{ secrets.KEYSTORE_PASSWORD }}
    INDUS_KEY_ALIAS: ${{ secrets.KEY_ALIAS }}
    INDUS_KEY_PASSWORD: ${{ secrets.KEY_PASSWORD }}
  run: indus upload app/build/outputs/bundle/release/app-release.aab -p com.example.app -n "${{ github.event.head_commit.message }}"
```

## API coverage

The Indus API is not publicly documented. These endpoints are the ones used by PhonePe's
official [Indus-Flows](https://github.com/PhonePe/Indus-Flows) action and by
[upload-indus-appstore](https://github.com/yogeshpaliyal/upload-indus-appstore).
Base URL: `https://developer-api.indusappstore.com/devtools`. Auth header: `Authorization: O-Bearer <key>`.

| Command | Endpoint |
|---|---|
| `apps details` | `GET /app/details/{package}` |
| `apps versions` | `GET /app/versions/{package}` |
| `apps stats` | `GET /app/stats/{package}` |
| `upload` | `POST /{apk,aab,apks}/upgrade/{package}`, multipart with these fields: `file`, `releaseNotes`, and for AAB/APKS a second `file` (the keystore) plus `keystorePassword`, `keystoreAlias`, `keyPassword` |

## Development

```bash
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

The integration tests in `tests/cli.rs` run the binary against a mock server. They never
touch the real API or your keychain.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow and [RELEASING.md](RELEASING.md)
for how releases are cut. Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## Security

Please report vulnerabilities privately. See [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
