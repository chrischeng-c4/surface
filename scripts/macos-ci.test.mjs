// The rules of the macOS job (issue #611, docs/verification.md "macOS tests
// in CI"). Run: node --test scripts/macos-ci.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { jobNeeded, matches, workflowPaths } from "./macos-ci-needed.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (file) => readFileSync(join(root, file), "utf8");
const script = join(root, "scripts/macos-ci-needed.mjs");

const manifest = (version, wgpu = "24.0.5") => `[workspace]
members = ["crates/*"]

[workspace.package]
version = "${version}"
edition = "2021"

[workspace.dependencies]
wgpu = "${wgpu}"
`;

// `objc2` is a registry package. `surface` and the vendored adapter are path
// packages: they have no `source`.
const lock = (ours, { objc2 = "0.5.2", adapter = "0.27.2", extra = "" } = {}) => `version = 4

[[package]]
name = "accesskit_macos"
version = "${adapter}"

[[package]]
name = "objc2"
version = "${objc2}"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "${objc2}"

[[package]]
name = "surface"
version = "${ours}"
dependencies = [
 "objc2",
]
${extra}`;

const files = (version, options = {}) => ({
  toml: manifest(version, options.wgpu),
  lock: lock(version, options),
});
const patterns = ["third-party/accesskit-macos/**", "crates/surface/src/**", "Cargo.toml", "Cargo.lock"];
const needed = (changed, base, head) => jobNeeded({ changed, base, head, patterns });
const manifests = ["Cargo.toml", "Cargo.lock"];

test("a path pattern is a folder or one file", () => {
  assert.ok(matches("crates/surface/src/a/b.rs", ["crates/surface/src/**"]));
  assert.ok(matches("Cargo.lock", ["Cargo.lock"]));
  assert.ok(!matches("crates/surface/tests/a.rs", ["crates/surface/src/**"]));
  assert.ok(!matches("crates/x/Cargo.lock", ["Cargo.lock"]));
  assert.ok(!matches("crates/surface/srcx/a.rs", ["crates/surface/src/**"]));
});

test("the paths are read in each form that GitHub takes, or not at all", () => {
  const read = (body) => workflowPaths(`on:\n  pull_request:\n    paths:\n${body}  workflow_dispatch:\n`);
  assert.deepEqual(read('      - "a/**"\n\n      # why\n      - b # why\n      - \'c\'  # why\n'), ["a/**", "b", "c"]);
  // A form that `matches` does not know would drop a file in silence.
  for (const entry of ['"!a/**"', '"a/*.rs"', '"**/a"', "[a, b]", '"a" b']) {
    assert.throws(() => read(`      - ${entry}\n`), /paths/, entry);
  }
  assert.throws(() => read("      - a\n      b\n"), /paths/);
  assert.throws(() => workflowPaths("on:\n  pull_request:\n"), /paths/);
});

test("a listed file other than the two manifests starts the tests", () => {
  const same = files("0.21.0");
  assert.equal(needed(["third-party/accesskit-macos/src/event.rs"], same, same), true);
});

test("a version bump of our own packages does not", () => {
  const changed = [...manifests, "docs/consuming.md"];
  assert.equal(needed(changed, files("0.21.0"), files("0.22.0")), false);
});

test("a version bump together with a listed file does", () => {
  const changed = [...manifests, "crates/surface/src/lib.rs"];
  assert.equal(needed(changed, files("0.21.0"), files("0.22.0")), true);
});

test("a new version of a dependency does", () => {
  const head = files("0.21.0", { objc2: "0.5.3" });
  assert.equal(needed(["Cargo.lock"], files("0.21.0"), head), true);
});

test("a new version of the vendored adapter does", () => {
  const head = files("0.22.0", { adapter: "0.27.3" });
  assert.equal(needed(manifests, files("0.21.0"), head), true);
});

test("a dependency that has the number of our release is not taken for it", () => {
  const base = files("0.21.0", { objc2: "0.21.0" });
  const head = files("0.22.0", { objc2: "0.22.0" });
  assert.equal(needed(manifests, base, head), true);
});

test("a new dependency in the root manifest does", () => {
  const head = files("0.22.0", { wgpu: "25.0.0" });
  assert.equal(needed(manifests, files("0.21.0"), head), true);
});

test("a new package in the lock file does", () => {
  const extra = `\n[[package]]\nname = "new"\nversion = "1.0.0"\n`;
  assert.equal(needed(["Cargo.lock"], files("0.21.0"), files("0.21.0", { extra })), true);
});

test("nothing listed, nothing to run", () => {
  const same = files("0.21.0");
  assert.equal(needed(["README.md"], same, same), false);
});

test("the command reads the merge commit of a pull request", (t) => {
  const repo = mkdtempSync(join(tmpdir(), "macos-ci-"));
  t.after(() => rmSync(repo, { recursive: true, force: true }));
  const git = (...args) =>
    execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@example.invalid", ...args], { cwd: repo });
  const write = (file, text) => {
    mkdirSync(dirname(join(repo, file)), { recursive: true });
    writeFileSync(join(repo, file), text);
  };
  const commit = (changes) => {
    for (const [file, text] of Object.entries(changes)) write(file, text);
    git("add", "-A");
    git("commit", "-qm", "c");
  };
  const run = () => {
    const output = join(repo, ".git", "output");
    writeFileSync(output, "");
    execFileSync(process.execPath, [script], { cwd: repo, env: { ...process.env, GITHUB_OUTPUT: output } });
    return readFileSync(output, "utf8");
  };
  git("init", "-q");
  commit({
    ".github/workflows/macos.yml": read(".github/workflows/macos.yml"),
    "Cargo.toml": manifest("0.21.0"),
    "Cargo.lock": lock("0.21.0"),
  });
  commit({ "Cargo.toml": manifest("0.22.0"), "Cargo.lock": lock("0.22.0") });
  assert.equal(run(), "needed=false\n");
  commit({ "third-party/accesskit-macos/src/lib.rs": "// changed\n" });
  assert.equal(run(), "needed=true\n");
});

