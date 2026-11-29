# Releasing

1. Update `version` in `Cargo.toml` and run `cargo build` to refresh `Cargo.lock`.
2. Move the `## [Unreleased]` entries in `CHANGELOG.md` under a new version heading
   and update the comparison links.
3. Commit (`Release vX.Y.Z`), push, and wait for CI to pass.
4. Publish the crate: `cargo publish`.
5. Tag and push: `git tag -a vX.Y.Z -m "indus vX.Y.Z" && git push origin vX.Y.Z`.
   The `Release` workflow builds the binaries and attaches them to the GitHub release.
6. Update the Homebrew formula in [sudhi001/homebrew-tap](https://github.com/sudhi001/homebrew-tap).
   Set `url` to the new tag's tarball and `sha256` to the output of:

   ```bash
   curl -sL https://github.com/sudhi001/indus/archive/refs/tags/vX.Y.Z.tar.gz | shasum -a 256
   ```

   Then check it with `brew install --build-from-source sudhi001/tap/indus && brew test sudhi001/tap/indus`.
