# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1] - 2026-11-29

### Changed

- API keys are accepted with or without the `Authorization: O-Bearer` prefix, so the
  header line copied from the developer console works as-is.
- A 403 for an app that is not published yet no longer says to check the API key. It
  exits with code 4, not 3, and `indus auth status --validate` reports the key as valid
  with `"app_published": false`. Other 403s now say the key has no access to the package.

## [0.2.0] - 2026-11-29

Built against the official API reference in the developer console (Tools & Resources).

### Added

- `indus metadata update`: set the store-listing title and description in one or more
  languages (`--title en="…"`, `--description`, `--description-file hi=path`, `--country`).
- `indus review cancel --id <version id>`: cancel a review that is in progress.
- `indus apps apks`: list submitted APKs with SDK levels, review state and rollout percentage.
- `indus upload --stream`: stream APK/APKS files with the V3 upload API (`Accept-version: 3.0.0`).
- Explanations for the documented error codes: 404 unknown package, 409 already in
  review, 433 wrong file format.

### Changed

- The default API host is now `developer-api.phonepeappstore.com`, as in the official
  reference. The old `indusappstore.com` host still works.
- **Breaking:** `indus apps versions` now calls *Get All App Versions*
  (`/app/app-versions`), which returns the version ids `review cancel` needs. The
  submitted-APK list it used to show is now `indus apps apks`.
- **Breaking:** an AAB upload without a signing keystore now fails before it is sent.
  The API reference lists the keystore as mandatory.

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

[Unreleased]: https://github.com/sudhi001/indus/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/sudhi001/indus/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/sudhi001/indus/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/sudhi001/indus/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/sudhi001/indus/releases/tag/v0.1.0
