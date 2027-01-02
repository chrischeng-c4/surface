// Browser behaviour checks for surface-elements.js, driven over the Chrome
// DevTools Protocol with trusted key and mouse input (no npm dependencies).
//
// Usage: node scripts/elements-js-probe.mjs [surface-elements.js] [surface-material.css]
// Set CHROME to the Chrome or Chromium binary (default: the macOS Google Chrome
// app). Exits 1 when a check fails. CI runs it in the html-checks job, and
// scripts/check.sh runs it when a Chrome binary is available.
import { readFileSync } from "node:fs";
import { checker, launch, sleep } from "./lib/cdp.mjs";
import { pageLockChecks } from "./lib/page-lock.mjs";
import { datePickerChecks } from "./lib/date-picker.mjs";
import { scriptActionChecks } from "./lib/script-action.mjs";
import { timePickerChecks } from "./lib/time-picker.mjs";
import { valueWriteChecks } from "./lib/value-write.mjs";
import { replacedContainerChecks } from "./lib/replaced-container.mjs";
import { tableGridChecks } from "./lib/table-grid.mjs";
import { fabCloseChecks } from "./lib/fab-close.mjs";
import { adaptiveNavigationChecks } from "./lib/adaptive-navigation.mjs";

const root = new URL("../crates/surface-material-html/assets/", import.meta.url);
const [
  jsPath = new URL("js/surface-elements.js", root),
  cssPath = new URL("css/surface-material.css", root),
] = process.argv.slice(2);
const source = readFileSync(jsPath, "utf8");
// The pages of `load` import `source` as a module. The checks in scripts/lib and
// some below run `js` as a plain script. In the small file, `export` also follows
// `;` or `}` on the same line (issue 616).
const js = source.replace(/(^|[;}])export (?=(?:const|class|function)\b)/gm, "$1");
const css = readFileSync(cssPath, "utf8");
const cdp = await launch({ name: "surface-elements-probe" });
const { send, evaluate, press, mouse, center, clickAt, clickOn, close } = cdp;
const load = async (body) => {
  await send("Page.navigate", { url: "about:blank" });
  await sleep(200);
  await evaluate(`document.open(); document.write(${JSON.stringify(
    `<!doctype html><html><head><style>${css}</style></head><body>${body}</body></html>`
  )}); document.close(); true`);
  // A module, as in a page: its local names are not global, so the short ones of
  // the small file do not clash with the names of a check. Some checks use the
  // exports as globals.
  await evaluate(`(async () => {
    const url = URL.createObjectURL(new Blob([${JSON.stringify(source)}], { type: "text/javascript" }));
    Object.assign(window, await import(url));
    defineSurfaceElements();
    return true;
  })()`);
  await sleep(50);
};

const { results, check } = checker();

// A page that loops answers nothing: print what ran and fail.
setTimeout(() => {
  console.log(results.join("\n"));
  console.log("FAIL the probe did not finish in 5 minutes");
  process.exit(1);
}, 300_000).unref();

// The page lock and the server-open modals (issue 509), in browsers of their
// own. First, so that its results exist when a later case hangs.
await pageLockChecks({ check, js, css });

// H5 + H6: search inside a modal dialog.
await load(`
<surface-dialog data-sm-dialog-id="dlg"><dialog class="sm-dialog" id="dlg"><div class="sm-dialog__surface">
<surface-search><div class="sm-search"><input class="sm-search__input" id="q" aria-expanded="false">
<ul role="listbox" id="lb" hidden><li role="option" id="o1">Apple</li><li role="option" id="o2"><button type="button" id="b2">Run</button></li></ul></div></surface-search>
<button id="after">After</button></div></dialog></surface-dialog>`);
await evaluate(`window.runs = 0; document.getElementById('b2').addEventListener('click', () => { window.runs += 1; }); document.getElementById('dlg').showModal(); document.getElementById('q').focus(); true`);
check("H5 search opens on focus", await evaluate(`document.querySelector('.sm-search').classList.contains('sm-search--open')`));
await clickOn("#b2");
check("H6 option button runs once", (await evaluate(`window.runs`)) === 1, `runs=${await evaluate("window.runs")}`);
await evaluate(`document.getElementById('o2').remove(); document.getElementById('q').focus(); true`);
await press("Tab");
check("H5 Tab out closes search", !(await evaluate(`document.querySelector('.sm-search').classList.contains('sm-search--open')`)), `active=${await evaluate("document.activeElement.id")}`);
await press("Escape");
check("H5 Escape then closes the dialog", !(await evaluate(`document.getElementById('dlg').open`)));

// H1 + M4: hidden tooltips stay hidden once defined.
await load(`<surface-tooltip><span class="sm-tooltip sm-tooltip--plain"><span data-sm-tooltip-trigger><button id="tt">i</button></span><span role="tooltip" id="tp" class="sm-tooltip__popup" hidden>Tip</span></span></surface-tooltip>
<surface-tooltip><span class="sm-tooltip sm-tooltip--rich"><span data-sm-tooltip-trigger><button>r</button></span><span role="tooltip" id="rp" class="sm-tooltip__popup" hidden>Rich</span></span></surface-tooltip>`);
check("H1 plain hidden popup is display:none", (await evaluate(`getComputedStyle(document.getElementById('tp')).display`)) === "none");
check("H1 rich hidden popup is display:none", (await evaluate(`getComputedStyle(document.getElementById('rp')).display`)) === "none");
await press("Tab");
check("L3/M4 keyboard focus shows tooltip", (await evaluate(`getComputedStyle(document.getElementById('tp')).display`)) !== "none");
await press("Escape");
check("M4 Escape hides the focused tooltip", (await evaluate(`getComputedStyle(document.getElementById('tp')).display`)) === "none");

// M7: toolbar.
await load(`<surface-toolbar><div role="toolbar"><input type="hidden" name="h"><button id="t1">A</button><input id="t2" type="text" value="abc"><button id="t3">C</button></div></surface-toolbar>`);
check("M7 hidden input is not the tab stop", (await evaluate(`[document.querySelector('input[type=hidden]').getAttribute('tabindex'), document.getElementById('t1').getAttribute('tabindex')].join()`)) === ",0");
await evaluate(`document.getElementById('t2').focus(); document.getElementById('t2').setSelectionRange(2, 2); true`);
await press("ArrowLeft");
check("M7 text input keeps ArrowLeft", (await evaluate(`[document.activeElement.id, document.activeElement.selectionStart].join()`)) === "t2,1");

// M6: time picker single digit.
await load(`<surface-time-picker><div class="sm-time-picker" data-sm-hour="9" data-sm-minute="30">
<input type="time" data-sm-time-native name="t" value="09:30"><input data-sm-time-hour id="hh" value="09"><input data-sm-time-minute id="mm" value="30"><button id="out">x</button></div></surface-time-picker>`);
await evaluate(`const h = document.getElementById('hh'); h.focus(); h.select(); true`);
await press("7");
check("M6 single digit reaches the form value", (await evaluate(`document.querySelector('[data-sm-time-native]').value`)) === "07:30");
await evaluate(`window.changes = 0; document.querySelector('[data-sm-time-native]').addEventListener('change', () => { window.changes += 1; }); document.getElementById('out').focus(); true`);
check("M6 blur commits a change event", (await evaluate(`window.changes`)) === 1);

