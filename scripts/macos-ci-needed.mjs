// Does a pull request need the macOS tests (issue #611)? The `paths` of
// .github/workflows/macos.yml start the job. This stops it again when the only
// listed change is the version of our own packages, as in a release.
//
// Run in the checkout of the merge commit of a pull request, so that HEAD^1 is
// the base. Writes `needed=true` or `needed=false` to $GITHUB_OUTPUT.
import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync, realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";

/**
 * The entries under `paths:`. Each is a file, or a folder with `/**`. A line
 * that this does not know throws: an entry that is dropped in silence would
 * skip the tests.
 */
export function workflowPaths(text) {
  const lines = text.split("\n");
  const start = lines.findIndex((line) => /^ +paths:$/.test(line));
  if (start < 0) throw new Error("the workflow has no paths");
  const indent = lines[start].indexOf("p");
  const paths = [];
  for (const line of lines.slice(start + 1)) {
    if (/^ *(#.*)?$/.test(line)) continue;
    if (line.search(/[^ ]/) <= indent) break;
    const entry = line.match(/^ +- (?:"([^"]*)"|'([^']*)'|([^"'[{ #][^ #]*))(?: +#.*)?$/);
    const path = entry?.[1] ?? entry?.[2] ?? entry?.[3];
    if (!path || !/^[^*?[!]+(\/\*\*)?$/.test(path)) throw new Error(`paths: cannot read "${line.trim()}"`);
    paths.push(path);
  }
  return paths;
}

export function matches(file, patterns) {
  return patterns.some((p) => (p.endsWith("/**") ? file.startsWith(p.slice(0, -2)) : file === p));
}

const workspaceVersion = (toml) => toml.match(/^\[workspace\.package\]\n(?:(?!\[).*\n)*?version = "([^"]+)"/m)?.[1];

// The two manifests with our version taken out. Our packages are the path
// packages (no `source`) that have the version of the workspace.
function withoutOurVersion({ toml, lock }) {
  const version = workspaceVersion(toml);
  if (!version) throw new Error("Cargo.toml has no workspace version");
  const line = `\nversion = "${version}"\n`;
  return [
    toml.replace(/^(\[workspace\.package\]\n(?:(?!\[).*\n)*?version = )"[^"]+"/m, '$1""'),
    lock
      .split("[[package]]")
      .map((block) => (/^source = /m.test(block) ? block : block.replace(line, '\nversion = ""\n')))
      .join("[[package]]"),
  ].join("\0");
}

export function jobNeeded({ changed, base, head, patterns }) {
  const manifests = ["Cargo.toml", "Cargo.lock"];
  const listed = changed.filter((file) => matches(file, patterns));
  if (listed.some((file) => !manifests.includes(file))) return true;
  return listed.length > 0 && withoutOurVersion(base) !== withoutOurVersion(head);
}

function main() {
  const git = (...args) => execFileSync("git", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  // Without renames, a file that leaves a listed folder is named too.
  const changed = git("diff", "--name-only", "--no-renames", "-z", "HEAD^1", "HEAD").split("\0").filter(Boolean);
  const at = (commit) => ({
    toml: git("show", `${commit}:Cargo.toml`),
    lock: git("show", `${commit}:Cargo.lock`),
  });
  const patterns = workflowPaths(readFileSync(".github/workflows/macos.yml", "utf8"));
  const needed = jobNeeded({ changed, base: at("HEAD^1"), head: at("HEAD"), patterns });
  console.log(needed ? "The macOS tests run." : "Only the version of our packages changed: no macOS tests.");
  appendFileSync(process.env.GITHUB_OUTPUT, `needed=${needed}\n`);
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
