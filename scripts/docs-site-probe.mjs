// Browser checks for the docs site (issues 474 and 489) over the Chrome DevTools
// Protocol, with trusted input and no npm dependencies. The driver is
// lib/cdp.mjs.
//
// Usage: cargo xtask docs-site build && node scripts/docs-site-probe.mjs [site-dir]
// Set CHROME to the Chrome or Chromium binary (default: the macOS app), and
// SHOTS to a directory to write screenshots, and ONLY=text to run only the
// checks that the canvas draws text (issue 490). It starts its own file server
// and a headless Chrome with a temporary profile, and stops both. The site is
// served below /surface/.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize, resolve } from "node:path";
import { launch, sleep } from "./lib/cdp.mjs";

const root = resolve(process.argv[2] || "target/web/docs-site");
if (!existsSync(join(root, "index.html"))) {
  console.error(`no site at ${root}; run cargo xtask docs-site build`);
  process.exit(1);
}
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".wasm": "application/wasm", ".css": "text/css", ".json": "application/json" };
// The site is served below /surface/, as on GitHub Pages. A request outside
// that path is a 404, so a link to the site root would fail here too.
const PREFIX = "/surface/";
// A page that no story makes: the parts of the page script for components
// that hold text or open an overlay. It uses the site's own script and styles.
const opt = (control, value, index, on, more = "") => `<button type="button" data-control="${control}" data-value="${value}" data-index="${index}" aria-pressed="${on}"${more} disabled>${value}</button>`;
const parts = (disabled) => `<div class="sm-x"><input id="name" type="text" value="first"${disabled ? " disabled" : ""}><input id="agree" type="checkbox"${disabled ? " disabled" : ""}><button type="button" id="tab" aria-controls="panel">Tab</button><div id="panel" aria-labelledby="tab" aria-describedby="hint count" tabindex="0">Panel</div></div>`;
const overlay = (disabled) => `<div class="ovtrig"><button type="button" id="trigger" data-sm-dialog-open="dlg">Open</button></div><surface-dialog class="sm-dialog-host" data-sm-dialog-id="dlg"><dialog id="dlg" class="sm-dialog"><div class="sm-dialog__surface"><h2>Title</h2><button type="button" data-sm-dialog-close>Close</button></div></dialog></surface-dialog>${parts(disabled)}`;
// State cards are copies of the whole preview, so their page has no overlay.
const fixture = (body, cards) => `<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="../assets/surface-material.css"><link rel="stylesheet" href="../assets/site.css"><script type="module" src="../assets/site.js"></script></head><body>
<div class="card pg" data-family="fixture" data-code="code.json">${opt("disabled", "on", 1, false, " data-toggle")}${["0", "-1", "-2", "-3"].map((d, i) => opt("density", d, i, i === 0, ` data-hint="${d}"`)).join("")}<p id="density-hint">0</p>${opt("theme", "light", 0, true)}${opt("theme", "dark", 1, false)}
<div class="m3 pbody ov" id="html-preview" data-density=".sm-x">${body(false)}</div></div>${cards ? `
<div class="m3 card statesrow"><div class="stc" data-state="focus" data-class="" data-set="" data-value="a &quot;b&quot; &lt;c&gt; 😀"><div class="stp">${body(false)}</div></div></div>` : ""}
<template data-preview="0">${body(false)}</template><template data-preview="1">${body(true)}</template></body></html>`;
// Tabs as the HTML crate writes them. With the control on, the second tab is off.
const tab = (id, on, off) => `<button type="button" role="tab" id="t-${id}" aria-controls="p-${id}" aria-selected="${on}" tabindex="${on ? 0 : -1}"${off ? " disabled" : ""}>${id}</button>`;
const tabs = (off) => `<surface-tabs class="sm-tabs-host"><div class="sm-tabs"><div class="sm-tabs__list" role="tablist" aria-label="Tabs">${tab("one", true, false)}${tab("two", false, off)}</div><div id="p-one" role="tabpanel">1</div><div id="p-two" role="tabpanel" hidden>2</div></div></surface-tabs>`;
// An open dialog in the pane, as a page with JavaScript off shows it.
const openDialog = `<div class="ovjs"></div><noscript><style>.ovjs{display:none}</style><surface-dialog class="sm-dialog-host"><dialog class="sm-dialog" open><div class="sm-dialog__surface"><h2 class="sm-dialog__headline">Delete item?</h2><p class="sm-dialog__supporting">It goes away.</p><div class="sm-dialog__actions"><button type="button" class="sm-button sm-button--text">Cancel</button><button type="button" class="sm-button sm-button--text">Delete</button></div></div></dialog></surface-dialog></noscript>`;
const page2 = (body) => `<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="../assets/surface-material.css"><link rel="stylesheet" href="../assets/site.css"><script type="module" src="../assets/site.js"></script></head><body><div class="card pg" data-family="fixture" data-code="code.json"><div class="pv"><div class="panes">${body}</div></div></div></body></html>`;
const pane = (body) => `<figure class="pane"><div class="m3 pbody ov">${body}</div></figure>`;
const FIXTURES = {
  "fixture/overlay.html": fixture(overlay, false),
  "fixture/cards.html": fixture((d) => `<div>${parts(d)}</div>`, true),
  "fixture/tabs.html": fixture(tabs, false),
  "fixture/dialog.html": page2(pane(openDialog) + pane("")),
  "fixture/canvas.html": page2(pane("") + pane(`<div class="gpu" id="gpu-pane" data-gpu="loading" data-wasm="mount.js"><canvas id="gpu-canvas"></canvas><div class="nogpu" hidden>WebGPU is not available</div></div>`)),
  // Stands for the wasm module: a scene that asks for 300 px, or that fails.
  "fixture/mount.js": `const mode = () => new URL(location.href).searchParams.get("mode");
export default async function () {}
export function mount_story(family, canvas, onStart) {
  if (mode() === "throw") throw new Error("duplicate stable ID: x");
  setTimeout(() => onStart(mode() === "error" ? "Surface host: duplicate stable ID: x" : null));
}
export const set_story = () => 300;
`,
};
// Width and height of a text on the canvas, in pixels, as Noto Sans draws it.
// After a change of a layout or a text, take the size from the failed check and
// look at the screenshot. The part of the canvas that is measured is at the call.
const TEXT = {
  home: [37, 12],
  small: [31, 11],
  medium: [36, 12],
  large: [52, 18],
  extraLarge: [69, 24],
  checkbox: [102, 16],
  switch: [38, 13],
  tabs: [286, 17],
  "text-fields": [43, 13],
  dialogs: [76, 12],
  menus: [50, 11],
  headline: [136, 20],
  typed: [125, 16],
};
const CODE = {};
for (const v of [0, 1]) for (const d of [0, 1, 2, 3]) for (const t of [0, 1]) CODE[`${v}|${d}|${t}`] = {};

const server = createServer((request, response) => {
  const pathname = decodeURIComponent(new URL(request.url, "http://x").pathname);
  if (!pathname.startsWith(PREFIX)) {
    response.writeHead(404).end("not found");
    return;
  }
  let path = normalize(pathname.slice(PREFIX.length)).replace(/^\/+/, "");
  if (path in FIXTURES || path === "fixture/code.json") {
    const json = path.endsWith(".json");
    response.writeHead(200, { "content-type": TYPES[extname(path)] });
    response.end(json ? JSON.stringify(CODE) : FIXTURES[path]);
    return;
  }
  if (path === "" || path.endsWith("/")) path += "index.html";
  try {
    const body = readFileSync(join(root, path));
    response.writeHead(200, { "content-type": TYPES[extname(path)] || "application/octet-stream" });
    response.end(body);
  } catch {
    response.writeHead(404).end("not found");
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}${PREFIX}`;

const results = [];
const check = (name, ok, detail = "") => {
  results.push(ok);
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${!ok && detail ? ` (${detail})` : ""}`);
};

let cdp;

// icon-buttons: issue 610.
async function iconButtonsPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll }) {
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/icon-buttons.html");
    errors.length = 0;
    const at = `icon button at ${width}`;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    const noScroll = () => js(`document.documentElement.scrollWidth <= document.documentElement.clientWidth`);
    check(`${at}: WebGPU preview starts`, await ready());
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const b = host.querySelector('.sm-icon-button'); const s = getComputedStyle(b); return [b.outerHTML, s.backgroundColor, s.color, s.borderRadius, s.borderColor, b.getBoundingClientRect().width, b.getBoundingClientRect().height, getComputedStyle(host).backgroundColor].join(); })()`);
    const facts = () => js(`document.querySelector('#facts').textContent`);
    const change = async (control, value, canvasChanges, codeChanges = true) => {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(600);
      check(`${at}: ${control} ${value} changes the HTML version`, (await view()) !== a);
      check(`${at}: ${control} ${value} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      if (codeChanges) check(`${at}: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
      check(`${at}: ${control} ${value} is marked`, (await js(`document.querySelector('[data-control="${control}"][data-value="${value}"]').getAttribute('aria-pressed')`)) === "true");
    };

    // An off Standard toggle draws as a command does.
    await change("type", "toggle-off", false);
    await change("type", "command", false);
    const small = await facts();
    for (const [control, value] of [
      ["appearance", "filled"],
      ["appearance", "tonal"],
      ["appearance", "outlined"],
      ["type", "toggle-on"],
      ["type", "toggle-off"],
      ["size", "extra-small"],
      ["size", "medium"],
      ["size", "large"],
    ]) await change(control, value, true);
    check(`${at}: the facts follow Size`, (await facts()) !== small, await facts());
    await change("density", "-3", true);
    check(`${at}: the facts give 84 dp for Large at density -3`, /\b84\b/.test(await facts()), await facts());
    check(`${at}: the HTML button is 84 px high`, (await js(`document.querySelector('#html-preview button').getBoundingClientRect().height`)) === 84);
    check(`${at}: the current size row is marked`, (await js(`document.querySelector('table[data-sizes] tr.cur').textContent`)).startsWith("Large (current)"));
    await change("theme", "dark", true);
    await change("disabled", "on", true);
    check(`${at}: no horizontal scroll with all controls set`, await noScroll());

    // The HTML version.
    await open("components/icon-buttons.html");
    await ready();
    const button = "#html-preview button";
    const state = () => js(`(() => { const b = document.querySelector('${button}'); const slots = [...b.querySelectorAll('.sm-icon-button__icon-slot')].map((s) => !s.hidden); return [b.getAttribute('aria-pressed'), ...slots].join(); })()`);
    await click(button);
    check(`${at}: a click leaves the HTML command button no toggle`, (await state()) === "", await state());
    await click('[data-control="type"][data-value="toggle-off"]');
    await sleep(300);
    check(`${at}: the HTML toggle starts off`, (await state()) === "false,true,false", await state());
    await click(button);
    check(`${at}: a click turns the HTML toggle on`, (await state()) === "true,false,true", await state());
    await js(`document.querySelector('${button}').focus(); true`);
    await press(" ", "Space", 32, " ");
    check(`${at}: Space turns the HTML toggle off`, (await state()) === "false,true,false", await state());
    await press("Enter", "Enter", 13, "\r");
    check(`${at}: Enter turns the HTML toggle on`, (await state()) === "true,false,true", await state());
    await click('[data-control="appearance"][data-value="filled"]');
    await sleep(300);
    check(`${at}: a control change puts the HTML toggle back`, (await state()) === "false,true,false", await state());
    await click('[data-control="disabled"][data-value="on"]');
    await sleep(300);
    await click(button);
    check(`${at}: a disabled HTML toggle ignores a click`, (await state()) === "false,true,false", await state());

    // The canvas. The live button is its first part, 16 px from its top.
    await open("components/icon-buttons.html");
    await ready();
    await click('[data-control="type"][data-value="toggle-off"]');
    await sleep(600);
    const tap = async () => {
      const point = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + 40]; })()`);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: point[0], y: point[1], button: "left", clickCount: 1 });
      await sleep(700);
    };
    const off = await shot("#gpu-canvas");
    await tap();
    const on = await shot("#gpu-canvas");
    check(`${at}: a click turns the canvas toggle on`, on !== off);
    await tap();
    check(`${at}: a second click turns the canvas toggle off`, (await shot("#gpu-canvas")) === off);
    await tap();
    await click('[data-control="theme"][data-value="dark"]');
    await sleep(600);
    await click('[data-control="theme"][data-value="light"]');
    await sleep(600);
    check(`${at}: the canvas keeps the choice over a theme change`, (await shot("#gpu-canvas")) === on);

    await js(`document.querySelector('${button}').focus(); true`);
    let onCanvas = false;
    for (let i = 0; i < 4 && !onCanvas; i += 1) {
      await press("Tab", "Tab", 9);
      onCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
    }
    await sleep(600);
    const focused = await shot("#gpu-canvas");
    await press(" ", "Space", 32, " ");
    await sleep(600);
    const spaced = await shot("#gpu-canvas");
    check(`${at}: Tab reaches the canvas button and Space toggles it`, onCanvas && spaced !== focused);
    await press("Enter", "Enter", 13, "\r");
    await sleep(600);
    check(`${at}: Enter toggles the canvas button back`, (await shot("#gpu-canvas")) === focused);
    await click('[data-control="disabled"][data-value="on"]');
    await sleep(600);
    const disabled = await shot("#gpu-canvas");
    await tap();
    check(`${at}: a disabled canvas button ignores a click`, (await shot("#gpu-canvas")) === disabled);

    // The state cards.
    await open("components/icon-buttons.html");
    await ready();
    check(`${at}: five state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 5);
    check(`${at}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc button')].every((b) => b.tabIndex === -1)`));
    const cards = () => js(`[...document.querySelectorAll('.stc button')].map((b) => [b.getAttribute('aria-pressed'), b.disabled].join()).join(' ')`);
    check(`${at}: the cards show the five states`, (await cards()) === ",false false,false true,false ,true true,true", await cards());
    await click('[data-control="appearance"][data-value="tonal"]');
    await click('[data-control="size"][data-value="medium"]');
    await sleep(300);
    check(`${at}: the cards follow Appearance and Size`, (await js(`document.querySelectorAll('.stc .sm-icon-button--tonal.sm-icon-button--medium').length`)) === 5);
    check(`${at}: no horizontal scroll`, await noScroll());
    check(`${at}: no script error`, errors.length === 0, errors.join("; "));
  }
}