// L1: menu typeahead starts after the focused item.
await load(`<surface-menu><div class="sm-menu"><span data-sm-menu-trigger><button id="mt">Menu</button></span>
<ul role="menu" id="ml" hidden><li role="menuitem" id="m1" tabindex="-1">Delete</li><li role="menuitem" id="m2" tabindex="-1">Duplicate</li><li role="menuitem" id="m3" tabindex="-1">Edit</li></ul></div></surface-menu>`);
await clickOn("#mt");
await evaluate(`document.getElementById('m1').focus(); true`);
await press("d");
check("L1 'd' from Delete moves to Duplicate", (await evaluate(`document.activeElement.id`)) === "m2");

// H5 (docked date picker) + M5 (min/max rebuildMonth tabindex + Escape) + L7 (gridcell aria-selected, full-date label, lang locale).
await load(`
<surface-dialog data-sm-dialog-id="ddlg"><dialog class="sm-dialog" id="ddlg"><div class="sm-dialog__surface">
<surface-date-picker data-sm-picker-mode="docked" lang="fr"><div class="sm-date-picker sm-date-picker--docked">
<input type="date" data-sm-date-input value="2026-12-15" min="2026-12-10" max="2026-12-20">
<button type="button" id="dtog" data-sm-date-toggle aria-expanded="false">Cal</button>
<div class="sm-date-picker__panel" id="dpan" hidden>
<button type="button" data-sm-date-prev id="dprev">&lt;</button>
<span class="sm-date-picker__month-label" data-sm-year="2026" data-sm-month="12">December 2026</span>
<button type="button" data-sm-date-next id="dnext">&gt;</button>
<table role="grid"><tbody><tr><td role="gridcell" aria-selected="true"><button type="button" class="sm-date-picker__day" data-sm-date="2026-12-15" tabindex="0">15</button></td></tr></tbody></table>
</div></div></surface-date-picker>
<button type="button" id="dafter">After</button>
</div></dialog></surface-dialog>`);
await evaluate(`document.getElementById('ddlg').showModal(); true`);
await clickOn("#dtog");
check("H5 docked date picker opens", await evaluate(`document.querySelector('.sm-date-picker').classList.contains('sm-date-picker--open')`));
await press("PageUp");
check("M5 PageUp to all-disabled month keeps focus inside panel", await evaluate(`document.getElementById('dpan').contains(document.activeElement)`), `active=${await evaluate("document.activeElement.id || document.activeElement.tagName")}`);
check("M5 no disabled day has tabindex=0", (await evaluate(`document.querySelectorAll('.sm-date-picker__day:disabled[tabindex="0"]').length`)) === 0);
check("L7 French locale month title", (await evaluate(`document.querySelector('.sm-date-picker__month-label').textContent.toLowerCase()`)) === "novembre 2026", await evaluate(`document.querySelector('.sm-date-picker__month-label').textContent`));
await clickOn("#dnext");
check("L7 aria-selected is on gridcell not button", await evaluate(`(() => { const b = document.querySelector('[data-sm-date="2026-12-15"]'); return b.getAttribute('aria-selected') === null && b.closest('td').getAttribute('aria-selected') === 'true' && (b.getAttribute('aria-label') || '').includes('2026'); })()`));
await evaluate(`document.getElementById('dafter').focus(); true`);
await sleep(30);
check("H5 focusout closes docked date picker", !(await evaluate(`document.querySelector('.sm-date-picker').classList.contains('sm-date-picker--open')`)));
await press("Escape");
check("H5 Escape closes dialog after docked picker focusout", !(await evaluate(`document.getElementById('ddlg').open`)));

// M1: fine-pointer HTML density heights on checkbox, radio, switch, banner, snackbar, toolbar, table, app-bar, rail, drawer.
await load(`
<div data-sm-density="-3" data-sm-target="pointer">
  <div class="sm-checkbox"><div class="sm-checkbox__row" id="cb">Box</div></div>
  <div class="sm-radio"><div class="sm-radio__row" id="rb">Rad</div></div>
  <div class="sm-switch"><div class="sm-switch__row" id="sw">Sw</div></div>
  <div class="sm-banner" id="bn">Banner</div>
  <div class="sm-snackbar" id="sn">Snack</div>
  <div class="sm-toolbar" id="tb">Bar</div>
  <div class="sm-app-bar" id="ab">App</div>
  <a class="sm-nav-rail__link" id="nr" href="#">R</a>
  <a class="sm-drawer__link" id="nd" href="#">D</a>
</div>`);
check("M1 fine-pointer -3 checkbox/radio/switch shrink below 48px", await evaluate(`(() => { const h = (id) => parseFloat(getComputedStyle(document.getElementById(id)).minBlockSize); return h('cb') === 28 && h('rb') === 28 && h('sw') === 32; })()`));
check("M1 -3 banner/snackbar/toolbar/appbar/rail/drawer match contract", await evaluate(`(() => { const h = (id) => parseFloat(getComputedStyle(document.getElementById(id)).minBlockSize); return h('bn') === 36 && h('sn') === 36 && h('tb') === 40 && h('ab') === 48 && h('nr') === 40 && h('nd') === 36; })()`));

// M7 nested button-group inside toolbar: ArrowRight should only advance once.
await load(`<surface-toolbar><div role="toolbar"><button id="tb-a">A</button>
<surface-button-group data-sm-selection="single"><div class="sm-button-group">
<button class="sm-button-group__item" id="bg-1">1</button>
<button class="sm-button-group__item" id="bg-2">2</button>
<button class="sm-button-group__item" id="bg-3">3</button>
</div></surface-button-group><button id="tb-z">Z</button></div></surface-toolbar>`);
await evaluate(`document.getElementById('bg-1').focus(); true`);
await press("ArrowRight");
check("M7 toolbar honours defaultPrevented from nested button-group", (await evaluate(`document.activeElement.id`)) === "bg-2", `active=${await evaluate("document.activeElement.id")}`);

// L2 + L3: tooltip mouse click does not show; RTL centering aligns popup over trigger.
await load(`<div dir="rtl" style="padding:120px"><button id="before-rtb">b</button><surface-tooltip><span class="sm-tooltip sm-tooltip--plain" id="rtt"><span data-sm-tooltip-trigger><button id="rtb">i</button></span><span role="tooltip" id="rtp" class="sm-tooltip__popup" hidden>Tip</span></span></surface-tooltip></div>`);
await clickOn("#rtb");
check("L3 mouse click focus does not show tooltip", (await evaluate(`getComputedStyle(document.getElementById('rtp')).display`)) === "none");
await evaluate(`document.getElementById('before-rtb').focus(); true`);
await press("Tab");
check("L2 RTL tooltip centered over trigger", await evaluate(`(() => { const tr = document.getElementById('rtb').getBoundingClientRect(); const pr = document.getElementById('rtp').getBoundingClientRect(); return Math.abs((tr.left + tr.right)/2 - (pr.left + pr.right)/2) < 2; })()`));

