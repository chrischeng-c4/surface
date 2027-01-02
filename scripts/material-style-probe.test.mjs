// Tests of the runner material-style-probe.mjs itself: it must not report
// success for a case that it did not measure, and each kind of check must be
// able to pass and to fail. Needs Chrome, as the runner does.
//
// Usage: node --test scripts/material-style-probe.test.mjs
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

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