// radio-button: issue 610.
async function radioButtonPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll }) {
  // Radio button page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/radio-button.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`radio button at ${width}: WebGPU preview starts`, await ready());
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-radio-group'); const q = (s) => getComputedStyle(host.querySelector(s)); return [root.outerHTML, q('.sm-radio__circle').borderColor, q('.sm-radio__label').color, q('.sm-radio__row').height, root.getBoundingClientRect().height, getComputedStyle(host).backgroundColor].join(); })()`);
    // The canvas draws 48 dp radio art at every density, so Density keeps it.
    for (const [control, value, canvasChanges] of [
      ["value", "express", true],
      ["value", "none", true],
      ["orientation", "horizontal", true],
      ["option", "on", true],
      // Before Error: the error text replaces the supporting text.
      ["supporting", "on", false],
      ["error", "on", false],
      ["density", "-3", false],
      ["theme", "dark", true],
      ["disabled", "on", true],
    ]) {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(500);
      check(`radio button at ${width}: ${control} ${value} changes the HTML version`, (await view()) !== a);
      check(`radio button at ${width}: ${control} ${value} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      check(`radio button at ${width}: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    check(`radio button at ${width}: the facts follow the controls`, (await js(`document.querySelector('#facts').textContent`)).includes("Ring 20 dp, row 28 dp at density -3."), await js(`document.querySelector('#facts').textContent`));
    check(`radio button at ${width}: no horizontal scroll with all controls on`, await noScroll());

    await open("components/radio-button.html");
    await ready();
    await sleep(500);
    const picked = () => js(`document.querySelector('#html-preview input:checked')?.value ?? 'none'`);
    await click("#html-preview #delivery-express");
    check(`radio button at ${width}: a click checks an HTML radio`, (await picked()) === "express", await picked());
    await click('#html-preview label[for="delivery-pickup"]');
    check(`radio button at ${width}: a click on the label checks it`, (await picked()) === "pickup", await picked());
    await press("ArrowDown", "ArrowDown", 40);
    check(`radio button at ${width}: an arrow key wraps and checks`, (await picked()) === "standard", await picked());
    await press("ArrowUp", "ArrowUp", 38);
    check(`radio button at ${width}: ArrowUp goes back`, (await picked()) === "pickup", await picked());
    await click('[data-control="theme"][data-value="dark"]');
    await sleep(400);
    check(`radio button at ${width}: a control puts the HTML version back to Selected`, (await picked()) === "standard", await picked());
    await click('[data-control="value"][data-value="none"]');
    await sleep(400);
    await js(`document.querySelector('#html-preview input').focus(); true`);
    await press(" ", "Space", 32, " ");
    check(`radio button at ${width}: Space checks an HTML radio of an empty group`, (await picked()) === "standard", await picked());

    await open("components/radio-button.html");
    await ready();
    await sleep(500);
    // The canvas radios are in the accessibility elements of the web host; the
    // first three are the live group.
    const canvas = () => js(`[...document.querySelectorAll('[role="radio"]')].filter((r) => !r.closest('#html-preview, .statesrow')).slice(0, 3).map((r) => r.getAttribute('aria-checked')).join()`);
    check(`radio button at ${width}: the canvas starts with Standard`, (await canvas()) === "true,false,false", await canvas());
    // Those elements have no place, so the mouse goes down the middle of the
    // live group until the wanted radio is checked.
    const clickDown = async (wanted) => {
      const [x, top, height] = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y, r.height]; })()`);
      for (let y = 16; y < Math.min(height, 220); y += 16) {
        for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y: top + y, button: "left", clickCount: 1 });
        await sleep(200);
        if ((await canvas()) === wanted) return true;
      }
      return false;
    };
    const start = await shot("#gpu-canvas");
    check(`radio button at ${width}: a click checks a canvas radio`, await clickDown("false,true,false"), await canvas());
    check(`radio button at ${width}: the canvas draws the new choice`, (await shot("#gpu-canvas")) !== start);
    await click('[data-control="theme"][data-value="dark"]');
    await sleep(600);
    check(`radio button at ${width}: the canvas keeps the choice`, (await canvas()) === "false,true,false", await canvas());
    let onCanvas = false;
    for (let i = 0; i < 5 && !onCanvas; i += 1) {
      await press("Tab", "Tab", 9);
      onCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
    }
    await sleep(600);
    await press("ArrowDown", "ArrowDown", 40);
    await sleep(600);
    check(`radio button at ${width}: Tab reaches the canvas group and an arrow checks the next`, onCanvas && (await canvas()) === "false,false,true", await canvas());
    await click('[data-control="value"][data-value="none"]');
    await sleep(600);
    check(`radio button at ${width}: Selected None clears the canvas choice`, (await canvas()) === "false,false,false", await canvas());
    await click('[data-control="disabled"][data-value="on"]');
    await sleep(600);
    check(`radio button at ${width}: a disabled canvas group ignores clicks`, !(await clickDown("false,true,false")) && (await canvas()) === "false,false,false", await canvas());

    check(`radio button at ${width}: five state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 5);
    check(`radio button at ${width}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc input')].every((i) => i.tabIndex === -1)`));
    const cards = () => js(`[...document.querySelectorAll('.stc')].map((c) => [...c.querySelectorAll('input')].map((i) => Number(i.checked)).join('')).join()`);
    check(`radio button at ${width}: each card keeps its own checked radio`, /^100,000,100,100,(100|000)$/.test(await cards()), await cards());
    check(`radio button at ${width}: the cards have their own IDs`, await js(`(() => { const ids = [...document.querySelectorAll('[id]')].map((e) => e.id); return ids.length === new Set(ids).size; })()`));
    check(`radio button at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }
}

// select: issue 610.
async function selectPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll }) {
  const canvasNodes = (role) => `[...document.querySelectorAll('[role="${role}"]')].filter((n) => !n.closest('#html-preview, .statesrow'))`;
  // Select page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/select.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`select at ${width}: WebGPU preview starts`, await ready());
    // The canvas has no DOM; its accessibility mirror gives the state.
    const field = () => js(`(() => { const e = ${canvasNodes("combobox")}[0]; return e ? [e.textContent, e.getAttribute('aria-expanded')].join('|') : 'none'; })()`);
    const lists = () => js(`${canvasNodes("listbox")}.length`);
    const value = () => js(`document.querySelector('#html-preview select').value`);
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-select'); const q = (s) => getComputedStyle(host.querySelector(s)); return [root.outerHTML, q('.sm-select__face').backgroundColor, root.getBoundingClientRect().height, getComputedStyle(host).backgroundColor].join(); })()`);
    // The Disabled option control shows on the canvas only in the open popup.
    for (const [control, choice, canvasChanges] of [
      ["appearance", "filled", true],
      ["value", "weekly", true],
      ["supporting", "supporting-text", true],
      ["supporting", "error", true],
      ["option", "on", false],
      ["icon", "on", false],
      ["density", "-3", true],
      ["theme", "dark", true],
      ["disabled", "on", true],
    ]) {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await click(`[data-control="${control}"][data-value="${choice}"]`);
      await sleep(500);
      check(`select at ${width}: ${control} ${choice} changes the HTML version`, (await view()) !== a);
      check(`select at ${width}: ${control} ${choice} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      check(`select at ${width}: ${control} ${choice} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    check(`select at ${width}: the facts follow the density`, (await js(`document.querySelector('#facts').textContent`)).includes("density -3"), await js(`document.querySelector('#facts').textContent`));
    check(`select at ${width}: no horizontal scroll with all controls on`, await js(`document.documentElement.scrollWidth <= document.documentElement.clientWidth`));

    // The HTML version: a native select.
    await open("components/select.html");
    await ready();
    await sleep(500);
    check(`select at ${width}: the HTML field starts with no value`, (await value()) === "");
    await click("#html-preview select");
    check(`select at ${width}: a click focuses the HTML select`, await js(`document.activeElement === document.querySelector('#html-preview select')`));
    await press("Escape", "Escape", 27);
    await js(`document.querySelector('#html-preview select').focus(); true`);
    await press("w", "KeyW", 87, "w");
    await sleep(100);
    check(`select at ${width}: typing picks Weekly in the HTML select`, (await value()) === "weekly", await value());
    // The type-ahead of the browser starts again after a pause.
    await sleep(1200);
    await press("m", "KeyM", 77, "m");
    check(`select at ${width}: typing picks Monthly in the HTML select`, (await value()) === "monthly", await value());

    // The canvas version. The live field is the topmost thing that takes input.
    const at = (dy) => js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + ${dy}]; })()`);
    const tap = async (dy) => {
      const [x, y] = await at(dy);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
      await sleep(500);
    };
    check(`select at ${width}: the canvas field starts closed with no value`, (await field()) === "|false" && (await lists()) === 0, await field());
    let top = 0;
    for (let dy = 8; dy < 240 && !top; dy += 12) {
      await tap(dy);
      if ((await lists()) === 1) top = dy;
    }
    check(`select at ${width}: a click opens the canvas popup`, top > 0 && (await field()).endsWith("|true"), await field());
    check(`select at ${width}: the popup has three options`, (await js(`${canvasNodes("option")}.length`)) === 3);
    await press("Escape", "Escape", 27);
    await sleep(500);
    check(`select at ${width}: Escape closes the canvas popup`, (await lists()) === 0);
    // The first hit is at most 12 px below the top of the field, which is 56
    // high. The options are 48 high, after a gap and 8 of padding.
    await tap(top);
    await tap(top + 86 + 2 * 48);
    check(`select at ${width}: a click picks Monthly on the canvas`, (await lists()) === 0 && (await field()) === "Monthly|false", await field());
    for (const [control, choice] of [["appearance", "filled"], ["density", "-3"], ["theme", "dark"]]) {
      await click(`[data-control="${control}"][data-value="${choice}"]`);
      await sleep(500);
      check(`select at ${width}: the canvas keeps the choice after ${control}`, (await field()) === "Monthly|false", await field());
    }
    await click('[data-control="value"][data-value="weekly"]');
    await sleep(500);
    check(`select at ${width}: the Value control sets the canvas field`, (await field()) === "Weekly|false", await field());

    // Keys on the canvas.
    await open("components/select.html");
    await ready();
    await sleep(500);
    await js(`document.querySelector('#html-preview select').focus(); true`);
    let onCanvas = false;
    for (let i = 0; i < 4 && !onCanvas; i += 1) {
      await press("Tab", "Tab", 9);
      onCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
    }
    check(`select at ${width}: Tab reaches the canvas field`, onCanvas);
    await press("ArrowDown", "ArrowDown", 40);
    await sleep(500);
    check(`select at ${width}: ArrowDown opens the canvas popup`, (await lists()) === 1);
    await press("End", "End", 35);
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    check(`select at ${width}: End and Enter pick Monthly on the canvas`, (await lists()) === 0 && (await field()) === "Monthly|false", await field());
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    check(`select at ${width}: Enter opens it again with the focus back on the field`, (await lists()) === 1);
    await press("Escape", "Escape", 27);
    await sleep(500);

    await click('[data-control="disabled"][data-value="on"]');
    await sleep(500);
    await tap(top);
    check(`select at ${width}: a disabled canvas field ignores a click`, (await lists()) === 0);
    check(`select at ${width}: the HTML select is disabled`, await js(`document.querySelector('#html-preview select').disabled`));

    check(`select at ${width}: four state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 4);
    check(`select at ${width}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc select')].every((s) => s.tabIndex === -1)`));
    const cards = () => js(`[...document.querySelectorAll('.stc select')].map((s) => [s.value, s.getAttribute('aria-invalid') !== null, s.disabled].join()).join(' ')`);
    check(`select at ${width}: the cards show the four states`, (await cards()) === ",false,false weekly,false,false ,true,false ,false,true", await cards());
    await click('[data-control="appearance"][data-value="filled"]');
    await sleep(300);
    check(`select at ${width}: the cards follow Appearance`, (await js(`document.querySelectorAll('.stc .sm-select--filled').length`)) === 4);
    check(`select at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }
}

// lists: issue 610.
async function listsPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll }) {
  // List page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/lists.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`lists at ${width}: WebGPU preview starts`, await ready());
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-list'); const row = root.querySelector('.sm-list__item'); return [root.outerHTML, getComputedStyle(root).rowGap, row.getBoundingClientRect().height, getComputedStyle(row).backgroundColor, getComputedStyle(host).backgroundColor].join(); })()`);
    const both = () => js(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n')`);
    const noScroll = () => js(`document.documentElement.scrollWidth <= document.documentElement.clientWidth`);
    // Action and Passive rows look the same on the canvas at rest, so Mode goes
    // to Multi select, which draws checkboxes.
    for (const [control, value] of [
      ["style", "segmented"],
      ["mode", "multi-select"],
      ["lines", "two"],
      ["lines", "three"],
      ["icons", "on"],
      ["disabled", "on"],
      ["density", "-3"],
      ["theme", "dark"],
    ]) {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await both()];
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(600);
      check(`lists at ${width}: ${control} ${value} changes the HTML version`, (await view()) !== a);
      check(`lists at ${width}: ${control} ${value} changes the canvas`, (await shot("#gpu-canvas")) !== c);
      check(`lists at ${width}: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    const facts = () => js(`document.querySelector('#facts').textContent`);
    check(`lists at ${width}: the facts follow the controls`, (await facts()).includes("76 dp"), await facts());
    check(`lists at ${width}: the code of Multi select calls its builder`, (await code()).includes("multi_select_list("));
    check(`lists at ${width}: no horizontal scroll with all controls on`, await noScroll());
    check(`lists at ${width}: four state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 4);
    check(`lists at ${width}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc button, .stc [tabindex]')].every((e) => e.tabIndex === -1)`));
    check(`lists at ${width}: the cards follow Style, Lines and Icons`, await js(`[...document.querySelectorAll('.stc')].every((c) => c.querySelector('.sm-list--segmented') && c.querySelectorAll('.sm-list__item--three-line').length === 3 && c.querySelectorAll('svg').length === 3)`));
    check(`lists at ${width}: a leading icon is 24 px`, await js(`[...document.querySelectorAll('#html-preview .sm-list__leading svg')].every((s) => s.getBoundingClientRect().width === 24 && s.getBoundingClientRect().height === 24)`));

    // The HTML version: rows with an action.
    await open("components/lists.html");
    await ready();
    await click('[data-control="mode"][data-value="action"]');
    await sleep(300);
    check(`lists at ${width}: the whole row is the target of its action`, await js(`(() => { const li = document.querySelector('#html-preview #messages'); li.scrollIntoView({block:'center'}); const r = li.getBoundingClientRect(); return document.elementFromPoint(r.right - 4, r.y + r.height / 2) === li.querySelector('button'); })()`));
    const active = () => js(`document.activeElement.closest('#html-preview .sm-list__item')?.id ?? ''`);
    await js(`document.querySelector('#html-preview #profile button').focus(); true`);
    await press("ArrowDown", "ArrowDown", 40);
    check(`lists at ${width}: an arrow key moves to the next HTML action row`, (await active()) === "messages", await active());

    // The HTML version: selection.
    const selected = () => js(`[...document.querySelectorAll('#html-preview [role="option"][aria-selected="true"]')].map((o) => o.id).join()`);
    await click('[data-control="mode"][data-value="single-select"]');
    await sleep(300);
    check(`lists at ${width}: Single select starts with Profile`, (await selected()) === "profile", await selected());
    await click("#html-preview #messages");
    check(`lists at ${width}: a click selects one HTML row`, (await selected()) === "messages", await selected());
    await press("ArrowDown", "ArrowDown", 40);
    check(`lists at ${width}: an arrow key only moves in the HTML list`, (await selected()) === "messages" && (await active()) === "preferences", await selected());
    await press("Enter", "Enter", 13, "\r");
    check(`lists at ${width}: Enter selects the HTML row`, (await selected()) === "preferences", await selected());
    await press("Home", "Home", 36);
    await press(" ", "Space", 32, " ");
    check(`lists at ${width}: Home and Space select the first HTML row`, (await selected()) === "profile", await selected());
    await click('[data-control="mode"][data-value="multi-select"]');
    await sleep(300);
    await click("#html-preview #preferences");
    check(`lists at ${width}: a click adds an HTML row in Multi select`, (await selected()) === "profile,messages,preferences", await selected());
    await press(" ", "Space", 32, " ");
    check(`lists at ${width}: Space removes it again`, (await selected()) === "profile,messages", await selected());
    await click('[data-control="disabled"][data-value="on"]');
    await sleep(300);
    await click("#html-preview #preferences");
    check(`lists at ${width}: a disabled HTML row ignores a click`, !(await selected()).includes("preferences"), await selected());

    // The canvas: the live list is first, 16 px from the top, rows of 56.
    await open("components/lists.html");
    await ready();
    await click('[data-control="mode"][data-value="single-select"]');
    await sleep(600);
    // The accessibility elements of the web host; the live list comes first.
    const rows = () => js(`[...document.querySelectorAll('[role="option"]')].filter((o) => !o.closest('#html-preview, .statesrow')).map((o) => o.getAttribute('aria-selected')).slice(0, 3).join()`);
    const tap = async (row) => {
      const at = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + 16 + 56 * ${row} + 28]; })()`);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: "left", clickCount: 1 });
      await sleep(600);
    };
    check(`lists at ${width}: the canvas starts with Profile`, (await rows()) === "true,false,false", await rows());
    const first = await shot("#gpu-canvas");
    await tap(1);
    check(`lists at ${width}: a click selects a canvas row`, (await rows()) === "false,true,false" && (await shot("#gpu-canvas")) !== first, await rows());
    await click('[data-control="theme"][data-value="dark"]');
    await sleep(600);
    check(`lists at ${width}: the canvas keeps the choice after a control change`, (await rows()) === "false,true,false", await rows());
    await js(`document.querySelector('[data-control="theme"][data-value="dark"]').focus(); true`);
    let onCanvas = false;
    for (let i = 0; i < 5 && !onCanvas; i += 1) {
      await press("Tab", "Tab", 9);
      onCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
    }
    await sleep(600);
    await press("ArrowDown", "ArrowDown", 40);
    await sleep(500);
    check(`lists at ${width}: an arrow key only moves on the canvas`, onCanvas && (await rows()) === "false,true,false", await rows());
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    check(`lists at ${width}: Enter selects the canvas row`, (await rows()).split(",").filter((s) => s === "true").length === 1 && (await rows()) !== "false,true,false", await rows());
    await click('[data-control="mode"][data-value="multi-select"]');
    await sleep(600);
    check(`lists at ${width}: a change of Mode resets the canvas choice`, (await rows()) === "true,true,false", await rows());
    await tap(2);
    check(`lists at ${width}: a click adds a canvas row in Multi select`, (await rows()) === "true,true,true", await rows());
    await click('[data-control="disabled"][data-value="on"]');
    await click('[data-control="mode"][data-value="single-select"]');
    await sleep(600);
    await tap(2);
    check(`lists at ${width}: a disabled canvas row ignores a click`, (await rows()) === "true,false,false", await rows());
    // A row that the reader turned off stays off, as one turned on stays on.
    await open("components/lists.html");
    await click('[data-control="mode"][data-value="multi-select"]');
    const marks = () => js(`[...document.querySelectorAll('#html-preview [role="option"]')].map((o) => o.getAttribute('aria-selected')).join()`);
    await click('#html-preview [role="option"]');
    await click('[data-control="lines"][data-value="two"]');
    await sleep(300);
    check(`lists at ${width}: a row that the reader deselected stays off after a change`, (await marks()) === "false,true,false", await marks());
    await click('#html-preview [role="option"]');
    await click('[data-control="lines"][data-value="three"]');
    await sleep(300);
    check(`lists at ${width}: a row that the reader selected again stays on`, (await marks()) === "true,true,false", await marks());
    check(`lists at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }
}

