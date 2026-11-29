# indus: Indus Appstore CLI

[![CI](https://github.com/sudhi001/indus/actions/workflows/ci.yml/badge.svg)](https://github.com/sudhi001/indus/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/indus-cli.svg)](https://crates.io/crates/indus-cli)
[![Release](https://img.shields.io/github/v/release/sudhi001/indus)](https://github.com/sudhi001/indus/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

A fast, scriptable CLI for the [PhonePe Appstore](https://developer.phonepeappstore.com) (formerly Indus Appstore)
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

# Homebrew (macOS and Linux)
brew install sudhi001/tap/indus

# From source
cargo install --git https://github.com/sudhi001/indus
```

Prebuilt binaries for macOS (Apple silicon and Intel), Linux x86_64 and Windows x86_64 are
attached to each [GitHub release](https://github.com/sudhi001/indus/releases/latest).

On headless Linux without D-Bus/Secret Service, build without keychain support
(`cargo install indus-cli --no-default-features`) and log in with `--bypass-keychain`.

Check the install with `indus --version`.

## Authenticate

### Get your API key

1. Sign in to the [PhonePe Appstore developer console](https://developer.phonepeappstore.com)
   and open **[Tools & Resources](https://developer.phonepeappstore.com/developer-tools)**.
2. Under **PhonePe Appstore Update API**, click **Enable API**. When the button changes to
   **API Enabled**, your secret key appears in the `Authorization: O-Bearer ****` field.
3. Click the copy icon on the right of that field. The eye icon shows the key if you want
   to check it first.

![The Tools & Resources page with the API enabled. The copy icon is on the right of the Authorization field.](docs/images/api-key.png)

The copy icon copies the whole header line, `Authorization: O-Bearer <key>`. You can paste
that line or the key on its own: indus removes the `Authorization:` and `O-Bearer` prefix.

The key does not expire, so treat it like a password and keep it out of source control.

> The API only works for apps that are live on the store. The first submission has to go
> through the developer console. Until the app is published, every API call returns
> `403 The app is not yet published`. `indus auth status --validate` still confirms that the
> key is valid and reports `"app_published": false`.

### Log in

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
# Inspect
indus apps details  -p com.example.app             # listing texts, category, developer, status
indus apps stats    -p com.example.app             # installs, 24h installs, update count, rating
indus apps versions -p com.example.app -o table    # every version, with the ids for `review cancel`
indus apps apks     -p com.example.app             # submitted APKs: SDK levels, review state, rollout %

# Upload. The build type comes from the extension (.apk / .aab / .apks); override it with --type.
indus upload app-release.apk -p com.example.app -n "Bug fixes"
indus upload app-release.aab -p com.example.app --release-notes-file whatsnew.txt \
  --keystore upload.jks --key-alias upload           # passwords from INDUS_KEYSTORE_PASSWORD / INDUS_KEY_PASSWORD
indus upload app-release.apks -p com.example.app --stream   # V3 streaming upload (APK/APKS)
indus upload app.aab --dry-run                        # validates inputs and prints the request without sending it

# Store listing (titles and descriptions in any Indian language)
indus metadata update -p com.example.app \
  --title en="My App" --title hi="मेरा ऐप" \
  --description-file en=listing/en.txt --description-file hi=listing/hi.txt

# Review
indus review cancel -p com.example.app --id V12345678   # id from `indus apps versions`

indus completions zsh > ~/.zfunc/_indus
```

AAB uploads need the signing keystore. The API reference lists it as mandatory, and the
store uses it to sign the APKs it generates. `--stream` sends the raw file to the V3 API.
It works for APK and APKS only and can't carry release notes or a keystore.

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
| 3 | API rejected the credentials (401, or 403 for a package the key cannot access) |
| 4 | Other API or network error (403 app not published yet, 404 unknown package, 409 already in review, 433 wrong file format, …) |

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

indus covers every endpoint in the official API reference (developer console →
[Tools & Resources](https://developer.phonepeappstore.com/developer-tools) → API Documentation).

- **Base URL:** `https://developer-api.phonepeappstore.com/devtools`. The older
  `developer-api.indusappstore.com` host serves the same API.
- **Auth header:** `Authorization: O-Bearer <key>`

| Command | Endpoint |
|---|---|
| `apps details` | `GET /app/details/{package}` |
| `apps stats` | `GET /app/stats/{package}` |
| `apps versions` | `GET /app/app-versions/{package}` (Get All App Versions) |
| `apps apks` | `GET /app/versions/{package}` (APK Management) |
| `metadata update` | `PUT /app/metadata/{package}`, JSON `{title, description}` as `[{language, value, country}]` |
| `review cancel` | `POST /review/cancel/{package}`, JSON `{id}` |
| `upload` | `POST /{apk,aab,apks}/upgrade/{package}`, multipart: `file`; for AAB, a second `file` (the keystore) plus `keyPassword`, `keystoreAlias`, `keystorePassword`; and `releaseNotes` |
| `upload --stream` | `POST /{apk,apks}/upgrade/{package}`, raw file body with `Accept-version: 3.0.0` |

`releaseNotes` isn't in the reference, but PhonePe's own
[GitHub Action](https://github.com/PhonePe/Indus-Flows) sends it.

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