// L4: scroll field 0 value, no min, float step.
await load(`<surface-scroll-field><div class="sm-scroll-field"><button type="button" id="sf-up" data-sm-scroll-step data-sm-step-dir="1">+</button><input class="sm-scroll-field__input" id="sf-in" value="0" step="0.1"></div></surface-scroll-field>`);
await clickOn("#sf-up");
await clickOn("#sf-up");
await clickOn("#sf-up");
check("L4 scroll-field 0 + 3*0.1 = 0.3 without NaN or float drift", (await evaluate(`document.getElementById('sf-in').value`)) === "0.3", await evaluate(`document.getElementById('sf-in').value`));

// L6: list inner action button does not toggle row selection.
await load(`<surface-list data-sm-selection="multiple"><ul class="sm-list"><li class="sm-list__item" id="li1" tabindex="0" aria-selected="false">Row <button type="button" id="li-act">Act</button></li></ul></surface-list>`);
await clickOn("#li-act");
check("L6 clicking inner list button does not select row", (await evaluate(`document.getElementById('li1').getAttribute('aria-selected')`)) === "false");

// L8: dialog cancel event closes focused open inner overlay first.
await load(`<surface-dialog data-sm-dialog-id="cdlg"><dialog class="sm-dialog" id="cdlg"><div class="sm-dialog__surface">
<surface-menu><div class="sm-menu"><span data-sm-menu-trigger><button id="cmt">M</button></span><ul role="menu" id="cml" hidden><li role="menuitem" id="cm1">One</li></ul></div></surface-menu>
</div></dialog></surface-dialog>`);
await evaluate(`document.getElementById('cdlg').showModal(); true`);
await clickOn("#cmt");
await evaluate(`document.getElementById('cm1').focus(); const ev = new Event('cancel', { cancelable: true }); document.getElementById('cdlg').dispatchEvent(ev); window.cancelPrevented = ev.defaultPrevented; true`);
check("L8 cancel closes focused inner menu and prevents dialog cancel", await evaluate(`window.cancelPrevented && document.getElementById('cml').hidden`));

// L10: button-group single-select clears disabled pre-selected item.
await load(`<surface-button-group data-sm-selection="single"><div class="sm-button-group">
<button type="button" class="sm-button-group__item sm-button-group__item--selected" id="bgd" disabled aria-pressed="true">Old</button>
<button type="button" class="sm-button-group__item" id="bge" aria-pressed="false">New</button>
</div></surface-button-group>`);
await clickOn("#bge");
check("L10 single-select clears disabled pre-selected item", await evaluate(`document.getElementById('bgd').getAttribute('aria-pressed') === 'false' && !document.getElementById('bgd').classList.contains('sm-button-group__item--selected') && document.getElementById('bge').getAttribute('aria-pressed') === 'true'`));

// R1a: search clear-button sibling focused while listbox open inside dialog -> 1st Escape closes listbox, keeps dialog open, focuses input.
await load(`<surface-dialog data-sm-dialog-id="r1s"><dialog class="sm-dialog" id="r1s"><div class="sm-dialog__surface">
<surface-search><div class="sm-search"><input class="sm-search__input" id="r1q" value="a" aria-expanded="false">
<button type="button" id="r1clr" data-sm-search-clear>x</button>
<ul role="listbox" id="r1lb" hidden><li role="option" id="r1o1">Apple</li></ul></div></surface-search>
</div></dialog></surface-dialog>`);
await evaluate(`document.getElementById('r1s').showModal(); document.getElementById('r1q').focus(); true`);
await press("Tab");
check("R1 search Tab to clear keeps listbox open", await evaluate(`document.activeElement.id === 'r1clr' && !document.getElementById('r1lb').hidden`), `active=${await evaluate("document.activeElement.id")}`);
await press("Escape");
check("R1 search clear-button Escape closes listbox only and focuses input", await evaluate(`document.getElementById('r1lb').hidden && !document.querySelector('.sm-search').classList.contains('sm-search--open') && document.getElementById('r1s').open && document.activeElement.id === 'r1q'`), `active=${await evaluate("document.activeElement.id")}`);

// R1b: docked date-picker toggle button focused while panel open inside dialog -> 1st Escape closes picker, keeps dialog open.
await load(`<surface-dialog data-sm-dialog-id="r1d"><dialog class="sm-dialog" id="r1d"><div class="sm-dialog__surface">
<surface-date-picker data-sm-picker-mode="docked"><div class="sm-date-picker sm-date-picker--docked">
<input type="date" data-sm-date-input id="r1din" value="2026-12-15">
<button type="button" id="r1dtog" data-sm-date-toggle aria-expanded="false">Cal</button>
<div class="sm-date-picker__panel" id="r1dpan" hidden><table role="grid"><tbody><tr><td role="gridcell"><button type="button" class="sm-date-picker__day" data-sm-date="2026-12-15" tabindex="0">15</button></td></tr></tbody></table></div>
</div></surface-date-picker></div></dialog></surface-dialog>`);
await evaluate(`document.getElementById('r1d').showModal(); true`);
await clickOn("#r1dtog");
await evaluate(`document.getElementById('r1din').focus(); true`);
await press("Escape");
check("R1 docked date-picker input Escape closes picker only", await evaluate(`document.getElementById('r1dpan').hidden && !document.querySelector('.sm-date-picker').classList.contains('sm-date-picker--open') && document.getElementById('r1d').open`));

// R1c: split-button leading action focused while menu open inside dialog -> 1st Escape closes menu, keeps dialog open.
await load(`<surface-dialog data-sm-dialog-id="r1p"><dialog class="sm-dialog" id="r1p"><div class="sm-dialog__surface">
<surface-split-button><div class="sm-split-button"><button type="button" class="sm-split-button__leading" id="r1lead">Save</button>
<button type="button" id="r1strig" data-sm-split-trigger>v</button>
<ul role="menu" id="r1sm" hidden><li role="menuitem" id="r1si">Save As</li></ul></div></surface-split-button>
</div></dialog></surface-dialog>`);
await evaluate(`document.getElementById('r1p').showModal(); true`);
await clickOn("#r1strig");
await evaluate(`document.getElementById('r1lead').focus(); true`);
await press("Escape");
check("R1 split-button leading Escape closes menu only", await evaluate(`document.getElementById('r1sm').hidden && !document.querySelector('.sm-split-button').classList.contains('sm-split-button--open') && document.getElementById('r1p').open`));

// R2: multi-select .sm-segmented inside toolbar counts as one stop targeting its tabindex="0" segment.
await load(`<surface-toolbar><div role="toolbar"><button id="r2a">A</button>
<surface-segmented-button><div class="sm-segmented" role="group">
<button type="button" class="sm-segmented__item" id="r2s1" tabindex="-1" aria-pressed="false">One</button>
<button type="button" class="sm-segmented__item sm-segmented__item--selected" id="r2s2" tabindex="0" aria-pressed="true">Two</button>
</div></surface-segmented-button><button id="r2b">B</button></div></surface-toolbar>`);
await evaluate(`document.getElementById('r2a').focus(); true`);
await press("ArrowRight");
const r2FromLeft = await evaluate(`document.activeElement.id`);
await evaluate(`document.getElementById('r2b').focus(); true`);
await press("ArrowLeft");
const r2FromRight = await evaluate(`document.activeElement.id`);
check("R2 toolbar treats multi-select .sm-segmented as one stop (r2s2)", r2FromLeft === "r2s2" && r2FromRight === "r2s2", `left=${r2FromLeft},right=${r2FromRight}`);

