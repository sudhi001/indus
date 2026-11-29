# Releasing

1. Update `version` in `Cargo.toml` and run `cargo build` to refresh `Cargo.lock`.
2. Move the `## [Unreleased]` entries in `CHANGELOG.md` under a new version heading
   and update the comparison links.
3. Commit (`Release vX.Y.Z`), push, and wait for CI to pass.
4. Tag and push: `git tag -a vX.Y.Z -m "indus vX.Y.Z" && git push origin vX.Y.Z`.
   Everything after this is done by the `Release` workflow:
   - checks that the tag matches the `Cargo.toml` version (and stops if not)
   - builds the binaries and attaches them to the GitHub release
   - publishes to crates.io (step 5)
   - updates the Homebrew tap (step 6)
5. crates.io publishes itself through
   [Trusted Publishing](https://crates.io/docs/trusted-publishing): GitHub's OIDC token
   is swapped for a short-lived publish token, so no crates.io token is stored. The
   trusted publisher (`sudhi001/indus`, `release.yml`) is set in the crate's settings on
   crates.io. Renaming `release.yml` breaks publishing until that setting is updated.
   If the version is already on crates.io, the step is skipped.
6. Homebrew updates itself. After the binaries build, the `Update Homebrew tap` workflow
   points `Formula/indus.rb` in [sudhi001/homebrew-tap](https://github.com/sudhi001/homebrew-tap)
   at the new tag's tarball, pushes the change, then installs from the tap on macOS and
   runs `brew test`. Pre-release tags (`vX.Y.Z-rc.N`) are skipped.

   To re-run it for a tag: `gh workflow run homebrew.yml -f tag=vX.Y.Z`.
   It pushes with the `HOMEBREW_TAP_DEPLOY_KEY` secret, a deploy key with write access
   to the tap repo only.
