# Security policy

## Supported versions

Security fixes go into the latest release only.

## Reporting a vulnerability

Please **do not** open a public issue. Report it privately through
[GitHub security advisories](https://github.com/sudhi001/indus/security/advisories/new)
or by email to support@sudhi.in.

Include the affected version, steps to reproduce, and the impact. Expect an
acknowledgement within a few days.

## Handling of secrets

- API keys are stored in the OS keychain by default. With `--bypass-keychain`, they are
  written to `~/.indus/config.toml` with `0600` permissions on Unix.
- A keystore passed through `INDUS_KEYSTORE_BASE64` is decoded to a temporary file that is
  deleted when the upload finishes.
- Prefer environment variables to command-line flags for passwords, since flags can
  show up in process listings and shell history.