// #446: computed-style parity of the HTML slider, wavy progress and time input
// with the Canvas components and the tokens, in light and dark.
const SLIDER_SIZES = [
  ["extra-small", 16, 44, 8],
  ["small", 24, 44, 8],
  ["medium", 40, 52, 12],
  ["large", 56, 68, 16],
  ["extra-large", 96, 108, 28],
];
const resolveColor = (prop) =>
  `(() => { const e = document.createElement("i"); e.style.color = "var(${prop})"; document.body.append(e); const c = getComputedStyle(e).color; e.remove(); return c; })()`;
for (const scheme of ["light", "dark"]) {
  await send("Emulation.setEmulatedMedia", {
    features: [
      { name: "prefers-color-scheme", value: scheme },
      { name: "prefers-reduced-motion", value: "no-preference" },
    ],
  });
  await load(
    SLIDER_SIZES.map(
      ([size]) =>
        `<surface-slider><div class="sm-slider sm-slider--${size}" id="p446-${size}"><label class="sm-slider__label" for="s-${size}">V</label><div class="sm-slider__control"><div class="sm-slider__track-wrap"><input id="s-${size}" class="sm-slider__input" type="range" min="0" max="100" value="40"></div></div></div></surface-slider>`
    ).join("") +
      `<div id="wl" class="sm-progress sm-progress--linear sm-progress--wavy sm-progress--determinate" role="progressbar" aria-label="x" aria-valuenow="60"><progress class="sm-progress__native" max="100" value="60"></progress></div>
<div id="wi" class="sm-progress sm-progress--linear sm-progress--wavy sm-progress--indeterminate" role="progressbar" aria-label="x"><progress class="sm-progress__native" max="100"></progress><span class="sm-progress__bar"></span></div>
<surface-time-picker><div class="sm-time-picker sm-time-picker--input" id="tp"><div class="sm-time-picker__segments"><div class="sm-time-picker__field"><input class="sm-time-picker__segment" id="tseg" value="10"></div></div><input class="sm-time-picker__native" id="tnat" type="time" value="10:30"></div></surface-time-picker>`
  );
  const primary = await evaluate(resolveColor("--md-sys-color-primary"));
  const secondaryContainer = await evaluate(resolveColor("--md-sys-color-secondary-container"));
  for (const [size, track, handle, radius] of SLIDER_SIZES) {
    // Chrome does not resolve computed style for the slider's UA pseudo-elements,
    // so check the resolved tokens the pseudo rules read, plus the input box.
    const got = await evaluate(`(() => { const i = document.querySelector("#s-${size}");
      const r = getComputedStyle(document.querySelector("#p446-${size}"));
      const c = getComputedStyle(i);
      return { track: r.getPropertyValue("--sm-slider-track-h").trim(), handle: r.getPropertyValue("--sm-slider-handle-px").trim(),
        radius: r.getPropertyValue("--sm-slider-radius").trim(), box: c.height, appearance: c.appearance, accent: c.accentColor }; })()`);
    check(
      `P446 ${scheme} slider ${size} track/handle/radius match Canvas`,
      got.track === `${track}px` && got.handle === `${handle}px` && got.radius === `${radius}px` && got.box === `${handle}px` && got.appearance === "none",
      JSON.stringify(got)
    );
    check(`P446 ${scheme} slider ${size} uses primary`, got.accent === primary, `${got.accent} vs ${primary}`);
  }
  const wl = await evaluate(`(() => { const s = getComputedStyle(document.querySelector("#wl")); return { h: s.height, mask: s.maskImage || s.webkitMaskImage, bg: s.backgroundColor }; })()`);
  check(`P446 ${scheme} wavy linear is 10px with a wave mask`, wl.h === "10px" && /radial-gradient/.test(wl.mask), JSON.stringify(wl));
  check(`P446 ${scheme} wavy linear track uses secondary-container`, wl.bg === secondaryContainer, `${wl.bg} vs ${secondaryContainer}`);
  const anim = await evaluate(`getComputedStyle(document.querySelector("#wi")).animationName`);
  check(`P446 ${scheme} wavy indeterminate wave moves`, anim !== "none", anim);
  const tp = await evaluate(`(() => { const s = getComputedStyle(document.querySelector("#tseg")); const n = getComputedStyle(document.querySelector("#tnat"));
    const d = document.createElement("i"); d.style.fontSize = "var(--md-sys-typescale-display-medium-size)"; document.body.append(d); const ds = getComputedStyle(d).fontSize; d.remove();
    return { h: s.height, minH: s.minHeight, nh: n.minHeight, fs: s.fontSize, ds }; })()`);
  check(
    `P446 ${scheme} time input is 72px with Display Medium`,
    tp.minH === "72px" && tp.nh === "72px" && tp.fs === tp.ds,
    JSON.stringify(tp)
  );
}
await send("Emulation.setEmulatedMedia", {
  features: [{ name: "prefers-reduced-motion", value: "reduce" }],
});
await load(`<div id="wi" class="sm-progress sm-progress--linear sm-progress--wavy sm-progress--indeterminate" role="progressbar" aria-label="x"><progress class="sm-progress__native" max="100"></progress><span class="sm-progress__bar"></span></div>`);
check(
  "P446 wavy indeterminate is static with reduced motion",
  (await evaluate(`getComputedStyle(document.querySelector("#wi")).animationName`)) === "none" &&
    (await evaluate(`getComputedStyle(document.querySelector("#wi .sm-progress__bar")).animationName`)) === "none"
);
await send("Emulation.setEmulatedMedia", { features: [] });

// Issue 505, dialog: a dialog that the server renders open becomes modal.
await load(`<script>window.closes = 0; document.addEventListener("close", () => (window.closes += 1), true);</script>
<button id="sd-behind">Behind</button>
<surface-dialog data-sm-dialog-id="sd"><dialog class="sm-dialog" id="sd" open><div class="sm-dialog__surface">
<div class="sm-dialog__content"><p>Text</p></div><button id="sd-cancel" data-sm-dialog-close="cancel">Cancel</button></div></dialog></surface-dialog>
<button id="sd-open" data-sm-dialog-open="sd">Open</button>`);
const sd = (expr) => evaluate(`(() => { const d = document.getElementById("sd"); return ${expr}; })()`);
check("505 server-open dialog is modal and holds focus", await sd(`d.matches(":modal") && d.contains(document.activeElement)`));
check("505 upgrade fires no close event", (await evaluate(`window.closes`)) === 0);
check("505 page behind the modal dialog is inert", await evaluate(`(() => { const b = document.getElementById("sd-behind"); b.focus(); return document.activeElement !== b; })()`));
await press("Escape");
check("505 Escape closes the upgraded dialog once", (await sd(`!d.open`)) && (await evaluate(`window.closes`)) === 1);
await clickOn("#sd-open");
check("505 trigger opens it modal again", await sd(`d.matches(":modal")`));
await clickOn("#sd-cancel");
check("505 one click on a closer closes once", (await sd(`!d.open && d.returnValue === "cancel"`)) && (await evaluate(`window.closes`)) === 2);
check("505 focus returns to the trigger", (await evaluate(`document.activeElement.id`)) === "sd-open");

