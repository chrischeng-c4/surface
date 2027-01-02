// Tests of the runner material-style-probe.mjs itself: it must not report
// success for a case that it did not measure, and each kind of check must be
// able to pass and to fail. Needs Chrome, as the runner does.
//
// Usage: node --test scripts/material-style-probe.test.mjs
import assert from "node:assert/strict";
import { execFile, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import { standInChrome, startProbe } from "./lib/stand-in.mjs";

const runner = fileURLToPath(new URL("material-style-probe.mjs", import.meta.url));
const dirs = [];
after(() => dirs.forEach((d) => rmSync(d, { recursive: true, force: true })));

const CSS = `
:root { color-scheme: light dark; --md-sys-color-primary: #65558f;
  --md-sys-typescale-label-large-size: 14px; --md-sys-typescale-label-large-line-height: 20px;
  --md-sys-typescale-label-large-tracking: 0.1px; --md-sys-typescale-label-large-weight: 500; }
body { margin: 0; padding: 16px; background: #fff; color: #000; }
#box { width: 100px; height: 40px; background: #65558f; color: #fff;
  font-size: 14px; line-height: 20px; letter-spacing: 0.1px; font-weight: 500; }
#icon { display: block; background: #65558f; }
#box:hover { width: 120px; }
#pale { color: #eee; }
#next { width: 40px; height: 40px; }
#cover { position: relative; height: 40px; }
#cover > div { position: absolute; inset: 0; }
#clip { height: 10px; overflow: hidden; }
#cut { height: 30px; }
@media (hover: hover) and (pointer: fine) { #pale { width: 90px; } }
#filled { width: 30px; padding: 0; border: 0; }
#filled:autofill { width: 70px; }
`;
const PAGE = `<!doctype html><html><head></head><body>
<div id="box">Text</div><p id="pale">Pale</p><button id="next">b</button><input id="filled">
<svg id="icon" viewBox="0 -960 960 960" width="24" height="24"><path d="M120-840h360v720H120z" fill="#ffffff"/></svg>
<bdo id="back" dir="rtl">abc</bdo>
<div id="clip"><div id="cut">cut</div></div>
<div id="cover"><button id="covered">c</button><div></div></div></body></html>`;

/** Run the runner on hand-written cases; these are runner tests, not components. */
const run = (cases, families = [{ name: "fixture", cases }], args = [], { extraPages = {}, env = {}, timeout = 0 } = {}) => {
  const dir = mkdtempSync(join(tmpdir(), "surface-style-test-"));
  dirs.push(dir);
  writeFileSync(join(dir, "page.html"), PAGE);
  const pages = { page: { script: true } };
  for (const [name, { html, script = true }] of Object.entries(extraPages)) {
    writeFileSync(join(dir, `${name}.html`), html);
    pages[name] = { script };
  }
  writeFileSync(join(dir, "test.css"), CSS);
  writeFileSync(join(dir, "test.js"), "function defineSurfaceElements() {}");
  writeFileSync(join(dir, "cases.json"), JSON.stringify({ pages, families }));
  return new Promise((resolve) => {
    execFile(
      process.execPath,
      [runner, dir, join(dir, "test.css"), join(dir, "test.js"), ...args],
      { env: { ...process.env, ...env }, ...(timeout ? { timeout, killSignal: "SIGTERM" } : {}) },
      (error, stdout, stderr) => resolve({ code: error ? error.code : 0, out: stdout + stderr })
    );
  });
};
const one = (expect, extra = {}) => ({
  id: "c",
  rule: "r",
  planned: false,
  page: "page",
  selector: "#box",
  state: "rest",
  mode: {},
  expect,
  ...extra,
});
const fails = async (expect, extra, pattern) => {
  const r = await run([one(expect, extra)]);
  assert.equal(r.code, 1, r.out);
  assert.match(r.out, pattern, r.out);
};
const passes = async (expect, extra) => {
  const r = await run([one(expect, extra)]);
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /PASS fixture\/c/, r.out);
};
const width = (px) => ({ kind: "length", prop: "rect.width", px });