// cards: issue 610.
async function cardsPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll }) {
  // Card page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/cards.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`cards at ${width}: WebGPU preview starts`, await ready());
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-card'); const s = getComputedStyle(root); const t = getComputedStyle(root.querySelector('.sm-card__title')); return [root.outerHTML, s.backgroundColor, s.borderTopColor, s.boxShadow, s.paddingTop, s.rowGap, t.color, getComputedStyle(host).backgroundColor].join(); })()`);
    const code = () => js(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n')`);
    // [control, value, HTML changes, canvas changes (null: not checked)]
    for (const [control, value, htmlChanges, canvasChanges] of [
      ["kind", "elevated", true, true],
      ["kind", "filled", true, true],
      ["supporting", "on", true, true],
      // The canvas card ignores density.
      ["density", "-3", true, false],
      ["theme", "dark", true, true],
      // A passive HTML card ignores Disabled.
      ["disabled", "on", false, true],
      ["disabled", "on", false, true],
      ["use", "with-actions", true, true],
      ["use", "link", true, true],
      ["use", "press", true, null],
      // A canvas toggle that is off looks as a passive card.
      ["use", "toggle", true, null],
      ["use", "selected", true, true],
      ["disabled", "on", true, true],
    ]) {
      const step = `cards at ${width}: ${control} ${value}`;
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(500);
      check(`${step} ${htmlChanges ? "changes" : "keeps"} the HTML version`, ((await view()) !== a) === htmlChanges);
      if (canvasChanges !== null) check(`${step} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      check(`${step} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    const facts = () => js(`document.querySelector('#facts').textContent`);
    const high = await js(`document.querySelector('#html-preview .sm-card').getBoundingClientRect().height`);
    check(`cards at ${width}: the facts follow the controls`, (await facts()).includes("corner 12 dp") && (await facts()).includes(`${Math.round(high)} dp high`), `${await facts()} / ${high}`);
    check(`cards at ${width}: four state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 4);
    check(`cards at ${width}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc button')].every((b) => b.tabIndex === -1)`));
    const cards = () => js(`[...document.querySelectorAll('.stc button')].map((b) => [b.getAttribute('aria-pressed'), b.disabled].join()).join(' ')`);
    check(`cards at ${width}: the cards show the four states`, (await cards()) === "false,false true,false ,true true,true", await cards());
    check(`cards at ${width}: the cards follow Kind and Supporting text`, await js(`[...document.querySelectorAll('.stc .sm-card')].every((c) => c.classList.contains('sm-card--filled') && c.querySelector('.sm-card__supporting'))`));
    // The site heading style does not reach a title in a preview.
    check(`cards at ${width}: a state card title has the card type`, (await js(`getComputedStyle(document.querySelector('.stc .sm-card__title')).fontSize`)) === "22px");
    check(`cards at ${width}: no horizontal scroll with all controls on`, await noScroll());

    await open("components/cards.html");
    await ready();
    check(`cards at ${width}: the preview title has the card type`, (await js(`getComputedStyle(document.querySelector('#html-preview .sm-card__title')).fontSize`)) === "22px");
    const pick = async (control, value) => {
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(600);
    };
    // The live card in the accessibility elements of the web host: it comes
    // before the fixed cards, and it has its place on the canvas.
    const liveCard = `[...document.querySelectorAll('[aria-pressed]')].find((e) => !e.closest('#html-preview, .statesrow, [data-control], button[data-control]') && !e.matches('[data-control]'))`;
    const turned = () => js(`${liveCard}?.getAttribute('aria-pressed') ?? 'none'`);
    // The accessibility elements have no place on the canvas, and the card sits
    // higher or lower with the height of the canvas: try down the middle until
    // the card turns. A disabled card gets each of the clicks.
    const tap = async () => {
      const before = await turned();
      for (let y = 48; y <= 144 && (await turned()) === before; y += 32) {
        const at = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + ${y}]; })()`);
        for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: "left", clickCount: 1 });
        await sleep(400);
      }
    };
    const tabToCanvas = async () => {
      let on = false;
      for (let i = 0; i < 6 && !on; i += 1) {
        await press("Tab", "Tab", 9);
        on = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
      }
      await sleep(600);
      return on;
    };
    const focusHtml = () => js(`document.querySelector('#html-preview .sm-card__target, #html-preview button').focus(); true`);
    const focused = (selector) => js(`document.activeElement === document.querySelector(${JSON.stringify(selector)})`);

    await pick("use", "link");
    await click("#html-preview .sm-card");
    check(`cards at ${width}: a click on the HTML link card follows the link`, (await js(`location.hash`)) === "#trip");
    await js(`history.replaceState(null, '', location.pathname); true`);
    await focusHtml();
    await press("Enter", "Enter", 13, "\r");
    check(`cards at ${width}: Enter follows the HTML link`, (await js(`location.hash`)) === "#trip");

    await pick("use", "toggle");
    const pressed = () => js(`document.querySelector('#html-preview button').getAttribute('aria-pressed')`);
    await click("#html-preview button");
    await focusHtml();
    await press(" ", "Space", 32, " ");
    check(`cards at ${width}: the server keeps the state of the HTML toggle`, (await pressed()) === "false" && (await focused("#html-preview button")));
    const off = await shot("#gpu-canvas");
    await tap();
    const on = await shot("#gpu-canvas");
    check(`cards at ${width}: a click turns the canvas card on`, on !== off && (await turned()) === "true", await turned());
    await pick("kind", "filled");
    await pick("kind", "outlined");
    check(`cards at ${width}: the canvas keeps the choice`, (await turned()) === "true", await turned());
    await focusHtml();
    const reached = await tabToCanvas();
    const before = await shot("#gpu-canvas");
    await press(" ", "Space", 32, " ");
    await sleep(600);
    check(`cards at ${width}: Tab reaches the canvas card and Space toggles it`, reached && (await shot("#gpu-canvas")) !== before);
    const again = await shot("#gpu-canvas");
    await press("Enter", "Enter", 13, "\r");
    await sleep(600);
    check(`cards at ${width}: Enter toggles the canvas card`, (await shot("#gpu-canvas")) !== again);

    await pick("disabled", "on");
    check(`cards at ${width}: the HTML toggle is disabled`, await js(`document.querySelector('#html-preview button').disabled`));
    const still = await shot("#gpu-canvas");
    await tap();
    check(`cards at ${width}: a disabled canvas card ignores a click`, (await shot("#gpu-canvas")) === still);
    check(`cards at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }
}

// progress-indicators: issue 610.
async function progressPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll }) {
  // Progress indicator page: both versions follow the controls, take no input,
  // and animate only without reduced motion.
  for (const width of [1280, 390]) {
    await size(width);
    const motion = (value) => send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "light" }, { name: "prefers-reduced-motion", value }] });
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-progress'); const r = root.getBoundingClientRect(); return [root.outerHTML, Math.round(r.width), Math.round(r.height), getComputedStyle(host).backgroundColor].join(); })()`);
    const box = () => js(`(() => { const r = document.querySelector('#html-preview .sm-progress').getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; })()`);
    const facts = () => js(`document.querySelector('#facts').textContent`);
    const choose = async (control, value) => {
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(500);
    };

    // Still frames, so that a changed picture means a changed control.
    await motion("reduce");
    await open("components/progress-indicators.html");
    errors.length = 0;
    check(`progress at ${width}: WebGPU preview starts`, await ready());
    await sleep(500);
    for (const [control, value, canvasChanges] of [
      ["type", "circular", true],
      ["shape", "wavy", true],
      ["progress", "25%", true],
      ["progress", "100%", true],
      ["progress", "indeterminate", true],
      ["density", "-3", false],
      ["theme", "dark", true],
    ]) {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await choose(control, value);
      check(`progress at ${width}: ${control} ${value} changes the HTML version`, (await view()) !== a);
      check(`progress at ${width}: ${control} ${value} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      check(`progress at ${width}: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    check(`progress at ${width}: no horizontal scroll after the controls`, await noScroll());

    await open("components/progress-indicators.html");
    await ready();
    await sleep(500);
    check(`progress at ${width}: the facts start at 4 dp`, (await facts()).includes("4 dp"), await facts());
    await choose("shape", "wavy");
    check(`progress at ${width}: the facts follow Wavy`, (await facts()).includes("10 dp") && (await box())[1] === 10, `${await facts()} / ${await box()}`);
    await choose("type", "circular");
    check(`progress at ${width}: the facts follow Circular`, (await facts()).includes("48 dp") && (await box()).join() === "48,48", `${await facts()} / ${await box()}`);
    await choose("density", "-3");
    check(`progress at ${width}: the circular HTML indicator is 32 dp at density -3`, (await box()).join() === "32,32", `${await box()}`);

    // Real mouse and keys: neither version takes input.
    await open("components/progress-indicators.html");
    await ready();
    await sleep(500);
    check(`progress at ${width}: the HTML indicator is not focusable`, await js(`(() => { const root = document.querySelector('#html-preview .sm-progress'); return root.tabIndex === -1 && !root.querySelector('a,button,input,select,textarea,[tabindex]'); })()`));
    const value = () => js(`document.querySelector('#html-preview .sm-progress').getAttribute('aria-valuenow')`);
    const still = await shot("#gpu-canvas");
    await click("#html-preview .sm-progress");
    check(`progress at ${width}: a click leaves the HTML indicator`, (await value()) === "65" && (await js(`!document.querySelector('#html-preview').contains(document.activeElement)`)));
    await click("#gpu-canvas");
    for (const [key, code_, keyCode, text] of [[" ", "Space", 32, " "], ["ArrowRight", "ArrowRight", 39], ["Enter", "Enter", 13, "\r"]]) await press(key, code_, keyCode, text);
    await sleep(500);
    await js(`document.activeElement.blur(); true`);
    check(`progress at ${width}: a click and keys leave the canvas`, (await shot("#gpu-canvas")) === still);

    // State cards.
    const cards = () => js(`[...document.querySelectorAll('.stc .sm-progress')].map((e) => e.getAttribute('aria-valuenow') ?? '-').join()`);
    check(`progress at ${width}: three state cards`, (await cards()) === "-,65,100", await cards());
    await choose("type", "circular");
    await choose("shape", "wavy");
    check(`progress at ${width}: the cards follow Type and Shape`, (await js(`document.querySelectorAll('.stc .sm-progress--circular.sm-progress--wavy').length`)) === 3);
    await choose("progress", "25%");
    check(`progress at ${width}: the cards keep their values`, (await cards()) === "-,65,100", await cards());

    // Motion, and the reduced motion preference.
    const animations = () => js(`document.querySelector('#html-preview .sm-progress').getAnimations({ subtree: true }).length`);
    for (const preference of ["no-preference", "reduce"]) {
      const moves = preference === "no-preference";
      await motion(preference);
      await open("components/progress-indicators.html");
      await ready();
      await choose("progress", "indeterminate");
      check(`progress at ${width}: the HTML indicator ${moves ? "animates" : "is still"} with ${preference}`, ((await animations()) > 0) === moves, `${await animations()}`);
      const first = await shot("#gpu-canvas");
      await sleep(300);
      check(`progress at ${width}: the canvas ${moves ? "draws new frames" : "is still"} with ${preference}`, ((await shot("#gpu-canvas")) !== first) === moves);
    }
    check(`progress at ${width}: no script error`, errors.length === 0, errors.join("; "));
    await size(width);
  }
}