// The fade: sample frames until the dialog is gone.
const fade = async (reduced) => {
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: reduced ? "reduce" : "no-preference" }] });
  // Wait until the dialog is fully shown: a fade of the step before may still run.
  await evaluate(`(async () => {
    const d = document.getElementById("sd");
    d.showModal();
    await Promise.all(d.getAnimations({ subtree: true }).map((a) => a.finished.catch(() => {})));
    return true;
  })()`);
  return evaluate(`new Promise((resolve) => {
    const d = document.getElementById("sd");
    const seen = [];
    const step = () => {
      const style = getComputedStyle(d);
      if (style.display === "none") return resolve(seen);
      seen.push([Number(style.opacity), Number(getComputedStyle(d, "::backdrop").opacity)]);
      requestAnimationFrame(step);
    };
    d.close();
    step();
  })`);
};
const faded = await fade(false);
check("505 surface and backdrop fade out", faded.some(([a, b]) => a > 0 && a < 1 && b > 0 && b < 1), JSON.stringify(faded.slice(0, 4)));
const still = await fade(true);
check("505 no exit fade under reduced motion", still.length === 0, `${still.length} frames`);
await send("Emulation.setEmulatedMedia", { features: [] });

// Issue 505, tabs: arrow keys mirror in right-to-left, one Tab stop.
await load(`<div dir="rtl"><surface-tabs><div class="sm-tabs sm-tabs--primary"><div class="sm-tabs__list" role="tablist" aria-label="T">
<button class="sm-tabs__tab sm-tabs__tab--active" role="tab" id="rt1" aria-selected="true" tabindex="0"><span class="sm-tabs__content"><span class="sm-tabs__label">One</span></span></button>
<button class="sm-tabs__tab" role="tab" id="rt2" aria-selected="false" tabindex="-1"><span class="sm-tabs__content"><span class="sm-tabs__label">Two</span></span></button></div></div></surface-tabs></div>`);
await press("Tab");
await press("ArrowLeft");
check("505 ArrowLeft goes to the next tab in right-to-left", (await evaluate(`[document.activeElement.id, document.activeElement.getAttribute("aria-selected")].join()`)) === "rt2,true");
await clickOn("#rt1 .sm-tabs__label");
check("505 a click on the content selects the tab", (await evaluate(`document.getElementById("rt1").getAttribute("aria-selected")`)) === "true");

// Issue 505, list: the whole row is one target.
const row = (id, attrs, action) => `<li class="sm-list__item sm-list__item--two-line" id="${id}"${attrs}><div class="sm-list__row"><span class="sm-list__leading">L</span>${action}<span class="sm-list__trailing"><button type="button" id="${id}-more">More</button></span></div></li>`;
const act = (id, extra = "") => `<button type="button" class="sm-list__action" id="${id}-a"${extra}><span class="sm-list__text">Row</span></button>`;
await load(`<surface-list data-sm-selection="none"><ul class="sm-list sm-list--standard">${row("l1", "", act("l1", ' tabindex="0"'))}${row("l2", "", act("l2", ' tabindex="-1"'))}${row("l3", "", act("l3", " disabled"))}
<li class="sm-list__item" id="l4"><details class="sm-list__disclosure" id="l4-d"><summary class="sm-list__summary"><div class="sm-list__row"><span class="sm-list__leading" id="l4-lead">L</span>${act("l4", ' tabindex="-1"')}</div></summary><div class="sm-list__children">Child</div></details></li></ul></surface-list>
<surface-list data-sm-selection="multiple"><ul class="sm-list sm-list--standard" role="listbox">${row("s1", ' role="option" aria-selected="false"', act("s1"))}</ul></surface-list><button id="after-list">After</button>`);
await evaluate(`window.ran = {}; document.addEventListener("click", (e) => { const b = e.target.closest("button"); if (b) window.ran[b.id] = (window.ran[b.id] || 0) + 1; }, true); true`);
const runs = () => evaluate(`JSON.stringify(window.ran)`);
await clickOn("#l1 .sm-list__leading");
check("505 a click on the leading content runs the row action once", (await runs()) === `{"l1-a":1}`, await runs());
await evaluate(`window.ran = {}; true`);
await clickOn("#l1-more");
check("505 a trailing control runs only itself", (await runs()) === `{"l1-more":1}`, await runs());
await evaluate(`window.ran = {}; true`);
await clickOn("#l3 .sm-list__leading");
check("505 a disabled row does not activate", (await runs()) === `{}`, await runs());
await clickOn("#l4-lead");
check("505 a click beside the action still opens a disclosure row", await evaluate(`document.getElementById("l4-d").open`));
await clickOn("#s1 .sm-list__leading");
check("505 a click beside the action still selects a selectable row", (await evaluate(`document.getElementById("s1").getAttribute("aria-selected")`)) === "true");
await evaluate(`document.getElementById("l1-a").focus(); true`);
await press("Tab");
check("505 the larger hit area adds no Tab stop", (await evaluate(`document.activeElement.id`)) === "l1-more");

// Issue 508, list keys: ArrowLeft opens a row in right-to-left, ArrowRight closes
// it. The direction of the row counts, not that of the page.
const tree = (id) => `<surface-list data-sm-selection="none"><ul class="sm-list"><li class="sm-list__item"><details class="sm-list__disclosure" id="${id}-d"><summary class="sm-list__summary"><div class="sm-list__row"><button type="button" class="sm-list__action" id="${id}" tabindex="0">Row</button></div></summary><div class="sm-list__children">Child</div></details></li></ul></surface-list>`;
await load(`<div dir="rtl">${tree("kr")}<div dir="ltr">${tree("kl")}</div></div>${tree("pl")}<div dir="rtl">${tree("pr")}</div>`);
const openAfter = async (id, key) => {
  await evaluate(`document.getElementById("${id}").focus(); true`);
  await press(key);
  return evaluate(`document.getElementById("${id}-d").open`);
};
for (const [id, expand, collapse, where] of [
  ["kr", "ArrowLeft", "ArrowRight", "a right-to-left page"],
  ["kl", "ArrowRight", "ArrowLeft", "a left-to-right part of a right-to-left page"],
  ["pl", "ArrowRight", "ArrowLeft", "a left-to-right page"],
  ["pr", "ArrowLeft", "ArrowRight", "a right-to-left part of a left-to-right page"],
]) {
  check(`508 ${expand} expands a row in ${where}`, await openAfter(id, expand));
  check(`508 ${expand} keeps it open in ${where}`, await openAfter(id, expand));
  check(`508 ${collapse} collapses it in ${where}`, !(await openAfter(id, collapse)));
}

