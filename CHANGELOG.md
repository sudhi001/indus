# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-11-29

### Added

- Install from Homebrew with `brew install sudhi001/tap/indus`.
- Releases now publish to crates.io and update the Homebrew tap automatically.
- Contributing, security and release guides, plus issue and pull request templates.

### Fixed

- Integration tests now pass on Windows (they no longer clear `SystemRoot`).

## [0.1.0] - 2026-11-29

### Added

- `indus auth login | logout | list | use | status [--validate]`: named credential
  profiles, with keys stored in the OS keychain or (with `--bypass-keychain`) in
  `~/.indus/config.toml`. `INDUS_API_KEY` overrides profiles.
- `indus apps details | versions | stats`.
- `indus upload` for APK, AAB and APKS builds, with release notes, an optional
  signing keystore (path or base64), and `--dry-run`.
- `table`, `json` and `markdown` output. The default depends on whether stdout is a TTY.
- Distinct exit codes for credential errors (3) and other API errors (4).
- `indus completions <shell>`.

[Unreleased]: https://github.com/sudhi001/indus/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/sudhi001/indus/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/sudhi001/indus/releases/tag/v0.1.0