async function main() {
  cdp = await launch({ name: "surface-docs-probe", args: (process.env.CHROME_ARGS || "--enable-unsafe-webgpu").split(" ") });
  const { send, call, evaluate } = cdp;
  const errors = [];
  cdp.on("Runtime.exceptionThrown", ({ exceptionDetails: e }) => errors.push(e.exception?.description || e.text));
  cdp.on("Runtime.consoleAPICalled", ({ type, args }) => {
    if (type === "error") errors.push(args.map((a) => a.value ?? a.description).join(" "));
  });
  // The error names the question too. `reason` is for `orNavigated`.
  const js = (expression) =>
    evaluate(expression).catch((error) => {
      throw Object.assign(new Error(`${expression}: ${error.message}`), { reason: error.reason });
    });
  await send("Page.enable");
  await send("Runtime.enable");
  const size = async (width, height = 900, scheme = "light") => {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
    await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: scheme }] });
  };
  const open = async (path) => {
    await send("Page.navigate", { url: "about:blank" });
    await sleep(50);
    const blank = await cdp.documentId();
    await send("Page.navigate", { url: base + path });
    for (let i = 0; i < 100; i += 1) {
      await sleep(50);
      if (await cdp.orNavigated(blank, () => js(`location.href !== 'about:blank' && document.readyState === 'complete'`))) break;
    }
    await sleep(150);
  };
  const until = async (expression, ms = 30000) => {
    for (let waited = 0; waited < ms; waited += 100) {
      if (await js(expression)) return true;
      await sleep(100);
    }
    return false;
  };
  const click = async (selector) => {
    const [x, y] = await js(
      `(() => { const e = document.querySelector(${JSON.stringify(selector)}); e.scrollIntoView({block:'center'}); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`
    );
    for (const type of ["mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
    }
    await sleep(60);
  };
  const press = async (key, code, keyCode, text) => {
    await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", key, code, windowsVirtualKeyCode: keyCode, text });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: keyCode });
    await sleep(40);
  };
  const shot = async (selector) => {
    const clip = await js(
      `(() => { const e = document.querySelector(${JSON.stringify(selector)}); e.scrollIntoView({block:'center'}); const r = e.getBoundingClientRect(); return {x: r.x + scrollX, y: r.y + scrollY, width: r.width, height: r.height, scale: 1}; })()`
    );
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 1, y: 1 });
    await sleep(700);
    return (await call("Page.captureScreenshot", { format: "png", clip })).data;
  };
  const noScroll = () => js(`document.documentElement.scrollWidth <= document.documentElement.clientWidth`);

  // Text on the canvas (issue 490): a build without a usable font draws every
  // component without its text, and no other check fails. `ink` gives the width
  // and height of what is drawn on the plain background of a part of the canvas.
  // The part is given from the middle of the canvas, or from its left edge.
  const ink = async (selector, { left, middle, top, width, height }) => {
    const data = await shot(selector);
    return js(`(async () => {
      const image = await createImageBitmap(await (await fetch('data:image/png;base64,${data}')).blob());
      const canvas = new OffscreenCanvas(${width}, ${height});
      const context = canvas.getContext('2d');
      const x = ${middle === undefined} ? ${left ?? 0} : Math.round(image.width / 2 + ${middle ?? 0} - ${width} / 2);
      context.drawImage(image, -x, -${top});
      const { data } = context.getImageData(0, 0, ${width}, ${height});
      const at = (i) => [data[4 * i], data[4 * i + 1], data[4 * i + 2]];
      const counts = new Map();
      for (let i = 0; i < ${width * height}; i += 1) counts.set(at(i).join(), (counts.get(at(i).join()) ?? 0) + 1);
      const plain = [...counts].sort((a, b) => b[1] - a[1])[0][0].split(',').map(Number);
      const drawn = [];
      for (let i = 0; i < ${width * height}; i += 1) if (at(i).some((c, k) => Math.abs(c - plain[k]) > 48)) drawn.push([i % ${width}, Math.floor(i / ${width})]);
      if (!drawn.length) return [0, 0];
      const span = (k) => Math.max(...drawn.map((p) => p[k])) - Math.min(...drawn.map((p) => p[k])) + 1;
      return [span(0), span(1)];
    })()`);
  };
  const drawsText = async (name, selector, part, [width, height]) => {
    const [w, h] = await ink(selector, part);
    check(`text: ${name}`, Math.abs(w - width) <= 3 && Math.abs(h - height) <= 2, `drawn ${w} x ${h}, expected ${width} x ${height}`);
  };
  const started = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
  await size(1280);
  await open("index.html");
  await started();
  await drawsText("home: Tonal", "[data-gpu] canvas", { middle: -10, top: 36, width: 50, height: 24 }, TEXT.home);
  await open("components/buttons.html");
  await started();
  // "Save" in the top button, 16 px from the top of the canvas, which keeps
  // 48 px for a lower button. The largest one sits a little higher.
  for (const [value, high, box] of [["extra-small", 48, TEXT.small], ["small", 48, TEXT.small], ["medium", 56, TEXT.medium], ["large", 96, TEXT.large], ["extra-large", 136, TEXT.extraLarge]]) {
    await click(`[data-control="size"][data-value="${value}"]`);
    for (const variant of ["filled", "elevated", "tonal", "outlined", "text"]) {
      await click(`[data-control="variant"][data-value="${variant}"]`);
      const [width, height] = [box[0] + 8, box[1] + (value === "extra-large" ? 20 : 6)];
      await drawsText(`button: ${value} ${variant}`, "#gpu-canvas", { middle: 0, top: 16 + high / 2 - Math.round(height / 2), width, height }, box);
    }
  }
  for (const [family, what, part] of [
    ["checkbox", "the label", { middle: 26, top: 28, width: 120, height: 24 }],
    ["switch", "the label", { middle: -37, top: 28, width: 50, height: 24 }],
    ["tabs", "the panel text", { middle: -16, top: 88, width: 310, height: 26 }],
    ["text-fields", "the label", { middle: -100, top: 33, width: 60, height: 24 }],
    ["dialogs", "the trigger", { middle: 0, top: 198, width: 88, height: 24 }],
    ["menus", "the trigger", { left: 28, top: 208, width: 60, height: 24 }],
  ]) {
    await open(`components/${family}.html`);
    await started();
    await drawsText(`${family}: ${what}`, "#gpu-canvas", part, TEXT[family]);
  }
  // Both open inside the canvas.
  await open("components/dialogs.html");
  await started();
  await click("#gpu-canvas");
  await sleep(600);
  await drawsText("dialogs: the headline of the open dialog", "#gpu-canvas", { middle: -64, top: 144, width: 160, height: 34 }, TEXT.headline);
  // Typed letters that need the fallback font. An empty box is wider.
  await open("components/text-fields.html");
  await started();
  const field = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + 45]; })()`);
  for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: field[0], y: field[1], button: "left", clickCount: 1 });
  await sleep(400);
  await send("Input.insertText", { text: "Łódź Việt Привет" });
  await js(`document.activeElement.blur(); true`); // no caret
  await sleep(600);
  await drawsText("text-fields: typed letters", "#gpu-canvas", { middle: -40, top: 33, width: 180, height: 26 }, TEXT.typed);
  if (process.env.ONLY === "text") {
    console.log("ONLY=text: the other checks did not run");
    return;
  }

  // Every page, both widths.
  const paths = ["index.html", "components/index.html", "components/buttons.html", "components/checkbox.html", "components/dialogs.html", "components/menus.html", "components/switch.html", "components/tabs.html", "components/text-fields.html", "components/icon-buttons.html", "components/radio-button.html", "components/select.html", "components/lists.html", "components/cards.html", "components/progress-indicators.html", "components/sliders.html"];
  for (const width of [1280, 390]) {
    for (const path of paths) {
      await size(width);
      errors.length = 0;
      await open(path);
      if (path.endsWith("buttons.html") || path.endsWith("checkbox.html") || path.endsWith("switch.html") || path.endsWith("tabs.html") || path.endsWith("text-fields.html") || path.endsWith("menus.html") || path.endsWith("dialogs.html") || path.endsWith("icon-buttons.html") || path.endsWith("radio-button.html") || path.endsWith("select.html") || path.endsWith("lists.html") || path.endsWith("cards.html") || path.endsWith("progress-indicators.html") || path === "index.html") await until(`document.querySelector('[data-gpu]').dataset.gpu !== 'loading'`);
      check(`${path} at ${width}: no horizontal scroll`, await noScroll(), await js(`document.documentElement.scrollWidth + ' px: ' + [...document.querySelectorAll('body *')].filter((e) => e.getBoundingClientRect().right > innerWidth + 1 && e.parentElement.getBoundingClientRect().right <= innerWidth + 1).slice(0, 6).map((e) => e.tagName + '.' + e.className + ' ' + Math.round(e.getBoundingClientRect().width)).join(', ')`));
      // The state cards are pictures: out of the Tab order from the start on.
      const stops = await js(`[...document.querySelectorAll('.stc :is(button, input, a, select, textarea, [tabindex])')].filter((e) => e.tabIndex !== -1).length`);
      check(`${path} at ${width}: no state card takes the Tab key on load`, stops === 0, `${stops}`);
      check(`${path} at ${width}: no script error`, errors.length === 0, errors.join("; "));
    }
  }

  // Home.
  await size(1280);
  await open("index.html");
  check("home: the canvas preview starts", await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`));
  await click("#copy-toml");
  check("home: copy says Copied", await until(`document.querySelector('#copy-toml').textContent.includes('Copied')`, 2000));

  // Overview.
  await open("components/index.html");
  const visible = () => js(`[...document.querySelectorAll('li.fam')].filter((e) => e.offsetParent).length`);
  check("overview: 40 families at first", (await visible()) === 40);
  await click("#q");
  await send("Input.insertText", { text: "tabs" });
  check("overview: search", (await visible()) === 1, `${await visible()}`);
  check("overview: count text", (await js(`document.querySelector('#shown').textContent`)) === "Showing 1 of 40 families.");
  check("overview: empty groups are hidden", (await js(`[...document.querySelectorAll('.grp-sec')].filter((e) => e.offsetParent).length`)) === 1);
  await send("Input.insertText", { text: "zzz" });
  check("overview: empty state", (await visible()) === 0 && (await js(`!!document.querySelector('#no-match').offsetParent`)));
  await js(`const q = document.querySelector('#q'); q.value = ''; q.dispatchEvent(new Event('input', {bubbles: true})); true`);
  check("overview: empty state goes away", (await visible()) === 40 && (await js(`!document.querySelector('#no-match').offsetParent`)));
  await js(`document.querySelector('[data-filter="declared"]').focus(); true`);
  await press(" ", "Space", 32, " ");
  const declared = await visible();
  check(
    "overview: keyboard filter",
    declared > 0 && declared < 40 && String(declared) === (await js(`document.querySelector('[data-filter="declared"] .cnt').textContent`)),
    `${declared}`
  );

  // Button page: each control changes both versions.
  await open("components/buttons.html");
  check("button: WebGPU preview starts", await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`));
  const html = () => js(`(() => { const host = document.querySelector('#html-preview'); const b = host.querySelector('button'); const s = getComputedStyle(b); return [b.outerHTML, s.backgroundColor, s.height, s.borderRadius, getComputedStyle(host).backgroundColor].join(); })()`);
  const code = () => js(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n')`);
  for (const [control, value, codeChanges] of [
    ["variant", "outlined", true],
    ["size", "large", true],
    ["shape", "square", true],
    ["density", "-3", true],
    ["theme", "dark", true],
    ["disabled", "on", true],
  ]) {
    const [a, c, t] = [await html(), await shot("#gpu-canvas"), await code()];
    await click(`[data-control="${control}"][data-value="${value}"]`);
    await sleep(300);
    check(`button: ${control} changes the HTML version`, (await html()) !== a);
    check(`button: ${control} changes the canvas`, (await shot("#gpu-canvas")) !== c);
    if (codeChanges) check(`button: ${control} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    check(`button: ${control} is marked`, (await js(`document.querySelector('[data-control="${control}"][data-value="${value}"]').getAttribute('aria-pressed')`)) === "true");
  }
  check("button: the current size row is marked", (await js(`document.querySelector('table[data-sizes] tr.cur').textContent`)).startsWith("Large (current)"));
  await click(`[data-control="size"][data-value="extra-small"]`);
  check(
    "button: HTML height at Extra small, density -3, is 30",
    (await js(`document.querySelector('#html-preview button').getBoundingClientRect().height`)) === 30,
    `${await js(`document.querySelector('#html-preview button').getBoundingClientRect().height`)}`
  );
  await click("#copy-html");
  check("button: copy says Copied", await until(`document.querySelector('#copy-html').textContent.includes('Copied')`, 2000));

  // States: five HTML pictures that follow the controls.
  await size(1280);
  await open("components/buttons.html");
  await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
  const cards = () => js(`[...document.querySelectorAll('.stc button')].map((b) => { const s = getComputedStyle(b); return [b.className, s.backgroundColor, s.height, s.borderRadius, s.outlineStyle, getComputedStyle(b, '::before').opacity, b.disabled].join(); })`);
  const atRest = await cards();
  check("states: five cards", atRest.length === 5, `${atRest.length}`);
  const layer = () => js(`[...document.querySelectorAll('.stc button')].map((b) => getComputedStyle(b, '::before').opacity).join()`);
  check("states: the state layers are 0, 8, 10, 10 and 0%", (await layer()) === "0,0.08,0.1,0.1,0", await layer());
  check("states: the Focus card has its ring", (await js(`(() => { const b = document.querySelector('.stc[data-state="focus"] button'); return !!b && getComputedStyle(b).outlineStyle === 'solid'; })()`)));
  for (const [control, value] of [["variant", "tonal"], ["size", "large"], ["shape", "square"], ["density", "-3"], ["theme", "dark"]]) {
    const before = await cards();
    const stage = await js(`getComputedStyle(document.querySelector('.statesrow') || document.body).backgroundColor`);
    await click(`[data-control="${control}"][data-value="${value}"]`);
    await sleep(400);
    const after = await cards();
    const moved = control === "theme" ? stage !== (await js(`getComputedStyle(document.querySelector('.statesrow') || document.body).backgroundColor`)) : true;
    check(`states: the cards follow ${control}`, moved && after.length === 5 && after.every((card, i) => card !== before[i]), after.join(" | "));
  }
  const before = await cards();
  await click(`[data-control="disabled"][data-value="on"]`);
  await sleep(400);
  check("states: the cards ignore Disabled", (await cards()).join() === before.join());

  // The canvas: keyboard reaches the live button, and Tab can leave it.
  await open("components/buttons.html");
  await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
  await sleep(500);
  const resting = await shot("#gpu-canvas");
  await js(`document.querySelector('[data-control="theme"][data-value="dark"]').focus(); true`);
  let inCanvas = false;
  for (let i = 0; i < 5 && !inCanvas; i += 1) {
    await press("Tab", "Tab", 9);
    inCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
  }
  await sleep(500);
  check("keyboard: Tab reaches the canvas button", inCanvas && (await shot("#gpu-canvas")) !== resting);
  let left = false;
  const seen = [];
  for (let i = 0; i < 6 && !left; i += 1) {
    await press("Tab", "Tab", 9);
    const where = await js(`(() => { const a = document.activeElement; return { id: a.id || a.tagName, out: !document.querySelector('#gpu-pane').contains(a), card: !!a.closest('.stc') }; })()`);
    seen.push(where.id);
    left = where.out;
    if (where.card) break;
  }
  check("keyboard: Tab leaves the canvas and skips the state cards", left && seen.at(-1) === "copy-html", seen.join(" > "));

  // Extra large at 390: the canvas grows and nothing scrolls sideways.
  await size(390);
  await open("components/buttons.html");
  await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
  const tall = () => js(`document.querySelector('#gpu-canvas').getBoundingClientRect().height`);
  const small = await tall();
  await click(`[data-control="size"][data-value="extra-large"]`);
  await sleep(700);
  check("390, Extra large: no horizontal scroll", await noScroll(), `${await js(`document.documentElement.scrollWidth`)}`);
  check("390, Extra large: the canvas grows", (await tall()) > small + 200, `${small} to ${await tall()}`);
  check("390, Extra large: the canvas is drawn at its size", await until(`(() => { const c = document.querySelector('#gpu-canvas'); return Math.abs(c.height - c.getBoundingClientRect().height * devicePixelRatio) <= 1; })()`, 3000));
  if (process.env.SHOTS) {
    mkdirSync(process.env.SHOTS, { recursive: true });
    await size(390, 2600); // tall enough for each element to fit
    await sleep(500);
    writeFileSync(join(process.env.SHOTS, "button-390-extra-large.png"), Buffer.from(await shot(".card.pg"), "base64"));
    writeFileSync(join(process.env.SHOTS, "states-390-extra-large.png"), Buffer.from(await shot(".statesrow"), "base64"));
  }

  // Keyboard: reach a control with Tab and use it with Space.
  await open("components/buttons.html");
  await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
  let reached = false;
  for (let i = 0; i < 40 && !reached; i += 1) {
    await press("Tab", "Tab", 9);
    reached = await js(`document.activeElement?.dataset?.value === 'tonal'`);
  }
  await press(" ", "Space", 32, " ");
  check("keyboard: Tab reaches a control and Space sets it", reached && (await js(`document.querySelector('#html-preview button').classList.contains('sm-button--tonal')`)));

  // Checkbox: real mouse and Tab input on both versions.
  await size(1280);
  await open("components/checkbox.html");
  errors.length = 0;
  check("checkbox: WebGPU preview starts", await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`));
  const box = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-checkbox'); const s = getComputedStyle(host.querySelector('.sm-checkbox__box')); return [root.outerHTML, s.backgroundColor, s.borderColor, root.getBoundingClientRect().height, getComputedStyle(host).backgroundColor].join(); })()`);
  for (const [control, value, canvasChanges] of [
    ["value", "checked", true],
    ["value", "mixed", true],
    // Before Error: the error text replaces the supporting text.
    ["supporting", "on", false],
    ["error", "on", true],
    ["density", "-3", false],
    ["theme", "dark", true],
    ["disabled", "on", true],
  ]) {
    const [a, c, t] = [await box(), await shot("#gpu-canvas"), await code()];
    await click(`[data-control="${control}"][data-value="${value}"]`);
    await sleep(400);
    check(`checkbox: ${control} ${value} changes the HTML version`, (await box()) !== a);
    check(`checkbox: ${control} ${value} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
    check(`checkbox: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
  }
  check("checkbox: the facts follow the density", (await js(`document.querySelector('#facts').textContent`)).includes("row 28 dp at density -3"));

  await open("components/checkbox.html");
  await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
  const checked = () => js(`document.querySelector('#html-preview input').checked`);
  await click("#html-preview input");
  check("checkbox: a click checks the HTML checkbox", await checked());
  await js(`document.querySelector('#html-preview input').focus(); true`);
  await press(" ", "Space", 32, " ");
  check("checkbox: Space unchecks the HTML checkbox", !(await checked()));
  await sleep(500);
  const before2 = await shot("#gpu-canvas");
  // The live checkbox is the first thing in the canvas, 16 px from its top.
  const at = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + 40]; })()`);
  for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: "left", clickCount: 1 });
  await sleep(600);
  const clicked = await shot("#gpu-canvas");
  check("checkbox: a click checks the canvas checkbox", clicked !== before2);
  await js(`document.querySelector('#html-preview input').focus(); true`);
  let onCanvas = false;
  for (let i = 0; i < 4 && !onCanvas; i += 1) {
    await press("Tab", "Tab", 9);
    onCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
  }
  await sleep(600);
  const focused = await shot("#gpu-canvas");
  await press(" ", "Space", 32, " ");
  await sleep(600);
  check("checkbox: Tab reaches the canvas checkbox and Space toggles it", onCanvas && (await shot("#gpu-canvas")) !== focused);
  check("checkbox: five state cards", (await js(`document.querySelectorAll('.stc').length`)) === 5);
  check("checkbox: the state cards are out of the Tab order", await js(`[...document.querySelectorAll('.stc input')].every((i) => i.tabIndex === -1)`));
  // The error text keeps the color of the component.
  const colors = () => js(`(() => { const p = document.querySelector('.stc[data-state="error"] .sm-checkbox__support'); const probe = document.createElement('span'); probe.style.color = 'var(--md-sys-color-error)'; p.parentElement.append(probe); const all = [getComputedStyle(p).color, getComputedStyle(probe).color]; probe.remove(); return all; })()`);
  let [own, wanted] = await colors();
  check("checkbox: the error text of a card is the error color", own === wanted, `${own} ${wanted}`);
  await click(`[data-control="error"][data-value="on"]`);
  await sleep(300);
  [own, wanted] = await js(`(() => { const p = document.querySelector('#html-preview .sm-checkbox__support'); const probe = document.createElement('span'); probe.style.color = 'var(--md-sys-color-error)'; p.parentElement.append(probe); const all = [getComputedStyle(p).color, getComputedStyle(probe).color]; probe.remove(); return all; })()`);
  check("checkbox: the error text of the preview is the error color", own === wanted, `${own} ${wanted}`);
  check("checkbox: no script error", errors.length === 0, errors.join("; "));

  // Switch page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/switch.html");
    errors.length = 0;
    check(`switch at ${width}: WebGPU preview starts`, await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`));
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-switch'); const q = (s) => getComputedStyle(host.querySelector(s)); return [root.outerHTML, q('.sm-switch__track').backgroundColor, q('.sm-switch__thumb').width, root.getBoundingClientRect().height, getComputedStyle(host).backgroundColor].join(); })()`);
    for (const [control, value, canvasChanges] of [
      ["value", "on", true],
      ["icons", "on", true],
      ["supporting", "on", false],
      ["density", "-3", true],
      ["theme", "dark", true],
      ["disabled", "on", true],
    ]) {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(500);
      check(`switch at ${width}: ${control} ${value} changes the HTML version`, (await view()) !== a);
      check(`switch at ${width}: ${control} ${value} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      check(`switch at ${width}: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    check(`switch at ${width}: the facts follow the controls`, (await js(`document.querySelector('#facts').textContent`)).includes("thumb 24 dp, row 32 dp at density -3"), await js(`document.querySelector('#facts').textContent`));

    await open("components/switch.html");
    await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    const checked = () => js(`document.querySelector('#html-preview input').checked`);
    await click("#html-preview input");
    check(`switch at ${width}: a click turns the HTML switch on`, await checked());
    await click("#html-preview label");
    check(`switch at ${width}: a click on the label turns it off`, !(await checked()));
    await js(`document.querySelector('#html-preview input').focus(); true`);
    await press(" ", "Space", 32, " ");
    check(`switch at ${width}: Space turns the HTML switch on`, await checked());
    await sleep(500);
    const off = await shot("#gpu-canvas");
    // The live switch is the first thing in the canvas, 16 px from its top.
    const tap = async () => {
      const at = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + 40]; })()`);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: "left", clickCount: 1 });
      await sleep(600);
    };
    await tap();
    const on = await shot("#gpu-canvas");
    check(`switch at ${width}: a click turns the canvas switch on`, on !== off);
    await js(`document.querySelector('#html-preview input').focus(); true`);
    let onCanvas = false;
    for (let i = 0; i < 4 && !onCanvas; i += 1) {
      await press("Tab", "Tab", 9);
      onCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
    }
    await sleep(600);
    const focused = await shot("#gpu-canvas");
    await press(" ", "Space", 32, " ");
    await sleep(600);
    check(`switch at ${width}: Tab reaches the canvas switch and Space toggles it`, onCanvas && (await shot("#gpu-canvas")) !== focused);
    await click('[data-control="disabled"][data-value="on"]');
    await sleep(600);
    const disabled = await shot("#gpu-canvas");
    await tap();
    check(`switch at ${width}: a disabled canvas switch ignores a click`, (await shot("#gpu-canvas")) === disabled);

    check(`switch at ${width}: four state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 4);
    check(`switch at ${width}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc input')].every((i) => i.tabIndex === -1)`));
    const cards = () => js(`[...document.querySelectorAll('.stc input')].map((i) => [i.checked, i.disabled].join()).join(' ')`);
    check(`switch at ${width}: the cards show the four states`, (await cards()) === "false,false true,false false,true true,true", await cards());
    await click('[data-control="icons"][data-value="on"]');
    await sleep(300);
    check(`switch at ${width}: the cards follow Icons`, (await js(`document.querySelectorAll('.stc .sm-switch--with-icons').length`)) === 4);
    check(`switch at ${width}: no horizontal scroll with all controls on`, await noScroll());
    check(`switch at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }

  // Tabs page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/tabs.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`tabs at ${width}: WebGPU preview starts`, await ready());
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-tabs'); const q = (s) => getComputedStyle(host.querySelector(s)); return [root.outerHTML, q('.sm-tabs__indicator').height, q('[role="tab"]').height, q('[role="tab"]').color, getComputedStyle(host).backgroundColor].join(); })()`);
    for (const [control, value, html, canvasChanges] of [
      // Density first: a label that wraps keeps its bar high.
      ["density", "-3", true, true],
      ["appearance", "secondary", true, true],
      ["icons", "on", true, true],
      ["disabled", "on", true, true],
      ["badge", "on", true, false],
      ["activation", "automatic", false, false],
      ["theme", "dark", true, true],
    ]) {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(600);
      check(`tabs at ${width}: ${control} ${value} ${html ? "changes" : "keeps"} the HTML version`, ((await view()) !== a) === html);
      check(`tabs at ${width}: ${control} ${value} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      check(`tabs at ${width}: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    check(`tabs at ${width}: the facts follow the controls`, (await js(`document.querySelector('#facts').textContent`)).includes("Tabs 36 dp high at density -3 in the HTML version."), await js(`document.querySelector('#facts').textContent`));
    check(`tabs at ${width}: no horizontal scroll with all controls on`, await noScroll());

    await open("components/tabs.html");
    await ready();
    await sleep(500);
    const selected = () => js(`[...document.querySelectorAll('#html-preview [role="tab"][aria-selected="true"]')].map((t) => t.id).join()`);
    const panel = () => js(`[...document.querySelectorAll('#html-preview [role="tabpanel"]')].filter((p) => !p.hidden).map((p) => p.textContent).join()`);
    await click("#html-preview #settings-tab-billing");
    check(`tabs at ${width}: a click selects an HTML tab and shows its panel`, (await selected()) === "settings-tab-billing" && (await panel()) === "Invoices and payment method.", await panel());
    await press("ArrowRight", "ArrowRight", 39);
    check(`tabs at ${width}: an arrow key selects the next HTML tab`, (await selected()) === "settings-tab-team", await selected());
    await click('[data-control="theme"][data-value="dark"]');
    await sleep(200);
    check(`tabs at ${width}: a control change keeps the selected tab`, (await selected()) === "settings-tab-team", await selected());
    await click('[data-control="disabled"][data-value="on"]');
    await sleep(200);
    check(`tabs at ${width}: the first tab, when the selected one is off`, (await selected()) === "settings-tab-general", await selected());

    await open("components/tabs.html");
    await ready();
    await sleep(600);
    // The live tabs are first in the canvas, 16 px from its top, in three equal cells.
    const tap = async (cell) => {
      const at = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + 16 + (r.width - 32) * ${2 * cell + 1} / 6, r.y + 40]; })()`);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: "left", clickCount: 1 });
      await sleep(700);
    };
    const first = await shot("#gpu-canvas");
    await tap(1);
    const second = await shot("#gpu-canvas");
    check(`tabs at ${width}: a click selects a canvas tab`, second !== first);
    await tap(0);
    await tap(1);
    check(`tabs at ${width}: the canvas draws the same tab the same way`, (await shot("#gpu-canvas")) === second);
    for (const automatic of [false, true]) {
      await open("components/tabs.html");
      await ready();
      if (automatic) await click('[data-control="activation"][data-value="automatic"]');
      await js(`document.querySelector('[data-control="theme"][data-value="dark"]').focus(); true`);
      let onCanvas = false;
      for (let i = 0; i < 5 && !onCanvas; i += 1) {
        await press("Tab", "Tab", 9);
        onCanvas = await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`);
      }
      await sleep(700);
      // The canvas tabs are in the accessibility elements of the web host.
      const panelShot = () => js(`[...document.querySelectorAll('[role="tab"]')].filter((t) => !t.closest('#html-preview, .statesrow')).map((t) => t.getAttribute('aria-selected')).slice(0, 3).join()`);
      await press("ArrowRight", "ArrowRight", 39);
      await sleep(500);
      check(`tabs at ${width}: ${automatic ? "Automatic" : "Manual"}: an arrow key ${automatic ? "selects" : "only moves"}`, onCanvas && (await panelShot()) === (automatic ? "false,true,false" : "true,false,false"), await panelShot());
      await press("Enter", "Enter", 13, "\r");
      await sleep(500);
      check(`tabs at ${width}: ${automatic ? "Automatic" : "Manual"}: the tab is selected after Enter`, (await panelShot()) === "false,true,false", await panelShot());
    }

    check(`tabs at ${width}: two state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 2);
    check(`tabs at ${width}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc button, .stc [role="tabpanel"]')].every((i) => i.tabIndex === -1)`));
    check(`tabs at ${width}: the cards have their own IDs`, await js(`(() => { const ids = [...document.querySelectorAll('[id]')].map((e) => e.id); return ids.length === new Set(ids).size; })()`));
    check(`tabs at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }

  // Menus page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/menus.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`menus at ${width}: WebGPU preview starts`, await ready());
    const trigger = "#html-preview #actions-trigger";
    const isOpen = () => js(`!document.querySelector('#html-preview [role="menu"]').hidden`);
    const focused = () => js(`document.activeElement?.id === 'actions-trigger' ? 'trigger' : document.activeElement?.textContent.trim()`);
    const paneHeights = () => js(`[...document.querySelectorAll('.pbody.ov')].map((p) => Math.round(p.getBoundingClientRect().height)).join()`);
    const top = () => js(`Math.round(document.querySelector('#code-html').getBoundingClientRect().top + scrollY)`);
    check(`menus at ${width}: nothing opens by itself`, !(await isOpen()));
    const gap = (side) => js(`(() => { const p = document.querySelector('#html-preview').getBoundingClientRect(); const t = document.querySelector('#html-preview #actions-trigger').getBoundingClientRect(); return Math.round(Math.abs(t.${side} - p.${side})); })()`);
    check(`menus at ${width}: the trigger keeps 16 px from the edge of its pane`, (await gap("left")) === 16, `${await gap("left")}`);
    const closed = [await paneHeights(), await top()].join(" ");
    await click(trigger);
    check(`menus at ${width}: the trigger opens the menu and focuses Edit`, (await isOpen()) && (await focused()) === "Edit", await focused());
    check(`menus at ${width}: the page does not move when the menu opens`, [await paneHeights(), await top()].join(" ") === closed);
    const inPane = () => js(`(() => { const p = document.querySelector('#html-preview').getBoundingClientRect(); const l = document.querySelector('#html-preview [role="menu"]').getBoundingClientRect(); return l.left >= p.left && l.right <= p.right && l.top >= p.top && l.bottom <= p.bottom; })()`);
    check(`menus at ${width}: the open menu is inside its pane`, await inPane());
    await press("Escape", "Escape", 27);
    check(`menus at ${width}: Escape closes it and focuses the trigger`, !(await isOpen()) && (await focused()) === "trigger", await focused());
    await press("ArrowUp", "ArrowUp", 38);
    check(`menus at ${width}: ArrowUp on the trigger opens at the last item`, (await focused()) === "Delete", await focused());
    await press("ArrowDown", "ArrowDown", 40);
    check(`menus at ${width}: ArrowDown wraps`, (await focused()) === "Edit", await focused());
    await press("End", "End", 35);
    check(`menus at ${width}: End`, (await focused()) === "Delete", await focused());
    await press("Home", "Home", 36);
    check(`menus at ${width}: Home`, (await focused()) === "Edit", await focused());
    await press("d", "KeyD", 68, "d");
    check(`menus at ${width}: typeahead`, (await focused()) === "Duplicate", await focused());
    await press("Enter", "Enter", 13, "\r");
    check(`menus at ${width}: a choice by key closes it and focuses the trigger`, !(await isOpen()) && (await focused()) === "trigger", await focused());
    await press("ArrowDown", "ArrowDown", 40);
    check(`menus at ${width}: ArrowDown on the trigger opens at the first item`, (await focused()) === "Edit", await focused());
    await click("#html-preview .sm-menu__item:last-child");
    check(`menus at ${width}: a choice by mouse closes it and focuses the trigger`, !(await isOpen()) && (await focused()) === "trigger", await focused());
    await click(trigger);
    await click(".pnote");
    check(`menus at ${width}: an outside press closes it`, !(await isOpen()));
    await click(trigger);
    await click('[data-control="icons"][data-value="on"]');
    check(`menus at ${width}: a change of a control closes it`, !(await isOpen()));
    await click('[data-control="divider"][data-value="on"]');
    await click('[data-control="disabled"][data-value="on"]');
    await click('[data-control="shortcut"][data-value="on"]');
    await click(trigger);
    check(`menus at ${width}: icons, shortcut text, divider and the disabled item show`, (await js(`(() => { const l = document.querySelector('#html-preview [role="menu"]'); return [l.querySelectorAll('svg').length, l.querySelectorAll('.sm-menu__item-trailing-text').length, l.querySelectorAll('hr').length, l.querySelectorAll('button:disabled').length].join(); })()`)) === "3,3,1,1");
    await press("ArrowDown", "ArrowDown", 40);
    check(`menus at ${width}: arrows skip the disabled item`, (await focused()).startsWith("Delete"), await focused());
    check(`menus at ${width}: the full menu is inside its pane`, await inPane());
    await press("Escape", "Escape", 27);
    for (const [value, above, end] of [["bottom-end", false, true], ["top-start", true, false], ["top-end", true, true], ["bottom-start", false, false]]) {
      await click(`[data-control="placement"][data-value="${value}"]`);
      const side = end ? "right" : "left";
      check(`menus at ${width}: ${value}: 16 px from the ${side} edge after the change`, (await gap(side)) === 16, `${await gap(side)}`);
      await click(trigger);
      const found = await js(`(() => { const t = document.querySelector('#html-preview #actions-trigger').getBoundingClientRect(); const l = document.querySelector('#html-preview [role="menu"]').getBoundingClientRect(); return [l.bottom <= t.top, Math.abs(l.right - t.right) < 2].join(); })()`);
      check(`menus at ${width}: ${value}`, found === `${above},${end}` && (await inPane()), found);
      await press("Escape", "Escape", 27);
    }
    check(`menus at ${width}: the facts follow the controls`, (await js(`document.querySelector('#facts').textContent`)).includes("HTML version only: shortcut text."), await js(`document.querySelector('#facts').textContent`));
    check(`menus at ${width}: no horizontal scroll with all controls on`, await noScroll());

    // The canvas. Its trigger is 16 px from the left, in the middle.
    await open("components/menus.html");
    await ready();
    await sleep(600);
    const items = () => js(`[...document.querySelectorAll('[role="menuitem"]')].filter((i) => !i.closest('#html-preview')).length`);
    const tapAt = async (dx, dy) => {
      const at = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x, r.y]; })()`);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at[0] + dx, y: at[1] + dy, button: "left", clickCount: 1 });
      await sleep(600);
    };
    const shut = await shot("#gpu-canvas");
    check(`menus at ${width}: the canvas menu is closed at first`, (await items()) === 0);
    await tapAt(50, 220);
    check(`menus at ${width}: a press opens the canvas menu`, (await items()) === 3 && (await shot("#gpu-canvas")) !== shut, `${await items()}`);
    await press("Escape", "Escape", 27);
    await sleep(600);
    check(`menus at ${width}: Escape closes the canvas menu`, (await items()) === 0);
    await press("Enter", "Enter", 13, "\r");
    await sleep(600);
    check(`menus at ${width}: the focus is back on the canvas trigger`, (await items()) === 3, `${await items()}`);
    await press("Enter", "Enter", 13, "\r");
    await sleep(600);
    check(`menus at ${width}: a choice closes the canvas menu`, (await items()) === 0);
    await tapAt(50, 220);
    await tapAt(width === 390 ? 300 : 400, 30);
    check(`menus at ${width}: an outside press closes the canvas menu`, (await items()) === 0);
    await tapAt(50, 220);
    await click('[data-control="icons"][data-value="on"]');
    await sleep(600);
    check(`menus at ${width}: a change of a control closes the canvas menu`, (await items()) === 0);
    check(`menus at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }

  // Text fields page: real mouse, keys and an input method on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/text-fields.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`text fields at ${width}: WebGPU preview starts`, await ready());
    const off = await js(`(() => { const p = document.querySelector('#html-preview').getBoundingClientRect(); const f = document.querySelector('#html-preview .sm-text-field').getBoundingClientRect(); return Math.round(f.x - p.x - (p.right - f.right)); })()`);
    check(`text fields at ${width}: the HTML field is in the middle of its pane`, Math.abs(off) <= 1, `${off} px`);
    const view = () => js(`(() => { const host = document.querySelector('#html-preview'); const root = host.querySelector('.sm-text-field'); return [root.outerHTML, host.querySelector('.sm-text-field__face').getBoundingClientRect().height, getComputedStyle(host.querySelector('input')).color, getComputedStyle(host).backgroundColor].join(); })()`);
    for (const [control, value, canvasChanges] of [
      ["density", "-3", true],
      ["appearance", "filled", true],
      ["supporting", "on", true],
      ["error", "on", true],
      ["required", "on", false],
      ["editing", "read-only", false],
      ["theme", "dark", true],
      ["editing", "disabled", true],
    ]) {
      const [a, c, t] = [await view(), await shot("#gpu-canvas"), await code()];
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(600);
      check(`text fields at ${width}: ${control} ${value} changes the HTML version`, (await view()) !== a);
      // An empty read-only field looks as an editable one until it has focus.
      check(`text fields at ${width}: ${control} ${value} ${canvasChanges ? "changes" : "keeps"} the canvas`, ((await shot("#gpu-canvas")) !== c) === canvasChanges);
      check(`text fields at ${width}: ${control} ${value} changes the code`, await until(`[document.querySelector('#code-html').textContent, document.querySelector('#code-canvas').textContent].join('\\n') !== ${JSON.stringify(t)}`, 5000));
    }
    check(`text fields at ${width}: no horizontal scroll with all controls on`, await noScroll());

    await open("components/text-fields.html");
    await ready();
    await sleep(500);
    const html = () => js(`document.querySelector('#html-preview input').value`);
    await click("#html-preview input");
    for (const c of "ann") await press(c, `Key${c.toUpperCase()}`, c.toUpperCase().charCodeAt(0), c);
    check(`text fields at ${width}: keys type into the HTML field`, (await html()) === "ann", await html());
    // The live canvas field is first in the canvas, 16 px from its top.
    const tap = async () => {
      const at = await js(`(() => { const c = document.querySelector('#gpu-canvas'); c.scrollIntoView({block:'center'}); const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + 44]; })()`);
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: "left", clickCount: 1 });
      await sleep(600);
    };
    // The web host edits canvas text in a hidden element that it names.
    const canvas = () => js(`document.activeElement.getAttribute('aria-label') === 'Email' && !document.activeElement.closest('#html-preview') ? document.activeElement.value : 'not on the canvas'`);
    const empty = await shot("#gpu-canvas");
    await tap();
    for (const c of "bob") await press(c, `Key${c.toUpperCase()}`, c.toUpperCase().charCodeAt(0), c);
    await sleep(400);
    check(`text fields at ${width}: keys type into the canvas field`, (await canvas()) === "bob", await canvas());
    check(`text fields at ${width}: the canvas draws the typed text`, (await shot("#gpu-canvas")) !== empty);
    await tap();
    await press("End", "End", 35);
    const before = await shot("#gpu-canvas");
    await send("Input.imeSetComposition", { text: "ㄊㄞ", selectionStart: 2, selectionEnd: 2 });
    await sleep(600);
    check(`text fields at ${width}: the canvas draws a composition`, (await shot("#gpu-canvas")) !== before);
    await send("Input.insertText", { text: "台" });
    await sleep(600);
    check(`text fields at ${width}: the composition commits its text`, (await canvas()) === "bob台", await canvas());
    for (const [control, value] of [["appearance", "filled"], ["error", "on"], ["supporting", "on"], ["density", "-3"], ["theme", "dark"], ["editing", "read-only"]]) {
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(500);
      check(`text fields at ${width}: ${control} ${value} keeps the HTML text`, (await html()) === "ann", await html());
      await tap();
      check(`text fields at ${width}: ${control} ${value} keeps the canvas text`, (await canvas()) === "bob台", await canvas());
    }
    await press("x", "KeyX", 88, "x");
    await sleep(400);
    check(`text fields at ${width}: a read-only canvas field takes no key`, (await canvas()) === "bob台", await canvas());
    await click('[data-control="editing"][data-value="editable"]');
    await sleep(500);
    await tap();
    check(`text fields at ${width}: the text is there again when editable`, (await canvas()) === "bob台", await canvas());

    check(`text fields at ${width}: four state cards`, (await js(`document.querySelectorAll('.stc').length`)) === 4);
    check(`text fields at ${width}: the cards hold text`, (await js(`[...document.querySelectorAll('.stc input')].map((i) => i.value).join()`)) === Array(4).fill("jo@example.com").join());
    check(`text fields at ${width}: the cards show the four states`, (await js(`[...document.querySelectorAll('.stc input')].map((i) => [i.readOnly, i.disabled, i.hasAttribute('aria-invalid')].map(Number).join('')).join()`)) === "000,100,010,001");
    check(`text fields at ${width}: the cards follow Appearance`, (await js(`document.querySelectorAll('.stc .sm-text-field--filled').length`)) === 4);
    check(`text fields at ${width}: the state cards are out of the Tab order`, await js(`[...document.querySelectorAll('.stc input')].every((i) => i.tabIndex === -1)`));
    check(`text fields at ${width}: the cards have their own IDs and references`, await js(`(() => { const ids = [...document.querySelectorAll('[id]')].map((e) => e.id); const named = [...document.querySelectorAll('.stc [for], .stc [aria-describedby], #html-preview [for], #html-preview [aria-describedby]')].flatMap((e) => (e.getAttribute('for') || e.getAttribute('aria-describedby')).split(' ')); return ids.length === new Set(ids).size && named.every((id) => ids.includes(id)); })()`));
    check(`text fields at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }

  // Dialogs page: real mouse and keys on both versions.
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/dialogs.html");
    errors.length = 0;
    const ready = () => until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
    check(`dialogs at ${width}: WebGPU preview starts`, await ready());
    const shown = () => js(`document.querySelector('#html-preview dialog').open`);
    const modal = () => js(`document.querySelector('#html-preview dialog').matches(':modal')`);
    const focused = () => js(`document.activeElement?.id || document.activeElement?.tagName`);
    // The page behind: its scroll position, the panes and the trigger.
    const behind = () => js(`[scrollY, ...[...document.querySelectorAll('.pbody.ov')].map((p) => { const r = p.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(); }), (() => { const r = document.querySelector('#html-preview #delete-trigger').getBoundingClientRect(); return [r.x, r.y].map(Math.round).join(); })()].join(' ')`);
    // The trigger stands in the middle of its pane.
    const centered = () => js(`(() => { const p = document.querySelector('#html-preview').getBoundingClientRect(); const t = document.querySelector('#html-preview #delete-trigger').getBoundingClientRect(); return [t.x + t.width / 2 - p.x - p.width / 2, t.y + t.height / 2 - p.y - p.height / 2].map(Math.round); })()`);
    const isCentered = async () => (await centered()).every((d) => Math.abs(d) <= 1);
    const trigger = () => click("#html-preview #delete-trigger");
    const closed = async () => (await until(`!document.querySelector('#html-preview dialog').open`, 2000)) && (await until(`document.activeElement?.id === 'delete-trigger'`, 2000));
    const press2 = async (x, y) => {
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
      await sleep(300);
    };
    const paneHeights = await js(`[...document.querySelectorAll('.pbody.ov')].map((p) => Math.round(p.getBoundingClientRect().height)).join()`);
    check(`dialogs at ${width}: both panes are 420 high`, paneHeights === "420,420", paneHeights);
    check(`dialogs at ${width}: nothing opens by itself`, !(await shown()) && (await js(`[...document.querySelectorAll('[role="dialog"]')].length`)) === 0);
    check(`dialogs at ${width}: the trigger is in the middle of its pane`, await isCentered(), `${await centered()}`);
    await js(`document.querySelector('#html-preview #delete-trigger').scrollIntoView({block:'center'}); true`);
    const still = await behind();
    await trigger();
    await sleep(500);
    check(`dialogs at ${width}: the trigger opens a modal dialog and focuses Cancel`, (await modal()) && (await focused()) === "delete-cancel", await focused());
    check(`dialogs at ${width}: the page does not move when the dialog opens`, (await behind()) === still, `${still} / ${await behind()}`);
    check(`dialogs at ${width}: the dialog is in the middle of the window and covers the page`, await js(`(() => { const d = document.querySelector('#html-preview dialog'); const r = d.getBoundingClientRect(); return Math.abs(r.x + r.width / 2 - document.documentElement.clientWidth / 2) <= 1 && Math.abs(r.y + r.height / 2 - innerHeight / 2) <= 1 && document.elementFromPoint(4, 4) === d && r.left >= 0 && r.right <= innerWidth; })()`));
    const inside = () => js(`document.activeElement === document.body || !!document.activeElement.closest('#html-preview dialog')`);
    const reached = new Set();
    let kept = true;
    for (let i = 0; i < 6; i += 1) {
      await press("Tab", "Tab", 9);
      kept &&= await inside();
      reached.add(await focused());
    }
    check(`dialogs at ${width}: Tab stays in the modal dialog`, kept && reached.has("delete-cancel") && reached.has("delete-confirm"), [...reached].join());
    await press("Escape", "Escape", 27);
    check(`dialogs at ${width}: Escape closes it and focuses the trigger`, await closed(), await focused());
    for (const id of ["delete-cancel", "delete-confirm"]) {
      await trigger();
      await click(`#html-preview #${id}`);
      check(`dialogs at ${width}: ${id} closes it and focuses the trigger`, await closed(), await focused());
    }
    await press("Enter", "Enter", 13, "\r");
    check(`dialogs at ${width}: Enter on the trigger opens it`, await modal());
    await press2(4, 4);
    check(`dialogs at ${width}: an outside press closes it and focuses the trigger`, await closed(), await focused());

    await click('[data-control="backdrop"][data-value="on"]');
    await trigger();
    await press2(4, 4);
    check(`dialogs at ${width}: with Backdrop closes off an outside press keeps it`, await modal());
    await press("Escape", "Escape", 27);
    check(`dialogs at ${width}: Escape still closes it`, await closed());

    for (const [control, value] of [["icon", "on"], ["supporting", "on"], ["actions", "one"], ["density", "-3"], ["theme", "dark"]]) {
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await sleep(400);
      check(`dialogs at ${width}: the trigger stays in the middle after ${control}`, (await isCentered()) && !(await shown()), `${await centered()}`);
    }
    await trigger();
    await sleep(500);
    check(`dialogs at ${width}: the controls change the HTML dialog`, (await js(`(() => { const d = document.querySelector('#html-preview dialog'); return [d.querySelectorAll('.sm-dialog__icon').length, d.querySelectorAll('.sm-dialog__supporting').length, d.querySelectorAll('button').length, d.dataset.smDensity, getComputedStyle(d.querySelector('.sm-dialog__surface')).paddingLeft, d.getBoundingClientRect().width >= 280].join(); })()`)) === "1,0,1,-3,16px,true", await js(`document.querySelector('#html-preview dialog').outerHTML.slice(0, 200)`));
    await press("Escape", "Escape", 27);
    check(`dialogs at ${width}: the facts follow the density`, (await js(`document.querySelector('#facts').textContent`)).includes("padding 16 in HTML and 24 on the canvas"), await js(`document.querySelector('#facts').textContent`));
    check(`dialogs at ${width}: no horizontal scroll with the controls changed`, await noScroll());

    // The canvas: the trigger is in the middle of its pane.
    await open("components/dialogs.html");
    await ready();
    await sleep(500);
    const open2 = () => js(`document.querySelectorAll('[role="dialog"]').length`);
    const at = (dx, dy) => js(`(() => { const c = document.querySelector('#gpu-canvas'); const r = c.getBoundingClientRect(); return [r.x + ${dx === null ? "r.width / 2" : dx}, r.y + ${dy === null ? "r.height / 2" : dy}]; })()`);
    const tap = async (dx = null, dy = null) => {
      await js(`document.querySelector('#gpu-canvas').scrollIntoView({block:'center'}); true`);
      await press2(...(await at(dx, dy)));
      await sleep(400);
    };
    check(`dialogs at ${width}: the canvas dialog is closed at first`, (await open2()) === 0);
    const shut = await shot("#gpu-canvas");
    const pageStill = await js(`[document.documentElement.scrollHeight, document.querySelector('#gpu-canvas').getBoundingClientRect().height].join()`);
    await tap();
    check(`dialogs at ${width}: a press opens the dialog in the canvas`, (await open2()) === 1 && (await shot("#gpu-canvas")) !== shut, `${await open2()}`);
    check(`dialogs at ${width}: the page does not move when the canvas dialog opens`, (await js(`[document.documentElement.scrollHeight, document.querySelector('#gpu-canvas').getBoundingClientRect().height].join()`)) === pageStill);
    const held = await shot("#gpu-canvas");
    for (let i = 0; i < 6; i += 1) {
      await press("Tab", "Tab", 9);
      await sleep(100);
    }
    check(`dialogs at ${width}: Tab stays in the canvas dialog`, await js(`document.querySelector('#gpu-pane').contains(document.activeElement)`), await js(`document.activeElement.outerHTML.slice(0, 160)`));
    await press("Escape", "Escape", 27);
    await sleep(500);
    check(`dialogs at ${width}: Escape closes the canvas dialog`, (await open2()) === 0);
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    check(`dialogs at ${width}: the focus is back on the canvas trigger`, (await open2()) === 1);
    // The focus is on Cancel; the next one is Delete.
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    check(`dialogs at ${width}: Cancel closes the canvas dialog`, (await open2()) === 0);
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    await press("Tab", "Tab", 9);
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    check(`dialogs at ${width}: Delete closes the canvas dialog`, (await open2()) === 0);
    await press("Enter", "Enter", 13, "\r");
    await sleep(500);
    check(`dialogs at ${width}: and gives the focus back`, (await open2()) === 1);
    await tap(8, 8);
    check(`dialogs at ${width}: an outside press closes the canvas dialog`, (await open2()) === 0);
    await tap();
    await click('[data-control="icon"][data-value="on"]');
    await sleep(500);
    check(`dialogs at ${width}: a change of a control closes the canvas dialog`, (await open2()) === 0);
    await click('[data-control="backdrop"][data-value="on"]');
    await sleep(500);
    await tap();
    await tap(8, 8);
    check(`dialogs at ${width}: with Backdrop closes off the canvas dialog stays`, (await open2()) === 1);
    await press("Escape", "Escape", 27);
    await sleep(500);
    check(`dialogs at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }

  // The fixture page: typed text, the trigger of an overlay, state cards.
  for (const width of [1280, 390]) {
    await size(width);
    await open("fixture/overlay.html");
    errors.length = 0;
    await click("#html-preview #name");
    await send("Input.insertText", { text: " typed" });
    await click("#html-preview #agree");
    const typed = await js(`document.querySelector('#html-preview #name').value`);
    await click('[data-control="disabled"]');
    await sleep(200);
    check(`fixture at ${width}: a control change keeps the typed text`, (await js(`(() => { const i = document.querySelector('#html-preview #name'); return i.disabled ? i.value : 'not changed'; })()`)) === typed, typed);
    check(`fixture at ${width}: a control still sets a checkbox`, !(await js(`document.querySelector('#html-preview #agree').checked`)));
    await click('[data-control="disabled"]');
    await click('[data-control="theme"][data-value="dark"]');
    await sleep(200);
    check(`fixture at ${width}: the text stays after more changes`, (await js(`document.querySelector('#html-preview #name').value`)) === typed);
    await click('[data-control="density"][data-value="-3"]');
    await sleep(200);
    check(`fixture at ${width}: the trigger takes the density`, (await js(`document.querySelector('#html-preview .ovtrig').dataset.smDensity`)) === "-3");
    await click("#html-preview #trigger");
    check(`fixture at ${width}: the trigger opens the dialog over the page`, await js(`document.querySelector('#html-preview dialog').matches(':modal')`));
    await press("Escape", "Escape", 27);
    check(`fixture at ${width}: Escape closes it`, await until(`!document.querySelector('#html-preview dialog').open`, 2000), await js(`document.activeElement.outerHTML.slice(0, 120)`));
    check(`fixture at ${width}: no script error on the overlay`, errors.length === 0, errors.join("; "));
    await open("fixture/cards.html");
    errors.length = 0;
    await click('[data-control="theme"][data-value="dark"]');
    await sleep(200);
    const card = await js(`(() => { const c = document.querySelector('.stp'); const q = (s) => c.querySelector(s); return [q('[aria-controls]').getAttribute('aria-controls'), q('[aria-labelledby]').getAttribute('aria-labelledby'), q('[aria-describedby]').getAttribute('aria-describedby'), q('[aria-labelledby]').tabIndex].join(); })()`);
    const held = await js(`[...document.querySelectorAll('.stp input')].map((i) => i.getAttribute('value') ?? '-').join('|')`);
    check(`fixture at ${width}: the card value goes to text inputs only`, held === 'a "b" <c> 😀|-', held);
    check(`fixture at ${width}: a state card renames every reference`, card === "panel-focus,tab-focus,hint-focus count-focus,-1", card);
    check(`fixture at ${width}: no script error`, errors.length === 0, errors.join("; "));
  }

  // A control change keeps the tab that the reader selected.
  await size(1280);
  await open("fixture/tabs.html");
  errors.length = 0;
  const selected = () => js(`[...document.querySelectorAll('#html-preview [role="tab"][aria-selected="true"]')].map((t) => t.id).join()`);
  await click("#html-preview #t-two");
  await click('[data-control="theme"][data-value="dark"]');
  await sleep(200);
  check("tabs: a control change keeps the selected tab", (await selected()) === "t-two", await selected());
  check("tabs: its panel is the one shown", await js(`!document.querySelector('#html-preview #p-two').hidden && document.querySelector('#html-preview #p-one').hidden`));
  await click('[data-control="disabled"]');
  await sleep(200);
  check("tabs: the first one, when the selected one is off", (await selected()) === "t-one", await selected());
  check("tabs: no script error", errors.length === 0, errors.join("; "));

  // The pane of an overlay is as high as the scene asks.
  for (const width of [1280, 390]) {
    await size(width);
    await open("fixture/canvas.html");
    errors.length = 0;
    await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`, 5000);
    const heights = await js(`[...document.querySelectorAll('.pbody.ov')].map((p) => p.getBoundingClientRect().height).join()`);
    check(`canvas fixture at ${width}: the panes follow the scene`, heights === "300,300", heights);
  }
  // A scene that fails is not a missing WebGPU.
  const gpuState = () => js(`[document.querySelector('[data-gpu]').dataset.gpu, document.querySelector('.nogpu').hidden].join()`);
  for (const mode of ["throw", "error"]) {
    errors.length = 0;
    await open(`fixture/canvas.html?mode=${mode}`);
    await until(`document.querySelector('[data-gpu]').dataset.gpu !== 'loading'`, 5000);
    await sleep(200);
    check(`start ${mode}: no WebGPU message`, (await gpuState()) === "failed,true", await gpuState());
    check(`start ${mode}: the console has the error`, errors.some((e) => e.includes("duplicate stable ID: x")), errors.join("; "));
  }
  const none = await call("Page.addScriptToEvaluateOnNewDocument", { source: `if (navigator.gpu) navigator.gpu.requestAdapter = async () => null;` });
  await open("fixture/canvas.html?mode=throw");
  await until(`document.querySelector('[data-gpu]').dataset.gpu !== 'loading'`, 5000);
  check("start without an adapter: the WebGPU message", (await gpuState()) === "unavailable,false", await gpuState());
  await send("Page.removeScriptToEvaluateOnNewDocument", { identifier: none.identifier });

  // The demos menu.
  await size(1280);
  await open("components/checkbox.html");
  errors.length = 0;
  await click(".demos summary");
  check("menu: it opens", await js(`document.querySelector('.demos').open && !!document.querySelector('.menu a[href$="buttons.html"]').offsetParent`));
  for (const width of [390, 1280]) {
    await size(width);
    check(`menu at ${width}: it stays in the window`, await js(`(() => { const r = document.querySelector('.menu').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; })()`));
  }
  await press("Escape", "Escape", 27);
  check("menu: Escape closes it", !(await js(`document.querySelector('.demos').open`)));

  // JavaScript off.
  await send("Emulation.setScriptExecutionDisabled", { value: true });
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/buttons.html");
    const offDom = await call("DOM.getDocument", { depth: -1 });
    const query = async (selector) => (await call("DOM.querySelectorAll", { nodeId: offDom.root.nodeId, selector })).nodeIds.length;
    check(`no JavaScript at ${width}: the HTML button is there`, (await query("#html-preview surface-button button")) === 1);
    check(`no JavaScript at ${width}: the controls are off`, (await query("[data-control]:not([disabled])")) === 0 && (await query("[data-control]")) > 0);
    check(`no JavaScript at ${width}: the page says why`, (await query("noscript")) > 0);
    const tree = await call("Accessibility.getFullAXTree");
    const texts = tree.nodes.map((n) => n.name?.value || "").join(" ");
    check(`no JavaScript at ${width}: the message is shown`, texts.includes("JavaScript is off"), texts.slice(0, 200));
    await open("components/checkbox.html");
    const checkboxDom = await call("DOM.getDocument", { depth: -1 });
    const found = (await call("DOM.querySelectorAll", { nodeId: checkboxDom.root.nodeId, selector: "#html-preview surface-checkbox input" })).nodeIds.length;
    check(`no JavaScript at ${width}: the HTML checkbox is there`, found === 1);
    await open("components/switch.html");
    const wifi = () => js(`document.querySelector('#html-preview surface-switch input[role="switch"]').checked`);
    await click("#html-preview input");
    const first = await wifi();
    await js(`document.querySelector('#html-preview input').focus(); true`);
    await press(" ", "Space", 32, " ");
    check(`no JavaScript at ${width}: the HTML switch works with a click and Space`, first === true && (await wifi()) === false, `${first}`);
    await open("components/text-fields.html");
    const email = () => js(`document.querySelector('#html-preview surface-text-field input').value`);
    await click("#html-preview input");
    for (const c of "ann") await press(c, `Key${c.toUpperCase()}`, c.toUpperCase().charCodeAt(0), c);
    check(`no JavaScript at ${width}: the HTML text field takes keys`, (await email()) === "ann", await email());
    await open("components/menus.html");
    const offMenu = await js(`(() => { const host = [...document.querySelectorAll('#html-preview [role="menu"]')].find((m) => m.offsetParent); if (!host) return 'no menu'; const p = document.querySelector('#html-preview').getBoundingClientRect(); const l = host.getBoundingClientRect(); return [host.innerText.replace(/\\s+/g, ' ').trim(), l.left >= p.left && l.right <= p.right && l.top >= p.top && l.bottom <= p.bottom].join('|'); })()`);
    check(`no JavaScript at ${width}: the menu is open with its text, in its pane`, offMenu === "Edit Duplicate Delete|true", offMenu);
    const gaps = await js(`(() => { const p = document.querySelector('#html-preview').getBoundingClientRect(); const found = [...document.querySelectorAll('#html-preview button')].filter((b) => b.offsetParent); return [Math.round(Math.min(...found.map((b) => b.getBoundingClientRect().left)) - p.left), found.length].join(); })()`);
    check(`no JavaScript at ${width}: the trigger and the menu keep 16 px from the edge of the pane`, gaps === "16,4", gaps);
    await open("components/dialogs.html");
    const offDialog = await js(`(() => { const d = [...document.querySelectorAll('#html-preview dialog')].find((d) => d.open); if (!d) return 'no dialog'; const p = document.querySelector('#html-preview').getBoundingClientRect(); const r = d.getBoundingClientRect(); const t = document.querySelector('#html-preview #delete-trigger'); return [d.innerText.replace(/\\s+/g, ' ').trim(), r.left >= p.left && r.right <= p.right && r.top >= p.top && r.bottom <= p.bottom, d.matches(':modal'), !!t?.offsetParent].join('|'); })()`);
    check(`no JavaScript at ${width}: the dialog is open with its text, in its pane, without a trigger`, offDialog === "Delete item? This cannot be undone. Cancel Delete|true|false|false", offDialog);
    const sides = await js(`(() => { const p = document.querySelector('#html-preview').getBoundingClientRect(); const d = [...document.querySelectorAll('#html-preview dialog')].find((d) => d.open); if (!d) return 'no dialog'; const r = d.getBoundingClientRect(); return [r.left - p.left, p.right - r.right].map(Math.round).join(); })()`);
    const [left, right] = sides.split(",").map(Number);
    check(`no JavaScript at ${width}: the open dialog is in the middle of its pane`, left >= 16 && Math.abs(left - right) <= 1, sides);
    await open("fixture/dialog.html");
    const dialog = await js(`(() => { const d = document.querySelector('dialog'); const [a, b] = d.querySelectorAll('button'); return [Math.round(d.getBoundingClientRect().width), a.getBoundingClientRect().top === b.getBoundingClientRect().top].join(); })()`);
    check(`no JavaScript at ${width}: an open dialog is 280 wide with its actions in a row`, Number(dialog.split(",")[0]) >= 280 && dialog.endsWith("true"), dialog);
  }
  for (const width of [1280, 390]) {
    await size(width);
    await open("components/tabs.html");
    const tabState = () => js(`[...document.querySelectorAll('#html-preview [role="tabpanel"]')].filter((p) => !p.hidden).map((p) => p.textContent).join()`);
    await click("#html-preview #settings-tab-billing");
    check(`no JavaScript at ${width}: the chosen HTML tab and its panel show`, (await tabState()) === "Name and time zone of the workspace.", await tabState());
  }
  await send("Emulation.setScriptExecutionDisabled", { value: false });

  // The pages of batch 2 (issue 610).
  await iconButtonsPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll });
  await radioButtonPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll });
  await selectPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll });
  await listsPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll });
  await cardsPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll });
  await progressPage({ size, open, errors, check, until, js, click, press, shot, code, send, call, sleep, noScroll });

  // A title inside a preview keeps the type of its component, not of the site.
  await size(1280);
  await open("components/cards.html");
  const titleSize = await js(`[...document.querySelectorAll('#html-preview .sm-card__title, .stc .sm-card__title')].map((e) => getComputedStyle(e).fontSize).join()`);
  check("cards: the titles in the previews are Title Large", titleSize.split(",").every((size) => size === "22px"), titleSize);

  // The HTML output view (issue 538).
  await send("Browser.grantPermissions", { origin: new URL(base).origin, permissions: ["clipboardReadWrite", "clipboardSanitizedWrite"] });
  const views = ["buttons", "checkbox", "dialogs", "menus", "switch", "tabs", "text-fields", "icon-buttons", "radio-button", "select", "lists", "cards", "progress-indicators"];
  // In the page: a tree that ignores the space which the view adds.
  const TREE = `const tree = (node) => [...node.childNodes].flatMap((n) => n.nodeType === 3
      ? (n.data.startsWith('\\n') && !n.data.trim() && n.parentNode.nodeName !== 'TEXTAREA' ? [] : [n.data])
      : [[n.nodeName, [...n.attributes].map((a) => a.name + '=' + a.value).sort(), tree(n.content ?? n)]]);
    const parse = (text) => { const t = document.createElement('template'); t.innerHTML = text; return t.content; };
    // The preview without the site parts, with the density of the live preview.
    const preview = (key) => {
      const [set, density] = [key.slice(0, key.lastIndexOf('|')), key.slice(key.lastIndexOf('|') + 1)];
      const copy = document.querySelector('template[data-preview="' + set + '"]').content.cloneNode(true);
      const host = document.querySelector('#html-preview');
      const target = host.dataset.density;
      const level = ['0', '-1', '-2', '-3'][density];
      const trigger = copy.querySelector('.ovtrig');
      if (target && level !== '0') {
        copy.querySelector(target).setAttribute('data-sm-density', level);
        trigger?.firstElementChild.setAttribute('data-sm-density', level);
      }
      if (trigger) trigger.replaceWith(...trigger.childNodes);
      return copy;
    };`;
  const texts = (family) => js(`fetch('../assets/${family}-code.json').then((r) => r.json()).then((d) => d.html)`);
  const shownText = () => js(`document.querySelector('#code-markup')?.textContent ?? ''`);
  const emptyDocument = (body) => `<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="../assets/surface-material.css"><script type="module" src="../assets/surface-elements.js"></script></head><body>${body}</body></html>`;

  for (const family of views) {
    await size(1280);
    await open(`components/${family}.html`);
    errors.length = 0;
    const found = await js(`!!document.querySelector('#code-markup')`);
    check(`view ${family}: the block is there`, found);
    if (!found) continue;
    const trees = await js(`(async () => { ${TREE}
      const all = await (await fetch('../assets/${family}-code.json')).json();
      const bad = Object.entries(all.html).filter(([key, text]) => JSON.stringify(tree(parse(text))) !== JSON.stringify(tree(preview(key)))).map(([key]) => key);
      return [Object.keys(all.html).length, bad.length, bad.slice(0, 3).join(' ')]; })()`);
    check(`view ${family}: Chrome parses each of ${trees[0]} texts to the tree of its preview`, trees[0] > 0 && trees[1] === 0, `${trees[1]} differ: ${trees[2]}`);

    // Copy gives exactly the shown text.
    await js(`document.querySelector('details.htmlout').open = true`);
    await click("#copy-markup");
    check(`view ${family}: Copy HTML says Copied`, await until(`document.querySelector('#copy-markup').textContent.includes('Copied')`, 2000));
    const [clip, text] = [await js(`navigator.clipboard.readText()`), await shownText()];
    check(`view ${family}: the clipboard holds the shown text`, clip === text && text.includes("<"), `${clip.length} and ${text.length}`);
    check(`view ${family}: the button says Copy HTML again`, await until(`document.querySelector('#copy-markup').textContent.trim() === 'Copy HTML'`, 3000));

    // The breaks move no box, in a document with the stylesheet only.
    const pairs = await js(`(async () => { ${TREE}
      const all = await (await fetch('../assets/${family}-code.json')).json();
      return Object.entries(all.html).filter(([key]) => key.endsWith('|0')).map(([key, text]) => { const host = document.createElement('div'); host.append(preview(key)); return [text, host.innerHTML]; }); })()`);
    FIXTURES["fixture/boxes.html"] = emptyDocument('<div id="box"></div>').replace(/<script.*<\/script>/, "");
    for (const width of [1280, 390]) {
      await size(width);
      await open("fixture/boxes.html");
      const moved = await js(`(() => { const host = document.querySelector('#box');
        const boxes = (markup) => { host.innerHTML = markup; return JSON.stringify([...host.querySelectorAll('*')].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })); };
        return ${JSON.stringify(pairs)}.filter(([laid, one]) => boxes(laid) !== boxes(one)).length; })()`);
      check(`view ${family} at ${width}: ${pairs.length} previews keep every box`, pairs.length > 0 && moved === 0, `${moved} differ`);
    }

    // The copied markup works with only the stylesheet and the script.
    await size(1280);
    FIXTURES["fixture/copied.html"] = emptyDocument(text);
    await open("fixture/copied.html");
    errors.length = 0;
    const visible = (selector) => js(`[...document.querySelectorAll(${JSON.stringify(selector)})].some((e) => e.getClientRects().length > 0)`);
    if (family === "buttons") {
      await js(`window.clicks = 0; document.querySelector('button').addEventListener('click', () => window.clicks++); true`);
      await click("button");
      check("copied buttons: the button gets the click", (await js(`window.clicks`)) === 1);
    } else if (family === "checkbox" || family === "switch") {
      const state = () => js(`document.querySelector('input').checked`);
      const first = await state();
      await click("input");
      const second = await state();
      await click("label");
      check(`copied ${family}: it toggles`, second !== first && (await state()) === first, `${first} ${second}`);
    } else if (family === "dialogs") {
      const shown = () => js(`document.querySelector('dialog').open`);
      const before = await shown();
      await click("[data-sm-dialog-open]");
      await sleep(400);
      const opened = await js(`document.querySelector('dialog').matches(':modal')`);
      await click("dialog [data-sm-dialog-close]");
      await sleep(400);
      check("copied dialogs: the dialog opens and closes", !before && opened && !(await shown()), `${before} ${opened} ${await shown()}`);
    } else if (family === "menus") {
      const before = await visible('[role="menu"]');
      await click("surface-menu button");
      await sleep(400);
      const opened = await visible('[role="menu"]');
      await press("Escape", "Escape", 27);
      await sleep(400);
      check("copied menus: the menu opens and closes", !before && opened && !(await visible('[role="menu"]')), `${before} ${opened}`);
    } else if (family === "tabs") {
      const selected = () => js(`[...document.querySelectorAll('[role="tab"][aria-selected="true"]')].map((t) => t.id).join()`);
      const first = await selected();
      await click('[role="tab"]:nth-of-type(2)');
      await sleep(200);
      check("copied tabs: the tab changes", (await selected()) !== first && (await visible('[role="tabpanel"]:not([hidden])')), `${first} ${await selected()}`);
    } else if (family === "icon-buttons") {
      await js(`window.clicks = 0; document.querySelector('button').addEventListener('click', () => window.clicks++); true`);
      await click("button");
      check("copied icon buttons: the button gets the click", (await js(`window.clicks`)) === 1);
    } else if (family === "radio-button") {
      const checked = () => js(`[...document.querySelectorAll('input[type="radio"]')].map((i) => Number(i.checked)).join('')`);
      const first = await checked();
      await click('label[for="delivery-express"]');
      check("copied radio buttons: a label checks its radio", first === "100" && (await checked()) === "010", `${first} ${await checked()}`);
    } else if (family === "select") {
      const chosen = await js(`(() => { const s = document.querySelector('select'); s.value = 'weekly'; return s.value; })()`);
      check("copied select: the field takes a choice", chosen === "weekly" && (await visible("select")), chosen);
    } else if (family === "lists") {
      check("copied lists: the three rows show", (await js(`document.querySelectorAll('li').length`)) === 3 && (await visible("li")));
    } else if (family === "cards") {
      check("copied cards: the card and its title show", await visible(".sm-card__title"));
    } else if (family === "progress-indicators") {
      check("copied progress indicators: the bar shows", (await visible('[role="progressbar"]')) && (await js(`document.querySelector('[role="progressbar"]').getAttribute('aria-valuenow')`)) === "65");
    } else {
      await click("input");
      await send("Input.insertText", { text: "ann" });
      check("copied text fields: the field takes text", (await js(`document.querySelector('input').value`)) === "ann");
    }
    check(`copied ${family}: no script error`, errors.length === 0, errors.join("; "));
  }

  // The view follows the controls and the density, and stays open or closed.
  for (const family of views) {
    await size(1280);
    await open(`components/${family}.html`);
    if (!(await js(`!!document.querySelector('#code-markup')`))) continue;
    const all = await texts(family);
    // The text that the page should show for the controls as they are.
    const wanted = () => js(`(() => { const ids = [...new Set([...document.querySelectorAll('[data-control]')].map((b) => b.dataset.control))];
      const at = (id) => { const buttons = [...document.querySelectorAll('[data-control="' + id + '"]')]; return 'toggle' in buttons[0].dataset ? Number(buttons[0].getAttribute('aria-pressed') === 'true') : Number(buttons.find((b) => b.getAttribute('aria-pressed') === 'true').dataset.index); };
      return [...ids.filter((id) => id !== 'density' && id !== 'theme').map(at), at('density')].join('|'); })()`);
    const follows = async (what) => {
      const key = await wanted();
      const ok = await until(`document.querySelector('#code-markup').textContent === ${JSON.stringify(all[key])}`, 3000);
      check(`view ${family}: follows ${what}`, ok, key);
    };
    const controls = await js(`(() => { const seen = new Set(); return [...document.querySelectorAll('[data-control]')].filter((b) => b.dataset.control !== 'density' && b.dataset.control !== 'theme' && !seen.has(b.dataset.control) && ('toggle' in b.dataset || b.getAttribute('aria-pressed') !== 'true') && seen.add(b.dataset.control)).map((b) => [b.dataset.control, b.dataset.value]); })()`);
    for (const [index, [control, value]] of controls.entries()) {
      await click(`[data-control="${control}"][data-value="${value}"]`);
      await follows(`${control} ${value}`);
      if (index === 0) {
        check(`view ${family}: a change keeps it closed`, !(await js(`document.querySelector('details.htmlout').open`)));
        await js(`document.querySelector('details.htmlout').open = true`);
      }
    }
    for (const level of ["-1", "-2", "-3", "0"]) {
      await click(`[data-control="density"][data-value="${level}"]`);
      await follows(`density ${level}`);
      // The same elements carry the density, and the trigger of a dialog is as high.
      const [live, parsed] = await js(`(() => { const box = document.createElement('div'); box.innerHTML = document.querySelector('#code-markup').textContent; document.body.append(box);
        const marks = (root) => [...root.querySelectorAll('[data-sm-density]')].map((e) => (e.classList.contains('ovtrig') ? e.firstElementChild : e).className.split(' ')[0] + ' ' + e.dataset.smDensity).sort().join();
        const height = (root) => Math.round(root.querySelector('[data-sm-dialog-open]')?.getBoundingClientRect().height ?? 0);
        const host = document.querySelector('#html-preview');
        const result = [marks(host) + ' ' + height(host), marks(box) + ' ' + height(box)]; box.remove(); return result; })()`);
      check(`view ${family}: density ${level} is on the same elements`, live === parsed, `${live} / ${parsed}`);
    }
    check(`view ${family}: the changes keep it open`, await js(`document.querySelector('details.htmlout').open`));
  }

  // Keyboard, both color schemes and 390 px.
  for (const scheme of ["light", "dark"]) {
    for (const width of [1280, 390]) {
      await size(width, 900, scheme);
      await open("components/dialogs.html");
      errors.length = 0;
      if (!(await js(`!!document.querySelector('details.htmlout')`))) {
        check(`view at ${width} ${scheme}: the view is there`, false);
        continue;
      }
      await js(`document.querySelector('#code-html').parentElement.focus(); true`);
      await press("Tab", "Tab", 9);
      const onSummary = await js(`document.activeElement === document.querySelector('details.htmlout summary')`);
      const ring = await js(`getComputedStyle(document.activeElement).outlineStyle`);
      await press("Enter", "Enter", 13, "\r");
      const byEnter = await js(`document.querySelector('details.htmlout').open`);
      await press(" ", "Space", 32, " ");
      const bySpace = !(await js(`document.querySelector('details.htmlout').open`));
      await press("Enter", "Enter", 13, "\r");
      const order = [];
      for (let i = 0; i < 3; i += 1) {
        await press("Tab", "Tab", 9);
        order.push(await js(`(() => { const a = document.activeElement; return a.id || (a.closest('.htmlout') ? a.tagName + (a.querySelector('#code-markup') ? ' block' : '') : 'outside'); })()`));
      }
      check(`view at ${width} ${scheme}: Tab reaches the line, and Enter and Space open and close it`, onSummary && ring === "solid" && byEnter && bySpace, `${onSummary} ${ring} ${byEnter} ${bySpace}`);
      check(`view at ${width} ${scheme}: then the link, the button and the block`, order.join() === "A,copy-markup,PRE block", order.join());
      check(`view at ${width} ${scheme}: no sideways scroll of the page`, await noScroll());
      check(`view at ${width} ${scheme}: the block scrolls sideways`, width === 1280 || (await js(`(() => { const p = document.querySelector('#code-markup').parentElement; return p.scrollWidth > p.clientWidth; })()`)));
      check(`view at ${width} ${scheme}: no script error`, errors.length === 0, errors.join("; "));
      if (process.env.SHOTS) {
        mkdirSync(process.env.SHOTS, { recursive: true });
        await size(width, 2600, scheme);
        await js(`document.activeElement?.blur(); true`);
        const section = `section[aria-labelledby="code"]`;
        writeFileSync(join(process.env.SHOTS, `view-open-${width}-${scheme}.png`), Buffer.from(await shot(section), "base64"));
        await js(`document.querySelector('details.htmlout').open = false; document.querySelector('details.htmlout summary').focus({focusVisible: true}); true`);
        writeFileSync(join(process.env.SHOTS, `view-closed-${width}-${scheme}.png`), Buffer.from(await shot(section), "base64"));
      }
    }
  }

  // The view without JavaScript.
  await send("Emulation.setScriptExecutionDisabled", { value: true });
  for (const width of [1280, 390]) {
    await size(width);
    for (const family of views) {
      await open(`components/${family}.html`);
      const found = await js(`!!document.querySelector('details.htmlout')`);
      if (found) await click("details.htmlout summary");
      check(`no JavaScript at ${width}: the ${family} view opens and its text shows`, found && (await js(`document.querySelector('details.htmlout').open && document.querySelector('#code-markup').getClientRects().length > 0 && document.querySelector('#code-markup').textContent.startsWith('<') && document.querySelector('#copy-markup').disabled`)));
      check(`no JavaScript at ${width}: no sideways scroll on ${family} with the view open`, await noScroll());
      if (process.env.SHOTS && found && family === "dialogs") {
        await size(width, 2600);
        writeFileSync(join(process.env.SHOTS, `view-nojs-${width}.png`), Buffer.from(await shot(`section[aria-labelledby="code"]`), "base64"));
        await size(width);
      }
    }
  }
  // Without JavaScript every Copy button is off, looks so and ignores hover.
  for (const width of [1280, 390]) {
    await size(width);
    for (const path of ["index.html", ...views.map((family) => `components/${family}.html`)]) {
      await open(path);
      if (await js(`!!document.querySelector('details.htmlout')`)) await click("details.htmlout summary");
      const look = (at) => js(`(() => { const b = document.querySelectorAll('.copy')[${at}]; const s = getComputedStyle(b); return [b.disabled, s.color, s.opacity, s.cursor, s.backgroundColor].join(' '); })()`);
      const count = await js(`document.querySelectorAll('.copy').length`);
      const wrong = [];
      for (let at = 0; at < count; at += 1) {
        await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 1, y: 1 });
        const rest = await look(at);
        const [x, y] = await js(`(() => { const b = document.querySelectorAll('.copy')[${at}]; b.scrollIntoView({block:'center'}); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
        await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
        await sleep(60);
        const over = await look(at);
        const hovered = await js(`document.querySelectorAll('.copy')[${at}].matches(':hover')`);
        if (rest !== "true rgb(83, 79, 88) 0.62 default rgb(244, 242, 246)" || over !== rest || !hovered) wrong.push(`${at}: ${rest} / ${over} ${hovered}`);
      }
      check(`no JavaScript at ${width}: the ${count} Copy buttons of ${path} look off, also under the pointer`, count > 0 && wrong.length === 0, wrong.join("; "));
    }
  }
  await send("Emulation.setScriptExecutionDisabled", { value: false });

  // No WebGPU.
  const added = await call("Page.addScriptToEvaluateOnNewDocument", {
    source: `Object.defineProperty(Navigator.prototype, 'gpu', { get: () => undefined, configurable: true });`,
  });
  errors.length = 0;
  await open("components/buttons.html");
  check("no WebGPU: says so", await until(`document.querySelector('[data-gpu]').dataset.gpu === 'unavailable' && !!document.querySelector('#no-webgpu-gpu-canvas').offsetParent`, 5000));
  check("no WebGPU: no canvas", await js(`!document.querySelector('#gpu-canvas').offsetParent`), await js(`(() => { const c = document.querySelector('#gpu-canvas'); return [c.outerHTML, getComputedStyle(c).display, c.closest('[data-gpu]').dataset.gpu].join(' '); })()`));
  await click(`[data-control="variant"][data-value="tonal"]`);
  check("no WebGPU: the controls change the HTML version", await js(`document.querySelector('#html-preview button').classList.contains('sm-button--tonal')`));
  check("no WebGPU: no script error", errors.length === 0, errors.join("; "));
  await send("Page.removeScriptToEvaluateOnNewDocument", { identifier: added.identifier });

  if (process.env.SHOTS) {
    mkdirSync(process.env.SHOTS, { recursive: true });
    const names = { "index.html": "home", "components/index.html": "components", "components/buttons.html": "button", "components/checkbox.html": "checkbox", "components/dialogs.html": "dialogs", "components/menus.html": "menus", "components/switch.html": "switch", "components/tabs.html": "tabs", "components/text-fields.html": "text-fields", "components/icon-buttons.html": "icon-buttons", "components/radio-button.html": "radio-button", "components/select.html": "select", "components/lists.html": "lists", "components/cards.html": "cards", "components/progress-indicators.html": "progress-indicators" };
    for (const width of [1280, 390]) {
      for (const theme of ["light", "dark"]) {
        for (const [path, name] of Object.entries(names)) {
          await size(width, 900, theme);
          await open(path);
          if (name !== "components") await until(`document.querySelector('[data-gpu]').dataset.gpu === 'ready'`);
          // "Dark" is the theme of the previews: the site chrome is light only.
          if (["button", "checkbox", "dialogs", "menus", "switch", "tabs", "text-fields", "icon-buttons", "radio-button", "select", "lists", "cards", "progress-indicators"].includes(name) && theme === "dark") await click(`[data-control="theme"][data-value="dark"]`);
          const height = await js(`document.documentElement.scrollHeight`);
          await size(width, height, theme);
          await js(`scrollTo(0, 0); document.activeElement?.blur(); true`);
          await sleep(900);
          // Both menus open. A press in one pane leaves the other one open.
          if (name === "menus") {
            const [x, y] = await js(`(() => { const r = document.querySelector('#gpu-canvas').getBoundingClientRect(); return [r.x + 50, r.y + 220]; })()`);
            for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
            await sleep(400);
            await click("#html-preview #actions-trigger");
            await js(`document.activeElement?.blur(); true`);
            await sleep(900);
          }
          // The canvas dialog opens in its pane, under the closed HTML one.
          if (name === "dialogs") {
            await js(`document.querySelector('#gpu-canvas').scrollIntoView({block:'center'}); true`);
            const [x, y] = await js(`(() => { const r = document.querySelector('#gpu-canvas').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
            for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
            await sleep(900);
            await js(`scrollTo(0, 0); true`);
            await sleep(400);
          }
          const data = (await call("Page.captureScreenshot", { format: "png" })).data;
          writeFileSync(join(process.env.SHOTS, `${name}-${width}-${theme}.png`), Buffer.from(data, "base64"));
          // The HTML dialog covers the whole window.
          if (name === "dialogs") {
            await size(width, 800, theme);
            await open(path);
            if (theme === "dark") await click(`[data-control="theme"][data-value="dark"]`);
            await click("#html-preview #delete-trigger");
            await sleep(900);
            const modal = (await call("Page.captureScreenshot", { format: "png" })).data;
            writeFileSync(join(process.env.SHOTS, `${name}-modal-${width}-${theme}.png`), Buffer.from(modal, "base64"));
          }
        }
      }
    }
    console.log(`screenshots in ${process.env.SHOTS}`);
  }
}

try {
  await main();
} catch (error) {
  check("probe ran to the end", false, error.stack);
} finally {
  await cdp?.close();
  server.close();
}
const failed = results.filter((ok) => !ok).length;
console.log(`${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