// Issue 508, time picker: the fields stay left-to-right, so ArrowRight still
// goes from the hour to the minute.
await load(`<div dir="rtl"><surface-time-picker><div class="sm-time-picker" data-sm-hour="9" data-sm-minute="30">
<input type="time" data-sm-time-native name="t" value="09:30"><div class="sm-time-picker__segments"><input data-sm-time-hour id="rh" value="09"><input data-sm-time-minute id="rm" value="30"></div></div></surface-time-picker></div>`);
await evaluate(`document.getElementById("rh").focus(); true`);
await press("ArrowRight");
check("508 ArrowRight goes from hour to minute in right-to-left", (await evaluate(`document.activeElement.id`)) === "rm");
check("508 the minute field is right of the hour field", await evaluate(`document.getElementById("rm").getBoundingClientRect().left > document.getElementById("rh").getBoundingClientRect().left`));


// Issue 509: the Tab order of lists, menus, split buttons, FAB menus, segmented
// buttons and button groups, on the markup that the Rust builders write (the
// Rust test tab_order_509 keeps the fixture equal to it).
const fixture = readFileSync(
  process.env.TAB_ORDER_FIXTURE ||
    new URL("../crates/surface-material-html/tests/fixtures/tab_order_509.html", import.meta.url),
  "utf8"
);
const family = Object.fromEntries(
  [...fixture.matchAll(/<section data-family="([^"]+)">(.*?)<\/section>/g)].map((m) => [m[1], m[2]])
);
const page = (body) => `<button id="before">before</button>${body}<button id="after">after</button>`;
/** The page as the server sends it: no script yet. */
const loadPlain = async (body) => {
  await send("Page.navigate", { url: "about:blank" });
  await sleep(100);
  await evaluate(`document.open(); document.write(${JSON.stringify(
    `<!doctype html><html><head><style>${css}</style></head><body>${page(body)}</body></html>`
  )}); document.close(); true`);
};
const upgrade = () => evaluate(`(() => { ${js}\n;defineSurfaceElements(); })(); true`);
const loadScripted = async (body) => {
  await loadPlain(body);
  await upgrade();
};
const WHERE = `((e) => e.dataset.key || e.id || (e.matches("[data-sm-fab-toggle]") ? "toggle" : e.closest("li")?.id) || e.tagName)`;
const focused = () => evaluate(`${WHERE}(document.activeElement)`);
/** The ids that Tab (or Shift+Tab) passes between the two outer buttons. */
const tabOrder = async (back = false) => {
  const [from, to] = back ? ["after", "before"] : ["before", "after"];
  await evaluate(`document.getElementById("${from}").focus(); true`);
  const seen = [];
  for (let i = 0; i < 40; i += 1) {
    await press("Tab", back ? 8 : 0);
    const at = await focused();
    if (at === to) break;
    seen.push(at);
  }
  return seen.join(" ");
};
const same = async (name, expected, back = false) => {
  const got = await tabOrder(back);
  check(name, got === expected, got === expected ? "" : `got "${got}", expected "${expected}"`);
};
const reverse = (order) => order.split(" ").reverse().join(" ");

// [family, without the script, with it, an item to focus before a late script,
// the order then]
const orders = [
  ["list-actions", "la-1 la-more la-2 la-4", "la-1 la-more", "la-4", "la-more la-4"],
  ["list-options", "ls-1 ls-2 ls-4", "ls-2", "ls-4", "ls-4"],
  ["menu", "mn-trigger mn-1 mn-2 mn-3", "mn-trigger mn-1", "mn-3", "mn-trigger mn-3"],
  ["split-button", "sp-leading sp-trailing sp-1 sp-2 sp-3", "sp-leading sp-trailing sp-1", "sp-3", "sp-leading sp-trailing sp-3"],
  ["fab-menu", "fm-1 fm-2 fm-3 toggle", "fm-1 toggle", "fm-3", "fm-3 toggle"],
  ["segmented-single", "sg-1 sg-2 sg-4", "sg-2", "sg-4", "sg-4"],
  ["segmented-multi", "sm-1 sm-2 sm-4", "sm-2", "sm-4", "sm-4"],
  ["button-group", "bg-1 bg-2 bg-3", "bg-2", "bg-3", "bg-3"],
];
for (const [name, plain, scripted, late, lateOrder] of orders) {
  await loadPlain(family[name]);
  await same(`509 ${name}: Tab without the script`, plain);
  await same(`509 ${name}: Shift+Tab without the script`, reverse(plain), true);

  await loadScripted(family[name]);
  await same(`509 ${name}: one stop with the script`, scripted);
  await loadScripted(family[name]);
  await same(`509 ${name}: one stop for Shift+Tab`, reverse(scripted), true);

  await loadPlain(family[name]);
  await evaluate(`[...document.querySelectorAll("a[href], button, li[tabindex]")].find((e) => ${WHERE}(e) === "${late}").focus(); true`);
  await upgrade();
  const kept = await focused();
  check(`509 ${name}: a late script keeps the focus`, kept === late, kept);
  await same(`509 ${name}: the focused item is the stop after a late script`, lateOrder);
}

// The application changes the items. One Tab stop stays.
const groups = [
  ["list-actions", ".sm-list__action", "la-1"],
  ["list-options", ".sm-list__item[tabindex], .sm-list__action", "ls-2"],
  ["menu", ".sm-menu__item", "mn-1"],
  ["split-button", ".sm-menu__item", "sp-1"],
  ["fab-menu", ".sm-fab-menu__action", "fm-1"],
  ["segmented-single", ".sm-segmented__item", "sg-2"],
  ["segmented-multi", ".sm-segmented__item", "sm-2"],
  ["button-group", ".sm-button-group__item", "bg-2"],
];
/** Helpers in the page. A new or replaced item is a copy of an enabled one, as
 * the server writes it: without a `tabindex` of the script. */
