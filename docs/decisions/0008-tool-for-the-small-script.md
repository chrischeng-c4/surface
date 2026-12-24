# 0008: The tool that makes the small script

Status: Proposed (the owner accepts it with the merge)
Date: 2026-12-24
Issue: #616

`cargo xtask material-css` makes `surface-elements.min.js` with crates of
[oxc](https://github.com/oxc-project/oxc): its parser, its semantic check, its
mangler and its printer. They remove comments and spaces and give local names a
short form. They do not rewrite the code.

## Context

- The small file of [issue 569](https://github.com/chrischeng-c4/surface/issues/569)
  kept line ends, spaces and long local names. It grew to 171,882 bytes with
  #577, and a page of Weave went over its size limit.
- The file must be the same on a Mac and in CI, and nobody should need Node to
  build it.
- A page or an application can see names of properties, exports, elements,
  attributes, classes and events. These must stay.
- CI builds with Rust 1.96.1.

## Decision

1. **`oxc` in `xtask`, at exactly `=0.152.0`.** It is the newest version that
   supports Rust 1.96. From 0.153 on it needs Rust 1.97 or newer. An exact
   version is needed because another one can write other bytes.
2. **Short local names, no rewriting.** We do not use `oxc_minifier`, which also
   changes statements and expressions. So the small file has the same
   statements, the same strings and no newer syntax than the readable one, and
   tests compare that.
3. **Class names stay,** also when a class is not exported. A browser shows them
   in `constructor.name`, in errors and in its tools. Nothing in Surface or
   Weave reads them. Today they cost no byte, because each class is an export.
4. **No library crate gets a new dependency.** The generator and its tests are in
   `xtask`. The style sheet keeps the small scanner in `surface-material-html`.
5. **The file has a limit.** See
   [the size limit](../material-web/web-components.md#size-limit-of-the-small-script).

## Alternatives

Measured on 2026-12-24 with the script of `5d83e2b`, whose small file had
171,882 bytes and 40,584 with `gzip -9`. "New crates" counts names that
`Cargo.lock` did not have.

| Option | Bytes | gzip -9 | New crates | License |
| --- | ---: | ---: | ---: | --- |
| **`oxc` 0.152.0, short names** | 112,768 | 29,416 | 37 | MIT |
| `oxc` 0.152.0, also rewriting | 104,512 | 28,697 | 47 | MIT |
| `swc_ecma_minifier` 65.0.7, short names | 113,579 | 29,634 | 64 | Apache-2.0 |
| `swc_ecma_minifier` 65.0.7, also rewriting | 104,683 | 28,872 | 64 | Apache-2.0 |

The trial had no line end. The file as built has 112,769 bytes and 29,419 with
`gzip -9`.

- **Rewriting** saves 8,256 more bytes, but only 719 with gzip. It joins
  statements, folds conditions and drops code that it finds useless. Each of
  these needs trust in the tool, and a debugger stops in fewer places. If the
  size matters more one day, `oxc_minifier` is one more crate of the same family.
- **`minify-js`** had its last release in 2023, and **`esbuild-rs`** in 2021. The
  second one also needs Go. We did not try them.
- **`esbuild`** needs a binary for each system or Node. In the issue it gave
  105,479 bytes, with rewriting.

All other new crates have a permissive license: MIT, Apache-2.0, BSL-1.0 or
Unicode-3.0, some as a choice. They are in no library and in no released file.

## Consequences

- oxc 0.152.0 writes the short form `{ __proto__ }` with another key. The script
  has no `__proto__`, and the command stops at a script that has it as a name or
  as a string, also in an escaped spelling.
- A first build of the oxc crates takes about 22 s with two jobs on an Apple
  Silicon Mac, without a compile cache. Each CI job that uses `cargo xtask` pays
  that once.
- Making the small file takes less than 0.1 s.
- A new version of oxc can change the file. Update all oxc crates together,
  run `cargo xtask material-css`, and run the elements probe with the small
  files.
- The lines of the small script are very long. To solve a merge conflict in it,
  run the command again.
