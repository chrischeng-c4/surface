// Tests of what a probe leaves behind when a signal stops it (issue 603): no
// browser and no profile folder. Each probe runs as a program of its own, with
// a stand-in for Chrome.
//
// Usage: node --test scripts/lib/stopped.test.mjs
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { after, describe, test } from "node:test";
import { until } from "./cdp.mjs";
import { isAlive, leftovers, standInChrome, startProbe } from "./stand-in.mjs";

const dir = mkdtempSync(join(tmpdir(), "surface-stopped-test-"));
after(() => rmSync(dir, { recursive: true, force: true }));
writeFileSync(join(dir, "index.html"), "");
writeFileSync(join(dir, "page.html"), "<!doctype html><html><head></head><body></body></html>");
writeFileSync(
  join(dir, "cases.json"),
  JSON.stringify({ pages: { page: { script: true } }, families: [{ name: "fixture", cases: [{ id: "c", rule: "r", page: "page", selector: "p", mode: {}, expect: {} }] }] })
);

const CODES = { SIGHUP: 129, SIGINT: 130, SIGTERM: 143 };
// This probe also runs the page lock checks, in browsers of their own.
const LOCK_BROWSERS = Math.max(1, Math.min(4, availableParallelism()));
const PROBES = [
  ["elements-js-probe.mjs", [], 1 + LOCK_BROWSERS],
  ["small-assets-probe.mjs", [], 1],
  ["material-style-probe.mjs", [dir], 1],
  ["docs-site-probe.mjs", [dir], 1],
];
// A page that never answers a question, so the probe waits in a running browser.
const SILENT = `{
  answer(method) {
    if (method === "Runtime.evaluate") return log("asked");
    return { result: { frameTree: { frame: { loaderId: "first" } } } };
  },
}`;

/** Start a probe, wait for `ready`, send the signals, and check what is left. */
const stop = async ([script, args], ready, signals, chrome) => {
  const probe = startProbe(dir, script, args, SILENT, chrome);
  try {
    await until(`${script} to have its browser`, () => probe.over() || ready(probe), 60_000);
    if (probe.over()) assert.fail(`${script} ended with ${probe.over().code}: ${probe.over().out}`);
    for (const signal of signals) {
      probe.program.kill(signal);
      await new Promise((r) => setTimeout(r, 100));
    }
    const { code, signal, out } = await probe.ended(`${script} after ${signals.join(" and ")}`);
    if (chrome?.helper) await until("the helper to end", () => probe.lines("helper").length === 1, 60_000);
    assert.deepEqual(leftovers(probe), [], "a browser or its folder is left");
    assert.deepEqual(readdirSync(probe.tmp), []);
    assert.deepEqual({ code, signal }, { code: CODES[signals[0]], signal: null }, out);
  } finally {
    probe.clean();
  }
};