const helpers = (selector) => `
window.items = () => [...document.querySelectorAll(${JSON.stringify(selector)})];
window.unit = (item) => item.closest("li") || item;
window.named = (name) => items().find((e) => ${WHERE}(e) === name);
window.enabled = (e) => !e.disabled && e.getAttribute("aria-disabled") !== "true";
window.copy = (id) => {
  const from = items().filter(enabled).at(-1);
  const next = unit(from).cloneNode(true);
  const item = next.matches(${JSON.stringify(selector)}) ? next : next.querySelector(${JSON.stringify(selector)});
  if (item.matches("li")) item.setAttribute("tabindex", "0");
  else item.removeAttribute("tabindex");
  next.id = id;
  if (item.dataset.key || !next.matches("li")) item.dataset.key = id;
  return next;
};
true`;
for (const [name, selector, stop] of groups) {
  await loadScripted(family[name]);
  await evaluate(helpers(selector));
  const itemNames = () => evaluate(`items().map(${WHERE}).join(" ")`);
  const stops = async () => {
    const names = (await itemNames()).split(" ");
    return (await tabOrder()).split(" ").filter((at) => names.includes(at)).join(" ");
  };
  const stays = async (what, expected) => {
    const got = await stops();
    check(`509 ${name}: ${what}`, got === expected, got === expected ? "" : `stops "${got}", expected "${expected}"`);
  };
  // Tab closes a menu. Show it again after each walk.
  const reopen = () => evaluate(`document.querySelectorAll('[role="menu"]').forEach((m) => { m.hidden = false; }); true`);
  const change = async (what, script, expected) => {
    await reopen();
    await evaluate(script);
    await stays(what, expected);
  };
  await change("an item added at the end", `unit(items().at(-1)).after(copy("new-1")); true`, stop);
  await change("an item added at the start", `unit(items()[0]).before(copy("new-2")); true`, stop);
  await change(
    "a disabled stop moves to the first enabled item",
    `{ const e = named("${stop}"); if (e.matches("li")) { e.setAttribute("aria-disabled", "true"); e.setAttribute("aria-selected", "false"); } else if (e.matches("a")) { e.setAttribute("aria-disabled", "true"); e.removeAttribute("href"); } else { e.disabled = true; } } true`,
    "new-2"
  );
  await change("an enabled item does not take the stop", `{ const e = named("${stop}"); e.removeAttribute("aria-disabled"); e.disabled = false; } true`, "new-2");
  await change("a hidden stop moves on", `unit(named("new-2")).hidden = true; true`, stop);
  await change("a removed stop leaves one stop", `unit(named("${stop}")).remove(); true`, await evaluate(`(() => { const left = items().filter((e) => !unit(e).hidden && enabled(e) && ${WHERE}(e) !== "${stop}"); const chosen = left.find((e) => e.matches('[aria-selected="true"], [aria-checked="true"], [aria-pressed="true"]')); return ${WHERE}(chosen || left[0]); })()`));
  await change(
    "replaced items keep one stop",
    `{ const all = items().map((e) => unit(e)); all.forEach((u, i) => { const next = u.cloneNode(true); next.hidden = false; next.querySelectorAll("[tabindex]").forEach((e) => e.removeAttribute("tabindex")); if (!next.matches("li")) next.removeAttribute("tabindex"); else if (next.role === "option" && !next.querySelector(".sm-list__action")) next.setAttribute("tabindex", "0"); u.replaceWith(next); }); } true`,
    await evaluate(`(() => { const on = items().filter(enabled); const chosen = on.find((e) => e.matches('[aria-selected="true"], [aria-checked="true"], [aria-pressed="true"]')); return ${WHERE}(chosen || on[0]); })()`)
  );
  // Focus stays on the focused item when items change around it.
  await reopen();
  const at = await evaluate(`(() => { const e = items().filter(enabled).at(-1); e.focus(); return ${WHERE}(e); })()`);
  await evaluate(`unit(items()[0]).before(copy("new-3")); true`);
  await sleep(20);
  check(`509 ${name}: the focused item keeps its focus`, (await focused()) === at, await focused());
  await stays("the focused item is the stop", at);
  // The observer settles: it does not answer its own writes.
  await evaluate(`window.writes = 0; new MutationObserver((r) => { writes += r.length; }).observe(document.body, { subtree: true, attributes: true }); unit(items()[0]).before(copy("new-4")); true`);
  await sleep(100);
  const writes = await evaluate(`writes`);
  await sleep(100);
  check(`509 ${name}: no loop`, writes <= 2 && (await evaluate(`writes`)) === writes, `writes=${await evaluate("writes")}`);
  // Out of the page, the element stops watching.
  await evaluate(`(() => { const item = items()[0]; const host = item.closest("surface-list, surface-menu, surface-split-button, surface-fab-menu, surface-segmented-button, surface-button-group"); host.remove(); window.extra = item.cloneNode(true); extra.removeAttribute("tabindex"); item.after(extra); return true; })()`);
  await sleep(50);
  check(`509 ${name}: no watching after removal`, (await evaluate(`extra.getAttribute("tabindex")`)) === null);
}

// Groups in a toolbar share its one stop, also after a change.
const inner = (name) => family[name];
await loadScripted(`<surface-toolbar><div role="toolbar" aria-label="T"><button type="button" id="tb">Bold</button>${inner("segmented-single")}${inner("button-group")}</div></surface-toolbar>`);
await same("509 toolbar with groups: one stop", "tb");
await evaluate(`{ const last = document.getElementById("sg-4"); const extra = last.cloneNode(true); extra.id = "sg-5"; last.after(extra); } true`);
await same("509 toolbar with groups: one stop after a change", "tb");

// A group with no enabled item has no stop, until one is enabled.
await loadScripted(family["segmented-single"]);
await evaluate(`document.querySelectorAll(".sm-segmented__item").forEach((e) => { e.disabled = true; }); true`);
await same("509 a group with all items disabled has no stop", "");
await evaluate(`document.getElementById("sg-4").disabled = false; true`);
await same("509 the first enabled item takes the stop", "sg-4");

// A list in a disclosure row belongs to the list around it.
const rowOf = (id, more = "") => `<li class="sm-list__item" id="${id}"><div class="sm-list__row"><button type="button" class="sm-list__action" id="${id}-a">${id}</button></div>${more}</li>`;
const listOf = (rows) => `<surface-list data-sm-selection="none"><ul class="sm-list">${rows}</ul></surface-list>`;
await loadScripted(listOf(`<li class="sm-list__item" id="d"><details class="sm-list__disclosure" id="dd" open><summary class="sm-list__summary"><div class="sm-list__row"><button type="button" class="sm-list__action" id="d-a">d</button></div></summary><div class="sm-list__children">${listOf(rowOf("n1") + rowOf("n2"))}</div></details></li>${rowOf("e")}`));
const rowStops = async () => (await tabOrder()).split(" ").filter((at) => at.endsWith("-a")).join(" ");
check("509 a nested list shares the one stop", (await rowStops()) === "d-a", await rowStops());
await evaluate(`document.getElementById("d-a").focus(); true`);
await press("ArrowDown");
await evaluate(`document.getElementById("dd").open = false; true`);
await sleep(20);
check("509 closing a disclosure moves the stop out of it", (await rowStops()) === "d-a", await rowStops());

// Closed menus: without the script nothing inside gets a stop.
for (const [name, order] of [
  ["menu-closed", "mn-trigger"],
  ["split-button-closed", "sp-leading sp-trailing"],
  ["fab-menu-closed", "toggle"],
]) {
  await loadPlain(family[name]);
  await same(`509 ${name}: nothing inside is a Tab stop without the script`, order);
}

// A menu starts on its first enabled item, also when a later one is checked.
await loadPlain(family["menu"]);
await evaluate(`{ const e = document.querySelector('[data-key="mn-3"]'); e.setAttribute("role", "menuitemcheckbox"); e.setAttribute("aria-checked", "true"); } true`);
await upgrade();
await same("509 a menu with a later checked item starts on the first", "mn-trigger mn-1");

