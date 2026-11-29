# Releasing

1. Update `version` in `Cargo.toml` and run `cargo build` to refresh `Cargo.lock`.
2. Move the `## [Unreleased]` entries in `CHANGELOG.md` under a new version heading
   and update the comparison links.
3. Commit (`Release vX.Y.Z`), push, and wait for CI to pass.
4. Publish the crate: `cargo publish`.
5. Tag and push: `git tag -a vX.Y.Z -m "indus vX.Y.Z" && git push origin vX.Y.Z`.
   The `Release` workflow builds the binaries and attaches them to the GitHub release.
6. Homebrew updates itself. After the binaries build, the `Update Homebrew tap` workflow
   points `Formula/indus.rb` in [sudhi001/homebrew-tap](https://github.com/sudhi001/homebrew-tap)
   at the new tag's tarball, pushes the change, then installs from the tap on macOS and
   runs `brew test`. Pre-release tags (`vX.Y.Z-rc.N`) are skipped.

   To re-run it for a tag: `gh workflow run homebrew.yml -f tag=vX.Y.Z`.
   It pushes with the `HOMEBREW_TAP_DEPLOY_KEY` secret, a deploy key with write access
   to the tap repo only.