describe("a stopped probe leaves no browser and no folder", { concurrency: 2 }, () => {
  for (const probe of PROBES) {
    const [script, , count] = probe;
    for (const signal of Object.keys(CODES)) {
      test(`${script}: ${signal} while it runs`, () =>
        stop(probe, ({ browsers, lines }) => browsers().length === count && lines("asked").length >= Math.max(1, count - 1), [signal]));
      test(`${script}: ${signal} while the browser starts`, () =>
        stop(probe, ({ browsers }) => browsers().length === 1, [signal], { slow: true }));
    }
  }

  test("a browser that ignores SIGTERM ends too, and a second signal changes nothing", () =>
    stop(PROBES[1], ({ lines }) => lines("asked").length === 1, ["SIGTERM", "SIGINT"], { stubborn: true }));

  test("a helper process that writes after the end of the browser does not bring the folder back", () =>
    stop(PROBES[1], ({ lines }) => lines("asked").length === 1, ["SIGTERM"], { helper: true }));

  for (const signal of Object.keys(CODES)) {
    test(`${signal} before the start of the browser has returned`, async () => {
      const probe = startProbe(dir, "small-assets-probe.mjs", [], SILENT, { atSpawn: signal });
      try {
        const { code, out } = await probe.ended(`the probe that got ${signal} in its launch`);
        assert.equal(probe.browsers().length, 1, out);
        assert.deepEqual(leftovers(probe), [], "a browser or its folder is left");
        assert.equal(code, CODES[signal], out);
      } finally {
        probe.clean();
      }
    });
  }

  test("a terminal that closes, while the probe still writes to it", async () => {
    const probe = startProbe(dir, "small-assets-probe.mjs", [], SILENT, { terminal: true, stubborn: true });
    try {
      await until("the probe to have its browser", () => probe.lines("asked").length === 1, 60_000);
      const wrote = probe.lines("wrote").length;
      probe.program.stdin.end();
      const { out } = await probe.ended("the probe after its terminal closed");
      assert.deepEqual(leftovers(probe), [], "a browser or its folder is left");
      assert.match(out, /\nended with 129\n$/);
      // The browser takes a second to end, so there were writes that failed.
      assert.ok(probe.lines("wrote").length > wrote + 1, "no write after the end of the terminal");
    } finally {
      probe.clean();
    }
  });

  test("a browser that cannot start leaves no folder", async () => {
    const probe = startProbe(dir, "small-assets-probe.mjs", [], SILENT, { env: { CHROME: join(dir, "no-chrome") } });
    try {
      const { code, out } = await probe.ended("the probe without a browser");
      assert.equal(code, 1, out);
      assert.match(out, /ENOENT/);
      assert.deepEqual(readdirSync(probe.tmp), []);
    } finally {
      probe.clean();
    }
  });

  /** A probe of this test: it has one browser, waits for an answer, and then does `body`. */
  const ownProbe = (name, body) => {
    const path = join(dir, name);
    writeFileSync(
      path,
      `import { appendFileSync } from "node:fs";
import { launch } from ${JSON.stringify(new URL("cdp.mjs", import.meta.url).href)};
const log = (line) => appendFileSync(process.env.STAND_IN_LOG, line + "\\n");
const first = await launch({ name: "surface-first" });
${body}
`
    );
    return path;
  };
  const asked = ({ lines }) => lines("asked").length === 1;

  test("a browser that is launched after the signal does not start", async () => {
    // The listener of the driver came first, so the probe is stopping here.
    const script = ownProbe(
      "launch-after.mjs",
      `process.on("SIGTERM", () => launch({ name: "surface-second" }));
await first.evaluate("1");`
    );
    // The first browser takes a second to end, so a second one would have started.
    await stop([script, []], asked, ["SIGTERM"], { stubborn: true });
  });

  test("a launch that breaks off while the probe stops does not end it early", async () => {
    // The second browser does not ignore SIGTERM, so it ends long before the
    // first one. Its connection fails when the signal comes.
    const script = ownProbe(
      "launch-breaks.mjs",
      `process.env.CHROME = ${JSON.stringify(standInChrome(dir))};
globalThis.WebSocket = class extends EventTarget {
  constructor() {
    super();
    process.once("SIGTERM", () => this.dispatchEvent(new Event("error")));
    log("connecting");
  }
};
await launch({ name: "surface-second" });`
    );
    await stop([script, []], ({ browsers, lines }) => browsers().length === 2 && lines("connecting").length === 1, ["SIGTERM"], { stubborn: true });
  });

  // A probe that hangs when it is stopped must fail its test, not the CI job.
  for (const terminal of [false, true]) {
    test(`a stopped probe that hangs ${terminal ? "in a terminal " : ""}fails within a limit, and its processes end`, async () => {
      const script = ownProbe(
        `hangs${terminal ? "-terminal" : ""}.mjs`,
        `for (const signal of ["SIGHUP", "SIGTERM"]) {
  process.removeAllListeners(signal);
  process.on(signal, () => {});
}
await first.evaluate("1");`
      );
      const probe = startProbe(dir, script, [], SILENT, { terminal });
      try {
        await until("the probe to have its browser", () => asked(probe), 60_000);
        if (terminal) probe.program.stdin.end();
        else probe.program.kill("SIGTERM");
        await assert.rejects(probe.ended("the probe that hangs", 2000), /the probe that hangs did not end within 2 s/);
        const pids = [...probe.lines("probe ").map((line) => Number(line.split(" ")[1])), ...probe.browsers().map(({ pid }) => pid)];
        assert.equal(pids.length, 2);
        await until("the probe and its browser to be gone", () => !pids.some(isAlive), 5000);
      } finally {
        probe.clean();
      }
    });
  }

  test("a browser that the probe did not start stays", async () => {
    const home = join(dir, "other");
    mkdirSync(join(home, "surface-small-assets-other"), { recursive: true });
    const other = spawn(standInChrome(home), [`--user-data-dir=${join(home, "surface-small-assets-other")}`], { stdio: "ignore" });
    try {
      await stop(PROBES[1], ({ lines }) => lines("asked").length === 1, ["SIGTERM"]);
      assert.ok(isAlive(other.pid) && other.exitCode === null && other.signalCode === null);
      assert.deepEqual(readdirSync(home).sort(), ["chrome", "surface-small-assets-other"]);
    } finally {
      other.kill("SIGKILL");
    }
  });
});