// ArrowDown does not move into a closed disclosure.
await loadScripted(listOf(`<li class="sm-list__item" id="c"><details class="sm-list__disclosure" id="cd"><summary class="sm-list__summary"><div class="sm-list__row"><button type="button" class="sm-list__action" id="c-a">c</button></div></summary><div class="sm-list__children">${listOf(rowOf("h1"))}</div></details></li>${rowOf("f")}`));
await evaluate(`document.getElementById("c-a").focus(); true`);
await press("ArrowDown");
check("509 ArrowDown skips the rows of a closed disclosure", (await focused()) === "f-a", await focused());
await same("509 the stop follows it", "c f-a");

// Search: the input is the one stop of the combobox with the script.
await loadPlain(family["search"]);
await same("509 search: Tab reaches each suggestion without the script", "se-input se-1 se-2");
await loadScripted(family["search"]);
await same("509 search: one stop with the script", "se-input");
await loadPlain(family["search"]);
await evaluate(`document.querySelector(".sm-search__option-link").focus(); true`);
await upgrade();
check("509 search: a late script keeps the focus", (await focused()) === "se-1", await focused());
await same("509 search: one stop after a late script", "se-input");
await evaluate(`{ const list = document.querySelector(".sm-search__list"); list.replaceChildren(...[...list.children].map((li) => { const next = li.cloneNode(true); next.querySelector("a, button").removeAttribute("tabindex"); return next; })); } true`);
await same("509 search: one stop after the suggestions are replaced", "se-input");

// A server-open dialog is modal at once and focuses the stop of its group: on
// the first load, and when the application inserts it later.
const openDialog = (body) => `<surface-dialog data-sm-dialog-id="od"><dialog class="sm-dialog" id="od" open><div class="sm-dialog__surface">${body}</div></dialog></surface-dialog>`;
const collectErrors = () => evaluate(`window.errors = []; window.onerror = (message) => { window.errors.push(String(message)); }; true`);
const noErrors = async (name) => {
  await sleep(20);
  const errors = await evaluate(`window.errors.join("; ")`);
  check(`509 ${name}: no error`, errors === "", errors);
};
const dialogOnLoad = async (body) => {
  await loadPlain(openDialog(body));
  await collectErrors();
  await upgrade();
};
const insertDialog = async (body, then = "") => {
  await loadScripted("");
  await collectErrors();
  await evaluate(`document.getElementById("before").after(document.createRange().createContextualFragment(${JSON.stringify(openDialog(body))})); ${then} true`);
};
// Read in the task that made the dialog: modal, the application may call
// showModal(), and the page behind takes no focus.
const MODAL_NOW = `(() => { const d = document.getElementById("od"); const modal = d.matches(":modal");
  let threw = ""; try { d.showModal(); } catch (e) { threw = e.name; }
  const behind = document.getElementById("before"); behind.focus();
  return [modal, threw, document.activeElement === behind].join(); })()`;
const isModalNow = (name, got) => check(`509 ${name}: modal in the same task`, got === "true,,false", got);
for (const [name, stop] of [["segmented-single", "sg-2"], ["list-options", "ls-2"], ["button-group", "bg-2"]]) {
  await dialogOnLoad(family[name]);
  check(`509 dialog on load: ${name} focuses the stop`, (await focused()) === stop, await focused());
  await noErrors(`dialog on load, ${name}`);

  await loadPlain(openDialog(family[name]));
  await collectErrors();
  isModalNow(`dialog on load, ${name}`, await evaluate(`(() => { ${js}\n;defineSurfaceElements(); return ${MODAL_NOW}; })()`));
  await noErrors(`dialog on load, ${name}, read at once`);

  await insertDialog(family[name]);
  check(`509 inserted dialog: ${name} focuses the stop`, (await focused()) === stop, await focused());
  check(`509 inserted dialog: ${name} is modal`, await evaluate(`document.getElementById("od").matches(":modal")`));
  await noErrors(`inserted dialog, ${name}`);

  await loadScripted("");
  await collectErrors();
  isModalNow(
    `inserted dialog, ${name}`,
    await evaluate(`document.getElementById("before").after(document.createRange().createContextualFragment(${JSON.stringify(openDialog(family[name]))})); ${MODAL_NOW}`)
  );
  await noErrors(`inserted dialog, ${name}, read at once`);
}
await insertDialog(family["segmented-single"], `document.getElementById("sg-4").focus();`);
check("509 inserted dialog keeps the focus that the application set", (await focused()) === "sg-4" && (await evaluate(`document.getElementById("od").matches(":modal")`)), await focused());
await noErrors("inserted dialog with the focus of the application");

await loadPlain(openDialog(family["segmented-single"]));
await collectErrors();
await evaluate(`document.getElementById("sg-4").focus(); true`);
await upgrade();
check("509 a late script keeps the focus in a server-open dialog", (await focused()) === "sg-4", await focused());
await noErrors("late script in a server-open dialog");

await insertDialog(family["segmented-single"], `document.getElementById("od").removeAttribute("open");`);
check("509 a dialog closed in the same task stays closed", !(await evaluate(`document.getElementById("od").open`)));
await noErrors("dialog closed in the same task");

await insertDialog(family["segmented-single"], `window.gone = document.getElementById("od"); gone.closest("surface-dialog").remove();`);
check(
  "509 a dialog removed before the microtask keeps open and takes no focus",
  await evaluate(`gone.hasAttribute("open") && !gone.contains(document.activeElement)`)
);
await noErrors("dialog removed before the microtask");

// With no control, the focus that the browser chose stays in the dialog.
await dialogOnLoad(`<div class="sm-dialog__content">${"<p>Text</p>".repeat(80)}</div>`);
check("509 a server-open dialog with text only holds the focus", await evaluate(`document.getElementById("od").contains(document.activeElement)`), await focused());
await noErrors("dialog with text only");
// A long text before the actions: the first action gets the focus.
await insertDialog(`<div class="sm-dialog__content">${"<p>Text</p>".repeat(80)}</div><button id="od-ok">OK</button>`);
check("509 a server-open dialog with a long text focuses the action", (await focused()) === "od-ok", await focused());
await noErrors("dialog with a long text");

// Issue 509: today, the month and the year selection of the date picker.
await datePickerChecks({ check, js, css, send, evaluate, press, mouse, center, clickAt, clickOn });

// Issue 547: the fields and the native input of the time picker.
await timePickerChecks({ check, js, css, send, evaluate, press, clickOn, mouse });

// Issue 561: a framework that tracks a value hears what the user picks.
await valueWriteChecks({ check, js, css, send, evaluate, press, clickOn, clickAt });
await replacedContainerChecks({ check, js, css, send, evaluate, press, mouse, center });

// Issue 509, item 11: the row keys and the grid of the table.
await tableGridChecks({ check, js, css, send, evaluate, press, mouse, center, clickOn });

// Issue 542: a button of a plain server page that sends no form.
await scriptActionChecks({ check, js, css, send, evaluate });

// Issue 509, item 12: the close button of the FAB menu.
await fabCloseChecks({ check, family, loadPlain, loadScripted, upgrade, send, evaluate, press, clickOn });

// Issue 444: adaptive rail and bottom bar recipe in app_scaffold.
await adaptiveNavigationChecks({ check, js, css });

console.log(results.join("\n"));
await close();
process.exit(results.some((r) => r.startsWith("FAIL")) ? 1 : 0);
