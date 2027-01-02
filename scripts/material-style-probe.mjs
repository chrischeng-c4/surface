// The HTML computed style check (docs/verification.md, issue 505). It loads the
// pages that the style_check example wrote, with the built CSS and JS, in
// headless Chrome, and runs each case of cases.json.
//
// Usage: node scripts/material-style-probe.mjs <dir> [surface-material.css]
//        [surface-elements.js] [--family <name>]... [--skip-family <name>]...
//        [--no-reuse] [--values]
//
// Cases that only read, on the same page in the same mode at rest, share one
// load. --no-reuse loads the page for each case. --values prints what a passing
// case measured, to compare the two.
// Set CHROME to the Chrome or Chromium binary (see scripts/lib/cdp.mjs).
//
// Work units run across up to 4 headless Chrome workers at once (matching
// scripts/lib/page-lock.mjs). Each case has a 30 s limit (override with
// STYLE_PROBE_CASE_LIMIT_MS for tests), and each `until` poll loop during page
// load checks a min(10 s, CASE_LIMIT_MS) deadline between non-truthy answers
// (a single hung poll is still stopped by CASE_LIMIT_MS). A page that hangs or
// times out while loading closes its browser, fails with the page name, skips
// the rest of its shared group, and lets other pages run. If a worker later
// fails fatally, failed cases, timed-out pages, and the failing page are still
// printed before exiting 1. Once the 3-minute overall limit (override with
// STYLE_PROBE_LIMIT_MS for tests) fires, exit code 1 is guaranteed and both
// timed-out and active pages are listed. Before a normal exit, stdout is
// flushed so a slow reader does not lose trailing failures or the summary.
// Exits 1 when a check fails, when a case is not measured, when a selector
// finds nothing, when no case runs, or when the run exceeds the overall limit.
import { readFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { launch, until } from "./lib/cdp.mjs";

const parseLimitMs = (name, fallback) => {
  const raw = process.env[name];
  if (raw === undefined || raw === "") return fallback;
  const ms = Number(raw);
  if (!Number.isFinite(ms) || ms <= 0) {
    console.error(`invalid ${name}: ${raw}`);
    process.exit(2);
  }
  return ms;
};
const LIMIT_MS = parseLimitMs("STYLE_PROBE_LIMIT_MS", 180_000);
const CASE_LIMIT_MS = parseLimitMs("STYLE_PROBE_CASE_LIMIT_MS", 30_000);
const PAGE_LOAD_LIMIT_MS = Math.min(10_000, CASE_LIMIT_MS);
const started = Date.now();

const positional = [];
const only = new Set();
const skipped = new Set();
const flags = new Set();
for (let i = 2; i < process.argv.length; i += 1) {
  if (process.argv[i] === "--family") only.add(process.argv[(i += 1)]);
  else if (process.argv[i] === "--skip-family") skipped.add(process.argv[(i += 1)]);
  else if (["--no-reuse", "--values"].includes(process.argv[i])) flags.add(process.argv[i]);
  else positional.push(process.argv[i]);
}
const root = new URL("../crates/surface-material-html/assets/", import.meta.url);
const [
  dir,
  cssPath = new URL("css/surface-material.css", root),
  jsPath = new URL("js/surface-elements.js", root),
] = positional;
if (!dir) {
  console.error("usage: node scripts/material-style-probe.mjs <dir> [css] [js] [--family <name>] [--skip-family <name>]");
  process.exit(2);
}

const { pages, families: all } = JSON.parse(readFileSync(join(dir, "cases.json"), "utf8"));
const unknown = [...only, ...skipped].filter((name) => !all.some((f) => f.name === name));
if (unknown.length) {
  console.error(`no such family: ${unknown.join(", ")}`);
  process.exit(2);
}
const families = all.filter((f) => (!only.size || only.has(f.name)) && !skipped.has(f.name));
if (families.every((f) => f.cases.length === 0)) {
  for (const f of families) console.log(`${f.name}: no cases yet`);
  console.log("FAIL no case ran");
  process.exit(1);
}

const css = readFileSync(cssPath, "utf8");
const js = readFileSync(jsPath, "utf8").replace(/^export /gm, "");
const q = JSON.stringify;

const htmlCache = new Map();
const pageHtml = (name) => {
  if (!htmlCache.has(name)) {
    const raw = readFileSync(join(dir, `${name}.html`), "utf8");
    htmlCache.set(name, raw.replace("<head>", () => `<head><style>${css}</style>`));
  }
  return htmlCache.get(name);
};

/** A case that could not be measured. It is a failure, never a pass. */
class Miss extends Error {}
/** A page that timed out while loading. Remaining cases in its shared group skip it. */
class PageTimeout extends Error {}
/** A fatal worker failure annotated with the page the worker was on. */
class WorkerError extends Error {
  constructor(page, cause) {
    super(cause instanceof Error ? cause.message : String(cause), { cause });
    this.page = page;
  }
}
const miss = (reason) => {
  throw new Miss(reason);
};

const writeAll = (text) =>
  new Promise((resolve) => {
    if (!text || process.stdout.writableEnded || process.stdout.destroyed) return resolve();
    let settled = false;
    const done = () => {
      if (settled) return;
      settled = true;
      process.stdout.off("error", done);
      process.stdout.off("close", done);
      resolve();
    };
    process.stdout.once("error", done);
    process.stdout.once("close", done);
    process.stdout.write(text, done);
  });

// Runs inside the page. Returns {ok, got, want} or {miss}.
const measure = (c) => {
  const e = c.expect;
  const miss = (why) => ({ miss: why });
  const find = (selector) => document.querySelector(selector);
  const el = find(c.selector);
  if (!el) return miss(`nothing matches ${c.selector}`);
  const pseudo = c.pseudo || null;
  const cs = getComputedStyle(el, pseudo);
  if (pseudo === "::before" || pseudo === "::after") {
    if (cs.content === "none" || cs.content === "normal") return miss(`no ${pseudo} box on ${c.selector}`);
  }
  if (pseudo === "::backdrop" && !el.matches(":modal")) return miss(`no ::backdrop: ${c.selector} is not modal`);

  const probe = (styles) => {
    const i = document.createElement("i");
    i.style.forcedColorAdjust = "none";
    for (const [k, v] of Object.entries(styles)) i.style.setProperty(k, v);
    document.body.append(i);
    return i;
  };
  /** The computed color of a CSS color expression, or null when it has none. */
  const resolve = (value) => {
    // A var() that is not defined computes to the inherited color, so compare
    // against two different inherited colors.
    const read = (parent) => {
      const holder = probe({ color: parent });
      const i = document.createElement("i");
      i.style.forcedColorAdjust = "none";
      i.style.color = value;
      const declared = i.style.color !== "";
      holder.append(i);
      const got = declared ? getComputedStyle(i).color : null;
      holder.remove();
      return got;
    };
    const a = read("rgb(1, 2, 3)");
    return a !== null && a === read("rgb(4, 5, 6)") ? a : null;
  };
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 1;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  const paint = (...colors) => {
    ctx.clearRect(0, 0, 1, 1);
    for (const color of colors) {
      ctx.fillStyle = "#010203";
      ctx.fillStyle = color;
      if (ctx.fillStyle === "#010203") return null;
      ctx.fillRect(0, 0, 1, 1);
    }
    return [...ctx.getImageData(0, 0, 1, 1).data].slice(0, 3);
  };
  const near = (a, b, tolerance) => a.every((v, i) => Math.abs(v - b[i]) <= tolerance);

  if (e.kind === "length") {
    let got;
    if (e.prop === "content.left" || e.prop === "content.right") {
      // Where the text starts: the border box less its border and padding.
      const side = e.prop.slice(8);
      const inset = Number.parseFloat(cs.getPropertyValue(`border-${side}-width`)) + Number.parseFloat(cs.getPropertyValue(`padding-${side}`));
      got = el.getBoundingClientRect()[side] + (side === "left" ? inset : -inset);
    } else if (e.prop.startsWith("rect.")) {
      if (pseudo) return miss("a pseudo element has no rectangle");
      got = el.getBoundingClientRect()[e.prop.slice(5)];
    } else {
      const raw = cs.getPropertyValue(e.prop);
      got = raw.endsWith("px") ? Number.parseFloat(raw) : NaN;
      if (!Number.isFinite(got)) return miss(`${e.prop} is "${raw}", not a length`);
    }
    if (!Number.isFinite(got)) return miss(`${e.prop} has no value`);
    const op = e.op || "eq";
    const ok = op === "min" ? got >= e.px - 0.5 : op === "max" ? got <= e.px + 0.5 : Math.abs(got - e.px) <= 0.5;
    return { ok, got: `${Math.round(got * 100) / 100}px`, want: `${op === "eq" ? "" : `${op} `}${e.px}px` };
  }
  if (e.kind === "style") {
    const got = cs.getPropertyValue(e.prop);
    if (got === "") return miss(`${e.prop} has no computed value`);
    return { ok: got === e.equals, got, want: e.equals };
  }
  if (e.kind === "matches") {
    return { ok: el.matches(e.selector), got: `${el.matches(e.selector)}`, want: `matches ${e.selector}` };
  }
  if (e.kind === "type") {
    const role = (part) => `var(--md-sys-typescale-${e.role}-${part})`;
    const i = probe({
      "font-size": role("size"),
      "line-height": role("line-height"),
      "letter-spacing": role("tracking"),
      "font-weight": role("weight"),
    });
    const want = getComputedStyle(i);
    if (!getComputedStyle(document.documentElement).getPropertyValue(`--md-sys-typescale-${e.role}-size`)) {
      i.remove();
      return miss(`no type role ${e.role}`);
    }
    const read = (s) => [s.fontSize, s.lineHeight, s.letterSpacing, s.fontWeight].join(" ");
    const result = { got: read(cs), want: `${read(want)} (${e.role})` };
    result.ok = result.got === read(want);
    i.remove();
    return result;
  }
  if (e.kind === "color") {
    const want = resolve(e.value);
    if (want === null) return miss(`${e.value} is not a color here`);
    const got = cs.getPropertyValue(e.prop);
    // Over white and over black, so that the alpha counts too.
    const pairs = ["#fff", "#000"].map((bg) => [paint(bg, got), paint(bg, want)]);
    if (pairs.flat().some((p) => p === null)) return miss(`cannot paint ${got} or ${want}`);
    return { ok: pairs.every(([a, b]) => near(a, b, 1)), got, want: `${want} (${e.value})` };
  }
  if (e.kind === "contrast") {
    if (!el.textContent.trim() && !el.value) return miss("no text");
    const layers = [];
    for (let n = el; n; n = n.parentElement) layers.unshift(getComputedStyle(n).backgroundColor);
    const base = resolve("Canvas");
    const bg = paint(base, ...layers);
    const fg = paint(base, ...layers, cs.color);
    if (!bg || !fg) return miss("cannot paint the colors");
    const luminance = (rgb) => {
      const [r, g, b] = rgb.map((v) => {
        const s = v / 255;
        return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const [hi, lo] = [luminance(fg), luminance(bg)].sort((a, b) => b - a);
    const ratio = (hi + 0.05) / (lo + 0.05);
    return { ok: ratio >= e.min, got: `${ratio.toFixed(2)}:1 rgb(${fg}) on rgb(${bg})`, want: `at least ${e.min}:1` };
  }
  if (e.kind === "position") {
    if (e.relation === "no-sideways-scroll") {
      return { ok: el.scrollWidth <= el.clientWidth + 1, got: `scroll ${el.scrollWidth}`, want: `at most ${el.clientWidth}` };
    }
    if (e.relation === "unclipped") {
      const r = el.getBoundingClientRect();
      if (!r.width || !r.height) return miss("an empty rectangle");
      const m = e.margin || 0;
      let [left, top, right, bottom] = [0, 0, document.documentElement.clientWidth, window.innerHeight];
      for (let n = el.parentElement; n && n !== document.documentElement; n = n.parentElement) {
        const s = getComputedStyle(n);
        if (s.overflowX === "visible" && s.overflowY === "visible") continue;
        const box = n.getBoundingClientRect();
        [left, top] = [Math.max(left, box.left), Math.max(top, box.top)];
        [right, bottom] = [Math.min(right, box.right), Math.min(bottom, box.bottom)];
      }
      const ok = r.left - m >= left - 1 && r.top - m >= top - 1 && r.right + m <= right + 1 && r.bottom + m <= bottom + 1;
      const show = (...v) => v.map(Math.round).join(",");
      return { ok, got: `${show(r.left - m, r.top - m, r.right + m, r.bottom + m)} in ${show(left, top, right, bottom)}`, want: "not clipped" };
    }
    const other = find(e.other);
    if (!other) return miss(`nothing matches ${e.other}`);
    const a = el.getBoundingClientRect();
    const b = other.getBoundingClientRect();
    if (!a.width || !a.height || !b.width || !b.height) return miss("an empty rectangle");
    const rtl = cs.direction === "rtl";
    const before = a.right <= b.left + 1;
    const behind = a.left >= b.right - 1;
    const tests = {
      "left-of": () => a.right <= b.left + 1,
      "past-center": () => a.left >= (b.left + b.right) / 2 + 5,
      inside: () => a.left >= b.left - 1 && a.right <= b.right + 1 && a.top >= b.top - 1 && a.bottom <= b.bottom + 1,
      start: () => (rtl ? behind : before),
      end: () => (rtl ? before : behind),
      apart: () => Math.min(a.right, b.right) - Math.max(a.left, b.left) <= 1 || Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) <= 1,
      "centered-inline": () => Math.abs(a.left + a.right - b.left - b.right) <= 2,
    };
    if (!tests[e.relation]) return miss(`no relation ${e.relation}`);
    const box = (r) => [r.left, r.top, r.width, r.height].map(Math.round).join(",");
    return { ok: tests[e.relation](), got: `${box(a)} vs ${box(b)}`, want: `${e.relation} ${e.other}` };
  }
  if (e.kind === "hit") {
    const control = find(e.control);
    if (!control) return miss(`nothing matches ${e.control}`);
    let r = el.getBoundingClientRect();
    if (e.min) r = new DOMRect(r.x + (r.width - e.min) / 2, r.y + (r.height - e.min) / 2, e.min, e.min);
    if (!r.width || !r.height) return miss("an empty rectangle");
    const points = [
      [r.left + 1, r.top + 1], [r.right - 1, r.top + 1], [r.left + 1, r.bottom - 1],
      [r.right - 1, r.bottom - 1], [r.left + r.width / 2, r.top + r.height / 2],
    ];
    const lost = points.filter(([x, y]) => !document.elementFromPoint(x, y)?.closest(e.control));
    window.__runs = 0;
    control.addEventListener("click", () => (window.__runs += 1), true);
    // Count the click; do not follow a link or send a form.
    for (const type of ["click", "submit"]) document.addEventListener(type, (event) => event.preventDefault());
    return {
      ok: lost.length === 0,
      got: `${lost.length} of 5 points miss`,
      want: `${e.control} at corners and center`,
      click: points[4],
    };
  }
  if (e.kind === "glyphs") {
    const [fill, ink] = [resolve(e.fill), resolve(e.ink)];
    if (fill === null || ink === null) return miss(`${e.fill} or ${e.ink} is not a color here`);
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    let text = walker.nextNode();
    while (text && !text.textContent.trim()) text = walker.nextNode();
    // An icon has no text: its own box is read.
    if (!text && !(el instanceof SVGElement)) return miss("no text");
    el.scrollIntoView({ block: "nearest" });
    const range = document.createRange();
    if (text) range.selectNodeContents(text);
    const r = (text ? range : el).getBoundingClientRect();
    if (!r.width || !r.height) return miss("an empty rectangle");
    const base = resolve("Canvas");
    return {
      clip: { x: r.x + window.scrollX, y: r.y + window.scrollY, width: r.width, height: r.height },
      want: [paint(base, fill), paint(base, ink)],
    };
  }
  if (e.kind === "text-in-order") {
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    let text = walker.nextNode();
    while (text && text.textContent.trim().length < 2) text = walker.nextNode();
    if (!text) return miss("no text of two characters");
    const at = (i) => {
      const range = document.createRange();
      range.setStart(text, i);
      range.setEnd(text, i + 1);
      return range.getBoundingClientRect();
    };
    const [first, last] = [at(0), at(text.textContent.length - 1)];
    if (!first.width || !last.width) return miss("an empty rectangle");
    return { ok: first.left < last.left, got: `first ${Math.round(first.left)}, last ${Math.round(last.left)}`, want: "first character left of the last" };
  }
  if (e.kind === "facing") {
    const path = el.querySelector("path");
    if (!path) return miss(`no path in ${c.selector}`);
    el.scrollIntoView({ block: "nearest" });
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) return miss("an empty rectangle");
    return {
      clip: { x: r.x + window.scrollX, y: r.y + window.scrollY, width: r.width, height: r.height },
      want: path.getAttribute("d"),
    };
  }
  if (e.kind === "pixels") {
    const want = resolve(e.value);
    if (want === null) return miss(`${e.value} is not a color here`);
    el.scrollIntoView({ block: "nearest" });
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) return miss("an empty rectangle");
    return {
      clip: { x: r.x + window.scrollX, y: r.y + window.scrollY, width: r.width, height: r.height },
      want: paint(resolve("Canvas"), want),
    };
  }
  return miss(`no check kind "${e.kind}"`);
};

const openSession = async () => {
  const browser = await launch({ name: "surface-style-probe" });
  const { send, evaluate, frame, press, mouse, center, clickAt, clickOn, close } = browser;

  // The date of the browser is set, so no case depends on the day of the run.
  await send("Page.enable");
  await send("Emulation.setTimezoneOverride", { timezoneId: "UTC" });
  await send("Page.addScriptToEvaluateOnNewDocument", {
    source: `(() => { const Real = Date; const now = Real.parse("2026-12-10T12:00:00Z");
      window.Date = class extends Real { constructor(...a) { super(...(a.length ? a : [now])); } }; })();`,
  });

  const samplePixels = async (e, clip, want) => {
    const shot = await send("Page.captureScreenshot", { format: "png", clip: { ...clip, scale: 1 } });
    const got = await evaluate(`(async () => {
      const image = new Image();
      image.src = "data:image/png;base64,${shot.result.data}";
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = image.width; canvas.height = image.height;
      const ctx = canvas.getContext("2d");
      ctx.drawImage(image, 0, 0);
      if (${q(e.kind)} === "facing") {
        const [w, h] = [image.width, image.height];
        const shot = ctx.getImageData(0, 0, w, h).data;
        // The corner of a symbol box is empty, so it gives the background.
        const ink = (i) => Math.abs(shot[i] - shot[0]) + Math.abs(shot[i + 1] - shot[1]) + Math.abs(shot[i + 2] - shot[2]) > 96;
        const draw = (flip) => {
          const c = document.createElement("canvas");
          c.width = w; c.height = h;
          const d = c.getContext("2d", { willReadFrequently: true });
          if (flip) { d.translate(w, 0); d.scale(-1, 1); }
          d.scale(w / 960, h / 960);
          d.translate(0, 960);
          d.fill(new Path2D(${q(want)}));
          return d.getImageData(0, 0, w, h).data;
        };
        return [draw(false), draw(true)].map((ref) => {
          let differ = 0;
          for (let i = 0; i < shot.length; i += 4) if (ink(i) !== ref[i + 3] > 127) differ += 1;
          return differ;
        });
      }
      if (${q(e.kind)} === "glyphs") {
        const data = ctx.getImageData(0, 0, image.width, image.height).data;
        const share = (want, tolerance) => {
          let n = 0;
          for (let i = 0; i < data.length; i += 4) {
            if (want.every((v, k) => Math.abs(data[i + k] - v) <= tolerance)) n += 1;
          }
          return n / (data.length / 4);
        };
        const want = ${q(want)};
        return { fill: share(want[0], 2), ink: share(want[1], 60) };
      }
      return ${q(e.points)}.map(([fx, fy]) => [...ctx.getImageData(
        Math.min(image.width - 1, Math.floor(fx * image.width)),
        Math.min(image.height - 1, Math.floor(fy * image.height)), 1, 1).data].slice(0, 3));
    })()`);
    if (e.kind === "facing") {
      const [plain, flipped] = got;
      const [near, far] = e.mirrored ? [flipped, plain] : [plain, flipped];
      return {
        ok: near < (far * 2) / 3,
        got: `${plain} pixels off as drawn, ${flipped} off flipped`,
        want: e.mirrored ? "mirrored" : "not mirrored",
      };
    }
    if (e.kind === "glyphs") {
      const percent = (v) => `${Math.round(v * 100)}%`;
      return {
        ok: got.fill >= 0.4 && got.ink >= 0.04,
        got: `fill ${percent(got.fill)}, ink ${percent(got.ink)}`,
        want: `fill rgb(${want[0]}) at least 40%, ink rgb(${want[1]}) at least 4%`,
      };
    }
    const near = (rgb) => rgb.every((v, i) => Math.abs(v - want[i]) <= 2);
    const ok = got.length > 0 && got.every((rgb) => near(rgb) !== Boolean(e.differs));
    return { ok, got: got.map((c) => `rgb(${c})`).join(" "), want: `${e.differs ? "not " : ""}rgb(${want})` };
  };

  /** Wait for the transitions that end. An endless animation is not waited for. */
  const settle = async () => {
    await frame();
    await evaluate(
      `Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {}))).then(() => true)`
    );
  };

  let media = "";
  const emulate = async (mode) => {
    const features = [
      { name: "prefers-color-scheme", value: mode.scheme || "light" },
      { name: "forced-colors", value: mode.forced ? "active" : "none" },
      { name: "prefers-reduced-motion", value: mode.motion ? "no-preference" : "reduce" },
    ];
    const width = mode.narrow ? 390 : 800;
    const next = q([features, width]);
    if (next === media) return;
    await send("Emulation.setEmulatedMedia", { features });
    await send("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: false });
    media = next;
  };

  const load = async (c) => {
    const page = pages[c.page];
    if (!page) miss(`no page ${c.page}`);
    const attrs = { dir: c.mode.rtl ? "rtl" : null, "data-sm-target": c.mode.touch ? "touch" : null, "data-sm-density": c.mode.density ?? null };
    const waitForPage = (what, probe) =>
      until(what, probe, PAGE_LOAD_LIMIT_MS).catch((error) => {
        throw new PageTimeout(`page ${c.page}: ${error.message}`);
      });
    // The pointer of the case before must not hover the new page.
    await mouse("mouseMoved", 1, 1);
    await send("Page.navigate", { url: "about:blank" });
    await waitForPage("an empty page", () => evaluate(`document.readyState === "complete" && !document.body?.firstChild`));
    const html = pageHtml(c.page);
    await evaluate(`document.open(); document.write(${q(html)}); document.close();
      for (const [k, v] of Object.entries(${q(attrs)})) if (v !== null) document.documentElement.setAttribute(k, v); true`);
    await waitForPage("the page to load", () => evaluate(`document.readyState === "complete"`));
    if (page.script) await evaluate(`${js}\n;defineSurfaceElements(); true`);
    await settle();
  };

  /** Bring the target into the state of the case, and prove that it is there. */
  const enter = async (c) => {
    const state = c.state || "rest";
    if (state === "rest") return async () => {};
    const target = c.target || c.selector;
    const matches = (s) => evaluate(`document.querySelector(${q(target)}).matches(${q(s)})`);
    await evaluate(`document.querySelector(${q(target)})?.scrollIntoView({ block: "nearest" }); true`);
    const at = await center(target);
    if (!at) miss(`nothing matches ${target}`);
    if (state === "focus" || state === "focus-hover") {
      const focused = () => evaluate(`document.activeElement === document.querySelector(${q(target)})`);
      for (let i = 0; i < 40 && !(await focused()); i += 1) await press("Tab");
      if (!(await focused()) || !(await matches(":focus-visible"))) miss(`focus not reached on ${target} (Tab)`);
    }
    if (state === "hover" || state === "focus-hover") {
      await mouse("mouseMoved", ...at);
      await frame();
      if (!(await matches(":hover"))) miss(`hover not reached on ${target}`);
    }
    if (state === "pressed") {
      await mouse("mouseMoved", ...at);
      await mouse("mousePressed", ...at, { button: "left", buttons: 1, clickCount: 1 });
      await frame();
      if (!(await matches(":active"))) miss(`pressed not reached on ${target}`);
      return async () => {
        await mouse("mouseMoved", 1, 1, { button: "left", buttons: 1 });
        await mouse("mouseReleased", 1, 1, { button: "left", clickCount: 1 });
      };
    }
    if (state === "autofill") {
      // Headless Chrome fills no form by itself; DevTools forces the state.
      await send("DOM.enable");
      await send("CSS.enable");
      const doc = await send("DOM.getDocument");
      const found = await send("DOM.querySelector", { nodeId: doc.result.root.nodeId, selector: target });
      const force = (forcedPseudoClasses) => send("CSS.forcePseudoState", { nodeId: found.result.nodeId, forcedPseudoClasses });
      await force(["autofill"]);
      await frame();
      if (!(await matches(":autofill"))) miss(`autofill not reached on ${target}`);
      return async () => {
        await force([]);
      };
    }
    if (!["focus", "focus-hover", "hover"].includes(state)) miss(`no state ${state}`);
    return async () => {};
  };

  /** The load that is on screen and still as it was. */
  let loaded = null;

  const run = async (c, key) => {
    if (key === null || key !== loaded) {
      loaded = null;
      await emulate(c.mode);
      await load(c);
      loaded = key;
    }
    for (const action of c.before || []) {
      if (action.click) await clickOn(action.click).catch((e) => miss(e.message));
      else if (action.press) await press(action.press);
      else if (action.resize) {
        await send("Emulation.setDeviceMetricsOverride", { width: action.resize, height: 900, deviceScaleFactor: 1, mobile: false });
        media = "";
        await frame();
        await frame();
      } else if (action.seek !== undefined)
        await evaluate(`document.getAnimations().forEach((a) => { a.pause(); a.currentTime = ${action.seek}; }); true`);
      else miss(`no action ${q(action)}`);
      if (!c.mode.motion) await settle();
    }
    const leave = await enter(c);
    try {
      // load() and each `before` action already settled the page; only a
      // state change in enter() needs another settle.
      if (!c.mode.motion && (c.state || "rest") !== "rest") await settle();
      let result = await evaluate(`(${measure})(${q(c)})`);
      if (!result) miss("the check returned nothing");
      if (result.miss) miss(result.miss);
      if (result.click) {
        await clickAt(...result.click);
        const runs = await evaluate("window.__runs");
        result = { ...result, ok: result.ok && runs === 1, got: `${result.got}, one click ran it ${runs} times` };
      }
      if (result.clip) result = await samplePixels(c.expect, result.clip, result.want);
      if (typeof result.ok !== "boolean") miss("the check gave no verdict");
      return result;
    } finally {
      await leave();
    }
  };

  return {
    run,
    invalidate: () => {
      loaded = null;
    },
    close,
  };
};

/** The load that a case can share with others, or null. A click (hit) or an
 * input before the check changes the page. */
const shared = (c) => {
  const reads = ["length", "style", "matches", "type", "color", "contrast", "position"];
  if (flags.has("--no-reuse") || (c.state || "rest") !== "rest" || c.before || c.mode.motion) return null;
  return reads.includes(c.expect.kind) ? q([c.page, c.mode]) : null;
};

const label = (c) => {
  const mode = Object.entries(c.mode)
    .map(([k, v]) => (v === true ? k : `${k}=${v}`))
    .join(" ");
  const state = c.state && c.state !== "rest" ? c.state : "";
  return [mode, state].filter(Boolean).join(" ");
};

const results = new Map();
const cases = families.flatMap((f) => f.cases);
// Group cases that share a load so each group runs in one browser; non-shared
// cases are single-case units. Run the largest groups first.
const grouped = new Map();
const units = [];
for (const c of cases) {
  const key = shared(c);
  if (key === null) {
    units.push({ key: null, cases: [c] });
  } else {
    if (!grouped.has(key)) {
      const unit = { key, cases: [] };
      grouped.set(key, unit);
      units.push(unit);
    }
    grouped.get(key).cases.push(c);
  }
}
units.sort((a, b) => b.cases.length - a.cases.length);

const sessions = new Set();
const activePages = new Map();
const timedOutPages = new Set();
let overallTimedOut = false;
const failRest = (unit, startIndex, reason) => {
  for (let j = startIndex; j < unit.cases.length; j += 1) {
    results.set(unit.cases[j], {
      ok: false,
      got: `not measured: page ${unit.cases[j].page} ${reason}`,
    });
  }
};
const formatCaseLine = (family, c, result) => {
  const tag = c.planned ? "planned" : "met";
  const detail = !result.ok || flags.has("--values");
  return (
    `${result.ok ? "PASS" : "FAIL"} ${family.name}/${c.id} [${label(c)}] ${tag}: ${c.rule}` +
    (detail ? ` (got ${result.got}${result.want ? `; want ${result.want}` : ""})` : "")
  );
};
const limit = setTimeout(() => {
  overallTimedOut = true;
  process.exitCode = 1;
  const parts = [];
  if (timedOutPages.size) parts.push(`timed out: ${[...timedOutPages].join(", ")}`);
  const running = [...new Set(activePages.values())];
  if (running.length) parts.push(`running: ${running.join(", ")}`);
  const detail = parts.length ? ` (${parts.join("; ")})` : "";
  Promise.all([
    Promise.race([
      writeAll(`FAIL the run took more than ${LIMIT_MS / 1000} s${detail}\n`),
      new Promise((r) => setTimeout(r, 2000)),
    ]),
    Promise.race([Promise.allSettled([...sessions].map((s) => s.close())), new Promise((r) => setTimeout(r, 7000))]),
  ]).finally(() => process.exit(1));
}, LIMIT_MS);

const runCase = async (session, c, key) => {
  let timer;
  const timeout = new Promise((resolve) => (timer = setTimeout(resolve, CASE_LIMIT_MS, "hung")));
  const work = session.run(c, key).then(
    (value) => ({ ok: true, value }),
    (error) => ({ ok: false, error })
  );
  try {
    const outcome = await Promise.race([work, timeout]);
    if (outcome === "hung") return { hung: true };
    if (outcome.ok) return { result: outcome.value };
    return { error: outcome.error };
  } finally {
    clearTimeout(timer);
  }
};

const workers = Math.max(1, Math.min(4, availableParallelism(), units.length));
let next = 0;
try {
  const outcomes = await Promise.allSettled(
    Array.from({ length: workers }, async (_, workerId) => {
      let session = null;
      let currentPage = null;
      try {
        while (next < units.length) {
          const unit = units[(next += 1) - 1];
          for (let i = 0; i < unit.cases.length; i += 1) {
            const c = unit.cases[i];
            currentPage = c.page;
            if (!session) {
              activePages.set(workerId, c.page);
              session = await openSession();
              sessions.add(session);
            }
            activePages.set(workerId, c.page);
            const outcome = await runCase(session, c, unit.key);
            if (outcome.hung || outcome.error instanceof PageTimeout) {
              timedOutPages.add(c.page);
              const reason = outcome.hung
                ? `page ${c.page} did not finish in ${CASE_LIMIT_MS / 1000} s`
                : outcome.error.message;
              results.set(c, { ok: false, got: `not measured: ${reason}` });
              failRest(unit, i + 1, outcome.hung ? "hung in an earlier case" : "timed out in an earlier case");
              const dead = session;
              session = null;
              sessions.delete(dead);
              await dead.close().catch(() => {});
              break;
            }
            if (outcome.error) {
              session.invalidate();
              results.set(c, {
                ok: false,
                got: `not measured: ${outcome.error instanceof Miss ? outcome.error.message : outcome.error}`,
              });
            } else {
              results.set(c, outcome.result);
            }
          }
        }
      } catch (error) {
        throw error instanceof WorkerError ? error : new WorkerError(currentPage, error);
      } finally {
        activePages.delete(workerId);
        if (session) {
          sessions.delete(session);
          await session.close().catch(() => {});
        }
      }
    })
  );
  const failed = outcomes.find((o) => o.status === "rejected");
  if (failed) throw failed.reason;
} catch (error) {
  await Promise.allSettled([...sessions].map((s) => s.close()));
  if (overallTimedOut) await new Promise(() => {});
  const lines = [];
  for (const family of families) {
    for (const c of family.cases) {
      const result = results.get(c);
      if (result && !result.ok) lines.push(formatCaseLine(family, c, result));
    }
  }
  if (timedOutPages.size) lines.push(`FAIL timed out pages: ${[...timedOutPages].join(", ")}`);
  const page = error instanceof WorkerError ? error.page : null;
  const message = error instanceof Error ? error.message : String(error);
  lines.push(`FAIL ${page ? `page ${page}: ` : ""}${message}`);
  await writeAll(lines.join("\n") + "\n");
  clearTimeout(limit);
  if (overallTimedOut) await new Promise(() => {});
  process.exit(1);
} finally {
  await Promise.allSettled([...sessions].map((s) => s.close()));
}

if (overallTimedOut) await new Promise(() => {});

let failures = 0;
let ran = 0;
const reportLines = [];
const summary = [];
for (const family of families) {
  if (family.cases.length === 0) {
    summary.push(`${family.name}: no cases yet`);
    continue;
  }
  const count = { failPlanned: 0, failMet: 0, passPlanned: 0 };
  for (const c of family.cases) {
    const result = results.get(c);
    ran += 1;
    if (!result.ok) {
      failures += 1;
      count[c.planned ? "failPlanned" : "failMet"] += 1;
    } else if (c.planned) count.passPlanned += 1;
    reportLines.push(formatCaseLine(family, c, result));
  }
  const failed = count.failPlanned + count.failMet;
  summary.push(
    `${family.name}: ${family.cases.length} cases, ${family.cases.length - failed} pass, ${failed} fail` +
      ` (planned rules ${count.failPlanned}, met rules ${count.failMet})` +
      (count.passPlanned ? `; ${count.passPlanned} cases of planned rules pass` : "")
  );
}
const output =
  [...reportLines, "", ...summary, `${ran} cases, ${failures} failed, ${((Date.now() - started) / 1000).toFixed(1)} s`].join(
    "\n"
  ) + "\n";
await writeAll(output);
clearTimeout(limit);
if (overallTimedOut) await new Promise(() => {});
process.exit(failures || ran === 0 ? 1 : 0);