const workflow = () => read(".github/workflows/macos.yml");

test("the workflow starts for a pull request with these paths, or by hand", () => {
  const text = workflow();
  const triggers = text.slice(text.indexOf("\non:"), text.indexOf("\nconcurrency:"));
  assert.deepEqual([...triggers.matchAll(/^  (\w+):/gm)].map((m) => m[1]), ["pull_request", "workflow_dispatch"]);
  assert.deepEqual(workflowPaths(text).sort(), [
    ".github/workflows/macos.yml",
    "Cargo.lock",
    "Cargo.toml",
    "crates/surface-app/Cargo.toml",
    "crates/surface-app/src/**",
    "crates/surface-material/Cargo.toml",
    "crates/surface-material/src/**",
    "crates/surface-platform/**",
    "crates/surface/Cargo.toml",
    "crates/surface/src/**",
    "scripts/macos-ci-needed.mjs",
    "scripts/macos-ci.test.mjs",
    "third-party/accesskit-macos/**",
    "third-party/accesskit-winit/**",
  ]);
});

test("the workflow is one macOS job with little permission and a time limit", () => {
  const text = workflow();
  assert.deepEqual([...text.slice(text.indexOf("\njobs:")).matchAll(/^  ([\w-]+):/gm)].length, 1);
  assert.match(text, /runs-on: macos-26\n/);
  assert.match(text, /\npermissions:\n  contents: read\n/);
  assert.doesNotMatch(text, /: write/);
  assert.match(text, /timeout-minutes: \d+/);
  assert.match(text, /persist-credentials: false/);
  assert.match(text, /group: \$\{\{ github\.workflow \}\}-\$\{\{ github\.event\.pull_request\.number \|\| github\.run_id \}\}/);
  assert.match(text, /cancel-in-progress: \$\{\{ github\.event_name == 'pull_request' \}\}/);
});

test("each step runs when it should, and a failure is not hidden", () => {
  const text = workflow();
  const steps = text
    .slice(text.indexOf("\n    steps:\n"))
    .split(/^      (?:#.*\n      )*- /m)
    .slice(1)
    .map((step) => [step.match(/^(?:name|uses): (\S[^\n@]*)/)[1], step.match(/^        if: (.*)$/m)?.[1] ?? null]);
  // A run by hand skips the second step, so `needed` is empty then.
  const needed = "steps.changes.outputs.needed != 'false'";
  assert.deepEqual(steps, [
    ["actions/checkout", null],
    // Always: it checks the script that may skip the rest.
    ["Check the rules of this job", null],
    ["Are the tests needed?", "github.event_name == 'pull_request'"],
    ["dtolnay/rust-toolchain", needed],
    ["actions/cache", needed],
    ["Test the macOS adapter (third-party/accesskit-macos)", needed],
    // Also after a failed adapter test, but not without the toolchain.
    ["Test the macOS code of surface-platform", "${{ !cancelled() && steps.adapter.outcome != 'skipped' }}"],
  ]);
  // The conditions read these two names. A lost name reads as empty.
  assert.match(text, /\n        id: changes\n        if: github\.event_name/);
  assert.match(text, /accesskit-macos\)\n        id: adapter\n/);
  assert.match(text, /fetch-depth: 2\n/);
  assert.doesNotMatch(text, /continue-on-error/);
});

test("each action is pinned to a commit, and Rust is that of the other jobs", () => {
  const text = workflow();
  const uses = [...text.matchAll(/uses: (\S+)/g)].map((m) => m[1]);
  assert.equal(uses.length, 3);
  for (const action of uses) assert.match(action, /@[0-9a-f]{40}$/);
  const version = read(".github/workflows/ci.yml").match(/dtolnay\/rust-toolchain@([\d.]+)/)[1];
  // The pin is a commit of the branch of that version. The action there takes
  // no `toolchain` input: the branch names the version.
  assert.match(text, new RegExp(`dtolnay/rust-toolchain@[0-9a-f]{40} # ${version.replaceAll(".", "\\.")}\\n`));
  assert.doesNotMatch(text, /^ +toolchain:/m);
});

test("the workflow runs both test commands of the docs, and no ignored test", () => {
  const text = workflow();
  const docs = read("docs/verification.md");
  for (const command of [
    "cargo test --locked -p accesskit_macos",
    "cargo test --locked -p surface-platform --features macos-accessibility --lib -- macos host_config::",
  ]) {
    // A step of one line, or of a block: `…host_config::` is not plain YAML.
    assert.ok(text.includes(`run: ${command}\n`) || text.includes(`run: |\n          ${command}\n`), command);
    assert.ok(docs.includes(`${command}\n`), command);
  }
  assert.doesNotMatch(text, /ignored/);
});
