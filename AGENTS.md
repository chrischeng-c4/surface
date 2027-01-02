Use short, plain sentences in user-facing reports.

# Surface

Surface is a standalone Rust MicroDOM application framework.
See `README.md` and `docs/architecture.md`.

## Order of each change

Each change follows these six steps in this order. A step starts only when
the step before it is done.

1. **Issue.** Open a GitHub issue first, or find an open one that covers the
   work. Each iteration has one epic, with its work as sub-issues. The epic
   states the goal, the scope and the order. Each issue states the goal, the
   scope and the acceptance criteria that a test can check.
2. **Docs.** Update `docs/` for the planned change: architecture, specs,
   usage, and the reason for an important decision.
3. **Design.** When the change is visible, put the design in Folio, and the
   owner confirms it. In the issue and the pull request, name the Folio
   board and the asset with its version number, because a version in Folio
   does not change. This repository is public and Folio is not, so add a
   picture of the confirmed version to the issue or the pull request. Do not
   put a Folio address, token or local path in this repository. When nothing
   is visible, skip this step and say so in the pull request. The
   Claude Design canvas "Surface Design"
   (https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ) and the old Stitch
   project stay as reference only and get no new boards or screens.
4. **TDD.** Write the tests and run them. They must fail because the behavior
   is missing. Commit them, then write the code that makes them pass. Do not
   weaken or remove a test to make it pass.
5. **Review.** A person or session that did not write the code checks the
   diff, the tests and the steps before. Fix the problems before the review
   passes.
6. **Merge.** Merge only after the required checks and the review pass.
   Turn on auto-merge only after the review passed.

- A bug fix starts with a test that shows the bug.
- A change with no effect on behavior (docs, comments, format) needs no new
  test.
- The owner decides closing issues, the `v1.0.0` tag, deployments (except the
  docs site, which CI publishes after each merge to `main`), repository
  settings and rulesets.

## Layers

- Keep semantic state, layout and display lists independent of platform APIs.
  `crates/surface` and `crates/ui-runtime` must not depend on wgpu, winit or
  a platform crate.
- Keep wgpu types in surface-wgpu and platform types in surface-platform.
- Keep the surface and ui-runtime APIs imported from Core compatible until
  the migration described in `docs/migration.md` is complete.
  Add APIs. Do not change or remove imported ones.
- Do not edit `crates/ui-runtime/tests/consumer_contract.rs`. It pins the
  API that Jet and Core use.

## Build and check

- Use `cap` and `CARGO_BUILD_JOBS=2` for local Rust builds.
  Put `~/.cargo/bin` first in `PATH`.
- Run `sh scripts/check.sh` before you report a cross-platform change as
  built. It runs provenance, `cargo fmt --all --check`, clippy, the
  workspace tests, and the `wasm32-unknown-unknown` checks.
  For a small change, run at least fmt, the affected Rust tests, the native
  `cargo check` and the wasm32 check.
- A successful build does not prove browser or GPU runtime behavior.
- GPU tests are `#[ignore]`. Run them with `sh scripts/check-gpu.sh` on a
  real adapter.
- Never turn a skipped or ignored GPU test into passing acceptance evidence.
  If it did not run, say "did not run".
- A deliberate break or stress run that can make the GPU read wrong data
  (offsets, sizes, bindings, indices) runs only on a software or fake
  adapter, never on a real GPU. See `docs/verification.md`.
- Run `scripts/check-gpu.sh` only on code you believe is correct, and only one
  GPU run at a time on a machine.

## Pull requests

- Start the PR body with `Refs #<n>`. Use `Closes #<n>` only when the owner
  agreed to close that issue.
- Open the pull request as a draft. Mark it ready for review only when the
  steps before Review are done. Merge only when step 6 applies.
- Do not write fix, close or resolve next to an issue number or link that the
  PR does not finish. GitHub closes that issue when the PR merges.
- If you change a file imported from Core or a pinned font, update
  `docs/provenance.json`. `cargo xtask provenance` checks it.
- Do not commit `artifacts/` or `examples/*/web/pkg/`. They are generated.
