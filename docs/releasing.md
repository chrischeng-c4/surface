# Releasing Surface

Surface and Weave release together. This page says how. The owner decided it
on 2026-12-22.

## Rules

- **One version for each solved Weave issue.** When a Weave issue is solved and
  merged, both repositories release. Surface includes what is merged on its
  `main` by then. Work that is not finished waits for the next number. A
  release is a source release with no installer.
- **The same number for both.** Surface and Weave use the same version number,
  for example `v0.16.0`. The number counts joint releases, so it can jump
  over the patch numbers of the old series: the step from `v0.1.139` to
  `v0.16.0` has no `v0.1.140`.
- **A side with no change tags too.** The GitHub release of that side says
  "No changes, same as v0.N-1.0", with `N-1` replaced by the number before.
  Then a pin by tag always finds both repositories at one number.
- **Patch numbers.** A solved Weave issue gets the next `v0.N.0`, also when it is
  a bug fix. `v0.N.1` is only for a fix that both sides take and that cannot
  wait for the next number.
- **`v1.0.0` stays with the owner.** So do closing issues and repository
  settings.

## Order

1. The console of Weave says early which issue gets the next number, before that
   issue is merged. Surface can then prepare its release pull request in time.
2. The release pull request of Surface changes the version. It is a normal
   pull request: draft first, review, required checks, then merge by GitHub.
   See [the steps](#the-release-pull-request).
3. After the merge, `main` must have a green CI run on the merge commit.
4. Surface tags first. The console of Surface pushes the tag `v0.N.0` on that
   commit and creates the GitHub release, with no installer file.
5. Then Weave moves its Git `rev` of Surface to the tag, and tags the same
   number.

A pull request does not tag. The tag follows the merge.

## The release pull request

The model is the pull request of `v0.1.139`. Its title is
`chore: prepare Surface v0.N.0`. It changes:

- `version` in `[workspace.package]` of `Cargo.toml`, and the version lines of
  `Cargo.lock`. Run `cargo update --workspace` and read the diff: only our own
  crates change.
- The first line of `surface-material.css` and `surface-material.min.css`, with
  `cargo xtask material-css`. `cargo test -p surface-material-html` checks the
  files.
- The section "Upgrading to v0.N.0" of [consuming](consuming.md), and the tag
  examples there.
- This page, if the rules change.

The text of the pull request holds the release notes as a draft. It has a short
lead, the main points with links to pull requests, "Upgrade", "Checks" with the
CI run, and "Full changes" as a compare link. A part "For Weave" lists what
Weave must know: changes of the public Rust API, the `wasm-bindgen` pin, and
the HTML components that changed.

Checks of the pull request: `cargo xtask provenance`, `cargo xtask coverage`,
`cargo xtask material-css --check`, which also checks the
[size of the small script](material-web/web-components.md#size-limit-of-the-small-script),
`cargo test -p surface-material-html`, `cargo test -p xtask`,
`git diff --check` and the relative links. Run the GPU tests once with
`sh scripts/check-gpu.sh` on a real adapter and write the numbers in "Checks".
If they did not run, write "did not run".

## See also

- [Using Surface from another repository](consuming.md) for pins and upgrades.
- [Delivery stages](delivery-stages.md) for how components land.
- [Decision 0004: Weave and Surface](decisions/0004-weave-and-surface.md).