test("no case at all is a failure", async () => {
  const r = await run([], []);
  assert.equal(r.code, 1, r.out);
  assert.match(r.out, /no case ran/);
});

test("families without cases are reported, and a run of only them fails", async () => {
  const r = await run([], [{ name: "stub", cases: [] }]);
  assert.equal(r.code, 1, r.out);
  assert.match(r.out, /stub: no cases yet/);
  assert.match(r.out, /no case ran/);
});

test("--family and --skip-family split a run, and no case falls out", async () => {
  const families = ["a", "b", "c"].map((name) => ({ name, cases: [one(width(100))] }));
  const ran = async (...args) => {
    const r = await run([], families, args);
    return { ...r, names: [...r.out.matchAll(/^PASS (\w+)\//gm)].map((m) => m[1]).join("") };
  };
  assert.equal((await ran("--family", "b")).names, "b");
  assert.equal((await ran("--skip-family", "b")).names, "ac");
  const unknown = await ran("--skip-family", "d");
  assert.equal(unknown.code, 2, unknown.out);
  assert.match(unknown.out, /no such family: d/);
  const none = await ran("--family", "a", "--skip-family", "a");
  assert.equal(none.code, 1, none.out);
  assert.match(none.out, /no case ran/);
});

test("a selector that finds nothing is a failure", async () => {
  await fails(width(100), { selector: "#missing" }, /nothing matches #missing/);
  await fails({ kind: "position", relation: "inside", other: "#missing" }, {}, /nothing matches #missing/);
});

test("a case that is not measured is a failure", async () => {
  await fails({ kind: "no-such-kind" }, {}, /not measured/);
  await fails({ kind: "length", prop: "width", px: 1 }, { pseudo: "::before" }, /not measured: no ::before/);
  await fails({ kind: "length", prop: "max-width", px: 1 }, {}, /not measured/);
  await fails({ kind: "color", prop: "color", value: "var(--no-such)" }, {}, /not measured/);
  await fails(width(100), { page: "no-such-page" }, /not measured/);
});

test("a state that is not reached is a failure", async () => {
  await fails(width(100), { state: "hover", selector: "#covered" }, /not measured: hover not reached/);
  await fails(width(100), { state: "focus" }, /not measured: focus not reached/);
});

test("the browser has a mouse, as a desktop", async () => {
  await passes(width(90), { selector: "#pale" });
});

test("states reach the element", async () => {
  await passes(width(100));
  await passes(width(120), { state: "hover" });
  await passes(width(120), { state: "pressed" });
  await passes(width(40), { state: "focus", selector: "#next" });
  await passes(width(40), { state: "focus-hover", selector: "#next" });
  await passes(width(70), { state: "autofill", selector: "#filled" });
  await passes(width(30), { selector: "#filled" });
});

test("length", async () => {
  await passes(width(100.4));
  await fails(width(101), {}, /FAIL fixture\/c/);
  await passes({ kind: "length", prop: "rect.width", px: 90, op: "min" });
  await fails({ kind: "length", prop: "rect.width", px: 90, op: "max" }, {}, /FAIL/);
});

test("type role", async () => {
  await passes({ kind: "type", role: "label-large" });
  await fails({ kind: "type", role: "label-large" }, { selector: "#pale" }, /FAIL/);
});

test("color role", async () => {
  await passes({ kind: "color", prop: "background-color", value: "var(--md-sys-color-primary)" });
  await fails({ kind: "color", prop: "color", value: "var(--md-sys-color-primary)" }, {}, /FAIL/);
  await fails(
    { kind: "color", prop: "background-color", value: "color-mix(in srgb, #65558f 38%, transparent)" },
    {},
    /FAIL/
  );
});

test("contrast", async () => {
  await passes({ kind: "contrast", min: 4.5 });
  await fails({ kind: "contrast", min: 4.5 }, { selector: "#pale" }, /FAIL/);
});

test("position", async () => {
  await passes({ kind: "position", relation: "inside", other: "body" });
  await passes({ kind: "position", relation: "apart", other: "#pale" });
  await passes({ kind: "position", relation: "no-sideways-scroll" }, { selector: "html" });
  await fails({ kind: "position", relation: "inside", other: "#next" }, {}, /FAIL/);
  await fails({ kind: "position", relation: "start", other: "#pale" }, {}, /FAIL/);
  await fails({ kind: "position", relation: "past-center", other: "#box" }, {}, /FAIL/);
});

test("left of, in every direction", async () => {
  const left = { kind: "position", relation: "left-of", other: "#covered" };
  await passes({ ...left, other: "#filled" }, { selector: "#next" });
  await fails({ ...left, other: "#next" }, { selector: "#filled" }, /FAIL/);
});

test("facing of a symbol", async () => {
  await passes({ kind: "facing", mirrored: false }, { selector: "#icon" });
  await fails({ kind: "facing", mirrored: true }, { selector: "#icon" }, /FAIL/);
  await fails({ kind: "facing", mirrored: false }, {}, /no path/);
});

test("text in order", async () => {
  await passes({ kind: "text-in-order" });
  await fails({ kind: "text-in-order" }, { selector: "#back" }, /FAIL/);
});

test("not clipped", async () => {
  await passes({ kind: "position", relation: "unclipped", margin: 4 });
  await fails({ kind: "position", relation: "unclipped", margin: 20 }, {}, /FAIL/);
  await fails({ kind: "position", relation: "unclipped" }, { selector: "#cut" }, /FAIL/);
});

test("cases that share a load report as they would alone, in their order", async () => {
  const at = (id, expect, extra) => ({ ...one(expect, extra), id });
  const r = await run([
    at("a", width(100)),
    at("b", width(40), { selector: "#next" }),
    at("c", width(120), { state: "hover" }),
    at("d", width(100)),
    at("e", width(1), { selector: "#missing" }),
  ]);
  assert.equal(r.code, 1, r.out);
  assert.deepEqual(r.out.match(/(PASS|FAIL) fixture\/\w/g), [
    "PASS fixture/a",
    "PASS fixture/b",
    "PASS fixture/c",
    "PASS fixture/d",
    "FAIL fixture/e",
  ]);
});

test("hit area", async () => {
  await passes({ kind: "hit", control: "#next" }, { selector: "#next" });
  await fails({ kind: "hit", control: "#next", min: 48 }, { selector: "#next" }, /FAIL/);
  await fails({ kind: "hit", control: "#covered" }, { selector: "#covered" }, /FAIL/);
});

test("painted pixels", async () => {
  const at = [[0.9, 0.9]];
  await passes({ kind: "pixels", points: at, value: "#65558f" });
  await passes({ kind: "pixels", points: at, value: "#ffffff", differs: true });
  await fails({ kind: "pixels", points: at, value: "#ffffff" }, {}, /FAIL/);
});

test("glyphs: the text must be painted on its fill", async () => {
  const glyphs = (fill, ink) => ({ kind: "glyphs", fill, ink });
  await passes(glyphs("#65558f", "#ffffff"));
  // A block behind the text, as the backplate of forced colors paints it.
  await fails(glyphs("#ffffff", "#65558f"), {}, /FAIL/);
  await fails(glyphs("#65558f", "#00ff00"), {}, /FAIL/);
  await fails(glyphs("#65558f", "#ffffff"), { selector: "#filled" }, /not measured: no text/);
  await passes(glyphs("#65558f", "#ffffff"), { selector: "#icon" });
});

test("style, selector state and actions before the check", async () => {
  await passes({ kind: "style", prop: "height", equals: "40px" });
  await fails({ kind: "style", prop: "height", equals: "41px" }, {}, /FAIL/);
  await passes({ kind: "matches", selector: "div" });
  await fails({ kind: "matches", selector: ":modal" }, {}, /FAIL/);
  await passes({ kind: "matches", selector: ":focus" }, { selector: "#next", before: [{ click: "#next" }] });
  await passes({ kind: "length", prop: "rect.width", px: 616 }, { selector: "body", before: [{ resize: 616 }] });
});

test("a page that hangs fails with its page name and does not stop other pages", async () => {
  const r = await run(
    [
      { ...one(width(100)), id: "stuck-1", page: "hung-page" },
      { ...one(width(100)), id: "stuck-2", page: "hung-page" },
      { ...one(width(100)), id: "ok" },
    ],
    undefined,
    [],
    {
      extraPages: {
        "hung-page": { html: "<!doctype html><html><head></head><body><script>while (true) {}</script></body></html>" },
      },
      env: { STYLE_PROBE_CASE_LIMIT_MS: "5000" },
      timeout: 25_000,
    }
  );
  assert.equal(r.code, 1, r.out);
  assert.match(r.out, /FAIL fixture\/stuck-1 .*not measured: page hung-page did not finish in 5 s/, r.out);
  assert.match(r.out, /FAIL fixture\/stuck-2 .*not measured: page hung-page/, r.out);
  assert.match(r.out, /PASS fixture\/ok/, r.out);
  assert.deepEqual(r.out.match(/(PASS|FAIL) fixture\/[\w-]+/g), [
    "FAIL fixture/stuck-1",
    "FAIL fixture/stuck-2",
    "PASS fixture/ok",
  ]);
});

const standInDir = (extraPages, cases) => {
  const dir = mkdtempSync(join(tmpdir(), "surface-style-standin-"));
  dirs.push(dir);
  writeFileSync(join(dir, "page.html"), PAGE);
  const pages = { page: { script: true } };
  for (const [name, { html, script = true }] of Object.entries(extraPages)) {
    writeFileSync(join(dir, `${name}.html`), html);
    pages[name] = { script };
  }
  writeFileSync(join(dir, "test.css"), CSS);
  writeFileSync(join(dir, "test.js"), "function defineSurfaceElements() {}");
  writeFileSync(join(dir, "cases.json"), JSON.stringify({ pages, families: [{ name: "fixture", cases }] }));
  return dir;
};

test("a responding page that stays loading names the page and skips its shared group", async () => {
  const dir = standInDir(
    {
      "waiting-page": { html: "<!doctype html><html><head></head><body><div id='waiting-page'></div></body></html>" },
    },
    [
      { ...one(width(100)), id: "wait-1", page: "waiting-page" },
      { ...one(width(100)), id: "wait-2", page: "waiting-page" },
      { ...one(width(100)), id: "ok" },
    ]
  );
  const page = `(() => {
    let current = "";
    return {
      answer(method, params) {
        if (method === "Page.navigate") { current = ""; return { result: {} }; }
        if (method !== "Runtime.evaluate") return { result: {} };
        const expr = params.expression;
        if (expr.includes("document.write(")) {
          current = expr.includes("waiting-page") ? "waiting-page" : "ok";
          if (current === "waiting-page") log("write waiting-page");
          return { result: { result: { value: true } } };
        }
        if (expr === 'document.readyState === "complete"') {
          return { result: { result: { value: current !== "waiting-page" } } };
        }
        if (expr.includes("getComputedStyle")) {
          return { result: { result: { value: { ok: true, got: "100px", want: "100px" } } } };
        }
        return { result: { result: { value: true } } };
      },
    };
  })()`;
  const probe = startProbe(dir, "material-style-probe.mjs", [dir, join(dir, "test.css"), join(dir, "test.js")], page, {
    env: { STYLE_PROBE_CASE_LIMIT_MS: "20000" },
  });
  try {
    const { code, out } = await probe.ended("waiting-page probe", 25_000);
    assert.equal(code, 1, out);
    assert.match(out, /FAIL fixture\/wait-1 .*not measured: page waiting-page: timed out waiting for the page to load/, out);
    assert.match(out, /FAIL fixture\/wait-2 .*not measured: page waiting-page/, out);
    assert.match(out, /PASS fixture\/ok/, out);
    assert.equal(probe.lines("write waiting-page").length, 1, out);
  } finally {
    probe.clean();
  }
});

test("overall timeout lists pages that already timed out as well as running pages", async () => {
  const slowCases = Array.from({ length: 28 }, (_, i) => ({
    ...one(width(100)),
    id: `slow-${i}`,
    page: "slow-page",
    state: "hover",
  }));
  const dir = standInDir(
    {
      "hung-page": { html: "<!doctype html><html><head></head><body><div id='hung-page'></div></body></html>" },
      "slow-page": { html: "<!doctype html><html><head></head><body><div id='slow-page'></div></body></html>" },
    },
    [
      { ...one(width(100)), id: "stuck-1", page: "hung-page" },
      { ...one(width(100)), id: "stuck-2", page: "hung-page" },
      ...slowCases,
    ]
  );
  const page = `(() => {
    let current = "";
    let slowUntil = 0;
    return {
      answer(method, params) {
        if (method === "Page.navigate") { current = ""; return { result: {} }; }
        if (method !== "Runtime.evaluate") return { result: {} };
        const expr = params.expression;
        if (expr.includes("document.write(")) {
          if (expr.includes("hung-page")) { current = "hung-page"; return; }
          current = "slow-page";
          slowUntil = Date.now() + 250;
          return { result: { result: { value: true } } };
        }
        if (current === "hung-page") return;
        if (expr === 'document.readyState === "complete"') {
          return { result: { result: { value: Date.now() >= slowUntil } } };
        }
        if (expr.includes("getComputedStyle")) {
          return { result: { result: { value: { ok: true, got: "100px", want: "100px" } } } };
        }
        if (expr.includes("getBoundingClientRect")) {
          return { result: { result: { value: [10, 10] } } };
        }
        return { result: { result: { value: true } } };
      },
    };
  })()`;
  const probe = startProbe(dir, "material-style-probe.mjs", [dir, join(dir, "test.css"), join(dir, "test.js")], page, {
    env: { STYLE_PROBE_CASE_LIMIT_MS: "600", STYLE_PROBE_LIMIT_MS: "1400" },
  });
  try {
    const { code, out } = await probe.ended("overall timeout probe", 15_000);
    assert.equal(code, 1, out);
    assert.match(out, /FAIL the run took more than /, out);
    assert.match(out, /timed out:[^\n]*hung-page/, out);
    assert.match(out, /running:[^\n]*slow-page/, out);
  } finally {
    probe.clean();
  }
});

test("slow stdout reader still receives all failures and summary", async () => {
  const rule = "Rule text long enough to exceed the pipe buffer across 1546 cases ".repeat(2).trim();
  const cases = Array.from({ length: 1546 }, (_, i) => ({
    ...one(width(100)),
    id: i === 1545 ? "last-fail" : `c${i}`,
    rule,
  }));
  const dir = standInDir({}, cases);
  const tmp = join(dir, "tmp");
  mkdirSync(tmp);
  const preload = join(dir, "preload.mjs");
  const standInUrl = new URL("lib/stand-in.mjs", import.meta.url).href;
  writeFileSync(
    preload,
    `import { connect } from ${JSON.stringify(standInUrl)};
connect(() => ({
  answer(method, params) {
    if (method !== "Runtime.evaluate") return { result: {} };
    const expr = params.expression;
    if (expr.includes("getComputedStyle")) {
      const last = expr.includes('"last-fail"');
      return { result: { result: { value: last ? { ok: false, got: "wrong", want: "right" } : { ok: true, got: "100px", want: "100px" } } } };
    }
    return { result: { result: { value: true } } };
  },
}));
`
  );
  const child = spawn(
    process.execPath,
    ["--import", pathToFileURL(preload).href, runner, dir, join(dir, "test.css"), join(dir, "test.js")],
    {
      stdio: ["ignore", "pipe", "pipe"],
      env: { ...process.env, TMPDIR: tmp, CHROME: standInChrome(dir) },
    }
  );
  const readSlowly = (stream) =>
    new Promise((resolve) => {
      const chunks = [];
      let ended = false;
      let waiting = false;
      const pull = () => {
        waiting = false;
        const chunk = stream.read(16 * 1024) ?? (ended ? stream.read() : null);
        if (chunk !== null) {
          chunks.push(chunk);
          waiting = true;
          setTimeout(pull, 6);
        } else if (ended) {
          resolve(Buffer.concat(chunks).toString("utf8"));
        }
      };
      stream.on("readable", () => {
        if (!waiting) pull();
      });
      stream.once("end", () => {
        ended = true;
        if (!waiting) pull();
      });
    });
  const timer = setTimeout(() => child.kill("SIGTERM"), 15_000);
  let err = "";
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk) => (err += chunk));
  try {
    const [out, code] = await Promise.all([
      readSlowly(child.stdout),
      new Promise((resolve) => child.once("close", resolve)),
    ]);
    assert.equal(code, 1, err + out.slice(-500));
    assert.equal((out.match(/^(PASS|FAIL) fixture\//gm) || []).length, 1546, err + out.slice(-500));
    assert.match(out, /FAIL fixture\/last-fail /, err + out.slice(-500));
    assert.match(out, /1546 cases, 1 failed,/, err + out.slice(-500));
  } finally {
    clearTimeout(timer);
    if (child.exitCode === null) child.kill("SIGKILL");
  }
});

test("overall timeout during slow stdout flush still exits 1", async () => {
  const rule = "Rule text long enough to exceed the pipe buffer across 1546 cases ".repeat(2).trim();
  const cases = Array.from({ length: 1546 }, (_, i) => ({
    ...one(width(100)),
    id: `c${i}`,
    rule,
  }));
  const dir = standInDir({}, cases);
  const tmp = join(dir, "tmp");
  mkdirSync(tmp);
  const preload = join(dir, "preload.mjs");
  const standInUrl = new URL("lib/stand-in.mjs", import.meta.url).href;
  writeFileSync(
    preload,
    `import { connect } from ${JSON.stringify(standInUrl)};
connect(() => ({
  answer(method, params) {
    if (method !== "Runtime.evaluate") return { result: {} };
    if (params.expression.includes("getComputedStyle")) {
      return { result: { result: { value: { ok: true, got: "100px", want: "100px" } } } };
    }
    return { result: { result: { value: true } } };
  },
}));
`
  );
  const child = spawn(
    process.execPath,
    ["--import", pathToFileURL(preload).href, runner, dir, join(dir, "test.css"), join(dir, "test.js")],
    {
      stdio: ["ignore", "pipe", "pipe"],
      env: { ...process.env, TMPDIR: tmp, CHROME: standInChrome(dir), STYLE_PROBE_LIMIT_MS: "400" },
    }
  );
  const timer = setTimeout(() => child.kill("SIGTERM"), 15_000);
  let err = "";
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk) => (err += chunk));
  const outPromise = new Promise((resolve) => {
    const chunks = [];
    child.stdout.once("readable", () => {
      setTimeout(() => {
        child.stdout.on("data", (chunk) => chunks.push(chunk));
        child.stdout.resume();
      }, 800);
    });
    child.stdout.once("end", () => resolve(Buffer.concat(chunks).toString("utf8")));
  });
  try {
    const [out, code] = await Promise.all([
      outPromise,
      new Promise((resolve) => child.once("close", resolve)),
    ]);
    assert.match(out, /FAIL the run took more than 0\.4 s/, err + out.slice(-500));
    assert.equal(code, 1, err + out.slice(-500));
  } finally {
    clearTimeout(timer);
    if (child.exitCode === null) child.kill("SIGKILL");
  }
});

test("relaunch failure after load timeout still reports timed-out pages and launch error", async () => {
  const extraPages = {};
  const cases = [];
  for (let k = 1; k <= 4; k += 1) {
    const name = `waiting-page-${k}`;
    extraPages[name] = { html: `<!doctype html><html><head></head><body><div id='${name}'></div></body></html>` };
    cases.push({ ...one(width(100)), id: `w${k}-1`, page: name });
    cases.push({ ...one(width(100)), id: `w${k}-2`, page: name });
  }
  cases.push({ ...one(width(100)), id: "ok" });
  const dir = standInDir(extraPages, cases);
  const tmp = join(dir, "tmp");
  mkdirSync(tmp);
  const preload = join(dir, "preload.mjs");
  const standInUrl = new URL("lib/stand-in.mjs", import.meta.url).href;
  writeFileSync(
    preload,
    `import { connect } from ${JSON.stringify(standInUrl)};
let firstWaitingAt = 0;
connect(() => {
  let current = "";
  return {
    answer(method, params) {
      if (method === "Page.navigate") { current = ""; return { result: {} }; }
      if (method !== "Runtime.evaluate") return { result: {} };
      const expr = params.expression;
      if (expr.includes("document.write(")) {
        const match = expr.match(/waiting-page-\\d+/);
        current = match ? match[0] : "ok";
        if (match && !firstWaitingAt) firstWaitingAt = Date.now();
        return { result: { result: { value: true } } };
      }
      if (expr === 'document.readyState === "complete"') {
        return { result: { result: { value: !current.startsWith("waiting-page-") } } };
      }
      if (expr.includes("getComputedStyle")) {
        return { result: { result: { value: { ok: true, got: "100px", want: "100px" } } } };
      }
      return { result: { result: { value: true } } };
    },
  };
});
const BaseWS = globalThis.WebSocket;
globalThis.WebSocket = class {
  constructor(...args) {
    if (firstWaitingAt && Date.now() - firstWaitingAt >= 9500) {
      const fake = new EventTarget();
      fake.close = () => {};
      queueMicrotask(() => fake.dispatchEvent(new Event("error")));
      return fake;
    }
    return new BaseWS(...args);
  }
};
`
  );
  const child = spawn(
    process.execPath,
    ["--import", pathToFileURL(preload).href, runner, dir, join(dir, "test.css"), join(dir, "test.js")],
    {
      stdio: ["ignore", "pipe", "pipe"],
      env: { ...process.env, TMPDIR: tmp, CHROME: standInChrome(dir) },
    }
  );
  const timer = setTimeout(() => child.kill("SIGTERM"), 20_000);
  let out = "";
  let err = "";
  child.stdout.setEncoding("utf8");
  child.stderr.setEncoding("utf8");
  child.stdout.on("data", (chunk) => (out += chunk));
  child.stderr.on("data", (chunk) => (err += chunk));
  try {
    const code = await new Promise((resolve) => child.once("close", resolve));
    assert.equal(code, 1, err + out);
    assert.match(out, /FAIL fixture\/w\d+-1 .*waiting-page-\d+: timed out waiting for the page to load/, err + out);
    assert.match(out, /FAIL fixture\/w\d+-2 .*waiting-page-\d+/, err + out);
    assert.match(out, /FAIL timed out pages:[^\n]*waiting-page-\d+/, err + out);
    assert.match(out, /FAIL page (page|waiting-page-\d+):/, err + out);
  } finally {
    clearTimeout(timer);
    if (child.exitCode === null) child.kill("SIGKILL");
  }
});
