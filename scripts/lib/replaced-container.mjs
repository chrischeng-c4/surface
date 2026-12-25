// Issue 549: an application replaces the part inside an element, as htmx does.
// The keys, the one Tab stop and the focus of an overlay stay, and nothing
// grows. Part of elements-js-probe.mjs.
import { readFileSync } from "node:fs";
import { sleep } from "./cdp.mjs";

const markup = (file, attribute) => {
  const html = readFileSync(
    new URL(`../../crates/surface-material-html/tests/fixtures/${file}`, import.meta.url),
    "utf8"
  );
  const sections = html.matchAll(new RegExp(`<section ${attribute}="([^"]+)">(.*?)</section>\\n`, "g"));
  return Object.fromEntries([...sections].map((m) => [m[1], m[2]]));
};
const families = markup("tab_order_509.html", "data-family");
const cases = { ...families, ...markup("replaced_container_549.html", "data-case") };

const STOPS = `[...host.querySelectorAll("a[href], button, li, input, .sm-carousel__item")].filter((e) => e.tabIndex >= 0 && e.checkVisibility()).length`;
const byId = (id) => `document.getElementById("${id}")`;
const focus = (id) => `${byId(id)}.focus()`;

// name, the part with the `id`, other parts that hold listeners, a first step,
// keys (or a script in parentheses), what to read after each, and the result of
// a page where nothing was replaced.
const elements = [
  ["list-actions", "#la", [], `host.querySelector("#la-1 .sm-list__action").focus()`, ["ArrowDown", "End", "Home"], STOPS, "la-1:2 la-2:2 la-4:2 la-1:2"],
  ["list-options", "#ls", [], focus("ls-2"), ["ArrowDown", "Home", "Enter"], STOPS, "ls-2:1 ls-4:1 ls-1:1 ls-1:1"],
  ["menu-closed", "#mn", ["[role=menu]", "[data-sm-menu-trigger]", "#mn-trigger"], focus("mn-trigger"), ["ArrowDown", "End", "Home", "Escape"], STOPS, "mn-trigger:1 mn-1:2 mn-3:2 mn-1:2 mn-trigger:1"],
  ["split-button-closed", "#sp", ["[role=menu]", "[data-sm-split-trigger]"], focus("sp-trailing"), ["ArrowDown", "End", "Escape"], STOPS, "sp-trailing:2 sp-1:3 sp-3:3 sp-trailing:2"],
  ["fab-menu-closed", "#fm", ["[role=menu]", "[data-sm-fab-toggle]"], `host.querySelector("[data-sm-fab-toggle]").focus()`, ["ArrowDown", "End", "Escape"], `host.querySelector("[data-sm-fab-toggle]").getAttribute("aria-label") + host.querySelector("[data-sm-fab-toggle]").getAttribute("aria-expanded")`, "toggle:Createfalse fm-1:Createtrue fm-3:Createtrue toggle:Createfalse"],
  ["segmented-single", "#sg", [], focus("sg-2"), ["ArrowRight", "Home"], STOPS, "sg-2:1 sg-4:1 sg-1:1"],
  ["segmented-multi", "#sm", [], focus("sm-2"), ["ArrowRight", "Home"], STOPS, "sm-2:1 sm-4:1 sm-1:1"],
  ["button-group", "#bg", [], focus("bg-2"), ["ArrowRight", "Home"], STOPS, "bg-2:1 bg-3:1 bg-1:1"],
  ["search", "#se", ["[role=listbox]", ".sm-search__input", "[data-sm-search-clear]"], `host.querySelector(".sm-search__input").focus()`, ["ArrowDown", "ArrowDown", "Escape"], `host.querySelector(".sm-search__input").getAttribute("aria-activedescendant") + host.querySelector("[role=listbox]").hidden + ${STOPS}`, null],
  ["button", "#bt", [], focus("bt"), [`(document.activeElement.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })))`], `/pressing/.test(document.activeElement.className)`, "bt:false bt:true"],
  ["icon-button", "#ib", [], focus("ib"), [`(document.activeElement.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })))`], `/pressing/.test(document.activeElement.className)`, "ib:false ib:true"],
  ["card", "#cd", [], focus("cd"), [`(document.activeElement.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })))`], `/pressing/.test(document.activeElement.className)`, "cd:false cd:true"],
  ["text-field", ".sm-text-field", ["#tf", "[data-sm-counter]", ".sm-text-field__face"], focus("tf"), ["d", "e"], `host.querySelector("[data-sm-counter]").textContent`, "tf:0/20 tf:1/20 tf:2/20"],
  ["checkbox", ".sm-checkbox", ["#cb"], focus("cb"), ["Space"], `${byId("cb")}.indeterminate`, "cb:true cb:false"],
  ["slider", ".sm-slider", ["#sl", ".sm-slider__bubble"], focus("sl"), ["ArrowRight", "End"], `host.querySelector("output").textContent`, "sl:40 percent sl:41 percent sl:100 percent"],
  ["tabs", "#tb", ["[role=tablist]"], focus("tb-tab-tb-1"), ["ArrowRight", "ArrowRight", "Home"], `[...host.querySelectorAll("[role=tabpanel]")].map((e) => Number(!e.hidden)).join("") + ${STOPS}`, null],
  ["toolbar", "#tl", [".sm-toolbar-wrap"], focus("tl-1"), ["ArrowRight", "End", "Home"], STOPS, "tl-1:1 tl-2:1 tl-3:1 tl-1:1"],
  ["carousel", "#cr", [".sm-carousel__track", "[data-sm-carousel-prev]", "[data-sm-carousel-next]"], focus("cr-1"), ["ArrowRight", `(host.querySelector("[data-sm-carousel-next]").click())`, `(host.querySelector("[data-sm-carousel-prev]").click())`], `host.querySelector('.sm-carousel__item[tabindex="0"]').id`, "cr-1:cr-1 cr-2:cr-2 cr-2:cr-3 cr-2:cr-2"],
  ["table", "#ta", ["[data-sm-select-all]", "#ta-all"], focus("ta-all"), ["Space", `(${byId("ta-c1")}.click())`], `[${byId("ta-all")}.indeterminate, ${byId("ta-c1")}.checked, ${byId("ta-c2")}.checked].map(Number).join("")`, "ta-all:000 ta-all:011 ta-all:101"],
  ["table-grid", "#tg", ["table", "tbody"], focus("tg-all"), ["ArrowDown", "ArrowRight", "Space"], `host.querySelector("table").getAttribute("role") + [...host.querySelectorAll("th, td, input")].filter((e) => e.tabIndex >= 0).length + Number(${byId("tg-c1")}.checked)`, "tg-all:grid10 tg-c1:grid10 TD:grid10 TD:grid11"],
  ["tooltip", "#tt", ["[role=tooltip]", "[data-sm-tooltip-trigger]", "#tt-b"], `${byId("open")}.focus()`, ["Tab", "Escape"], `${byId("tt-tip")}.hidden + (${byId("tt-b")}.getAttribute("aria-describedby") || "")`, "open:truett-tip tt-b:falsett-tip tt-b:truett-tip"],
  ["dialog", "#dg", [".sm-dialog__surface", ".sm-dialog__content"], `${byId("open")}.focus(); ${byId("open")}.click()`, ["Escape"], `${byId("dg")}.matches(":modal")`, "dg-name:true open:false"],
  ["sheet", "#sh", [".sm-sheet__surface"], `${byId("open")}.focus(); ${byId("open")}.click()`, ["Escape"], `${byId("sh")}.matches(":modal")`, null],
  ["sheet-standard", "#st", [".sm-sheet__surface"], `host.querySelector(".sm-sheet__close").focus()`, ["Enter"], `${byId("st")}.hidden`, null],
  ["drawer", "#dr", [".sm-drawer__panel"], `${byId("open")}.focus(); ${byId("open")}.click()`, ["Escape"], `${byId("dr")}.matches(":modal")`, "dr-2:true open:false"],
  ["snackbar", "#sb", [], `host.querySelector("button").focus()`, ["Enter"], `${byId("sb")}.hidden`, null],
];
const OPENER = { dialog: `data-sm-dialog-open="dg"`, sheet: `data-sm-sheet-open="sh"`, drawer: `data-sm-drawer-toggle="dr"` };

/** Counts what stays alive, and how often each element starts. */
const COUNTERS = `
window.live = { listeners: 0, observers: new Set() };
const add = EventTarget.prototype.addEventListener;
EventTarget.prototype.addEventListener = function (type, run, options) {
  const signal = options && options.signal;
  if (this instanceof AbortSignal) return add.call(this, type, run, options);
  if (!signal || !signal.aborted) {
    if (signal || this === document || this === window) live.listeners += 1;
    if (signal) add.call(signal, "abort", () => (live.listeners -= 1), { once: true });
  }
  return add.call(this, type, run, options);
};
for (const Kind of [MutationObserver, ResizeObserver]) {
  const { observe, disconnect } = Kind.prototype;
  Kind.prototype.observe = function (...a) { live.observers.add(this); return observe.apply(this, a); };
  Kind.prototype.disconnect = function () { live.observers.delete(this); return disconnect.call(this); };
}
window.alive = () => [live.listeners, live.observers.size, document.adoptedStyleSheets.length].join();`;

export const replacedContainerChecks = async ({ check, js, css, send, evaluate, press, mouse, center }) => {
  const is = (name, got, want) =>
    check(`549 ${name}`, got === want, got === want ? "" : `got ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`);

  const load = async (name, body = cases[name]) => {
    await send("Page.navigate", { url: "about:blank" });
    await sleep(30);
    const html = `<!doctype html><html lang="en"><head><style>${css}</style></head><body><button id="before">before</button><button id="open" ${OPENER[name] || ""}>open</button>${body}<button id="after">after</button></body></html>`;
    await evaluate(`document.open(); document.write(${JSON.stringify(html)}); document.close();
      addEventListener("click", (e) => { if (e.target.closest("a")) e.preventDefault(); });
      window.host = document.getElementById("open").nextElementSibling;
      window.server = document.createElement("template");
      server.innerHTML = ${JSON.stringify(body)};
      window.fresh = (selector) => server.content.firstElementChild.querySelector(selector).cloneNode(true);
      window.swap = (selector) => host.querySelector(selector).replaceWith(fresh(selector));
      window.swapHost = () => { host.innerHTML = server.content.firstElementChild.innerHTML; };
      window.at = () => { const e = document.activeElement; return e.dataset.key || e.id || (e.matches("[data-sm-fab-toggle]") ? "toggle" : e.closest("li")?.id) || (e.matches("td, th") ? e.tagName : e.className.split(" ")[0]) || e.tagName; };
      true`);
    await evaluate(`(() => { ${COUNTERS} ${js}\n;defineSurfaceElements();
      window.starts = [];
      for (const Kind of SURFACE_ELEMENT_REGISTRY.values()) {
        const mount = Kind.prototype.mount;
        Kind.prototype.mount = function (...a) { starts.push(this); return mount.apply(this, a); };
      }
      window.startsOf = (el) => starts.filter((e) => e === el).length;
    })(); true`);
    await sleep(30);
  };

  const trace = async (start, keys, read) => {
    const seen = [];
    const look = async () => seen.push(await evaluate(`at() + ":" + (${read})`));
    await evaluate(`${start}; true`);
    await look();
    for (const key of keys) {
      if (key.startsWith("(")) await evaluate(`${key}; true`);
      else await press(key);
      await look();
    }
    return seen.join(" ");
  };

  for (const [name, container, parts, start, keys, read, expected] of elements) {
    await load(name);
    const right = await trace(start, keys, read);
    if (expected === null) check(`549 ${name}: works without a replacement`, new Set(right.split(" ")).size > 1, right);
    else is(`${name}: works without a replacement`, right, expected);
    is(`${name}: its own changes do not start it again`, await evaluate("startsOf(host)"), 0);

    const ways = [["the part with the id", `swap("${container}")`], ["the innerHTML of the host", "swapHost()"], ...parts.map((p) => [p, `swap("${p}")`])];
    for (const [way, run] of ways) {
      await load(name);
      await evaluate(`${run}; true`);
      await sleep(20);
      is(`${name}: works after a new ${way}`, await trace(start, keys, read), right);
      if (!parts.includes(way)) is(`${name}: starts once for a new ${way}`, await evaluate("startsOf(host)"), 1);
    }

    // Nothing grows. The first replacement may add what the later ones keep.
    await load(name);
    const [before, after, again] = await evaluate(`(async () => {
      const round = async (i) => { i % 2 ? swapHost() : swap("${container}"); await Promise.resolve(); await Promise.resolve(); };
      await round(0); await round(1);
      const before = alive();
      starts.length = 0;
      for (let i = 0; i < 1000; i += 1) await round(i);
      return [before, alive(), startsOf(host)];
    })()`);
    is(`${name}: nothing grows in 1000 replacements`, after, before);
    is(`${name}: 1000 replacements start it 1000 times`, again, 1000);
  }

  // Changes that are not a new part.
  for (const [name, change] of [
    ["list-actions", `host.querySelector("li").remove()`],
    ["menu", `host.querySelector("[role=menu]").append(host.querySelector(".sm-menu__item").cloneNode(true))`],
    ["dialog", `host.querySelector(".sm-dialog__body").innerHTML = "<p>New</p>"`],
    ["tabs", `host.querySelector("[role=tabpanel]").innerHTML = "<p>New</p>"`],
    ["table", `host.querySelector("tbody").innerHTML = ""`],
  ]) {
    await load(name);
    await evaluate(`${change}; true`);
    await sleep(20);
    is(`${name}: a change of its content does not start it again`, await evaluate("startsOf(host)"), 0);
  }

  // The focus. New ids, so that the rule and not the `id` finds the control.
  const renamed = (html) => html.replace(/ (id|data-key)="(?!dg"|sh"|dr"|mn"|sp"|fm")([^"]+)"/g, ' $1="new-$2"');
  const focusAfter = async (name, before, change, { rename = true, body = cases[name] } = {}) => {
    await load(name, body);
    await evaluate(`${before}; true`);
    await sleep(30);
    if (rename) await evaluate(`server.innerHTML = ${JSON.stringify(renamed(body))}; true`);
    await evaluate(`${change}; true`);
    await sleep(60);
    return evaluate("at()");
  };
  const openIt = `${byId("open")}.focus(); ${byId("open")}.click()`;
  const asOpen = `server.content.querySelector("dialog").setAttribute("open", "")`;
  const overlay = [
    ["dialog", "dg-ok", "new-dg-name", ".sm-dialog__content", ".sm-dialog__surface"],
    ["sheet", "sh-ok", "sm-sheet__close", ".sm-sheet__body", ".sm-sheet__surface"],
    ["drawer", "dr-1", "new-dr-2", ".sm-drawer__content", ".sm-drawer__panel"],
  ];
  for (const [name, last, first, content, surface] of overlay) {
    const inside = `${openIt}; ${byId(last)}.focus()`;
    is(`focus ${name}: new content, still open`, await focusAfter(name, inside, `swap("${surface}")`), first);
    is(`focus ${name}: new content with the same id`, await focusAfter(name, inside, `swap("${surface}")`, { rename: false }), last);
    is(`focus ${name}: replaced and closed`, await focusAfter(name, inside, "swapHost()"), "open");
    is(`focus ${name}: replaced and open`, await focusAfter(name, inside, `${asOpen}; swapHost()`), first);
    check(`549 focus ${name}: the new one is modal`, await evaluate(`host.querySelector("dialog").matches(":modal")`));
    await press("Escape");
    is(`focus ${name}: then Escape goes to the control that opened it`, await evaluate("at()"), "open");
    is(`focus ${name}: the application's focus stays`, await focusAfter(name, inside, `swap("${surface}"); host.querySelector("button:not(.sm-sheet__handle-wrap), a").id = "mine"; ${byId("mine")}.focus()`), "mine");
    check(`549 focus ${name}: a closed one takes no focus`, (await focusAfter(name, `${byId("before")}.focus()`, "swapHost()")) === "before");
    await load(name);
    await evaluate(`${openIt}; host.querySelector("${content}").innerHTML = ""; true`);
    await sleep(40);
    check(`549 focus ${name}: stays inside when the content is empty`, await evaluate(`host.querySelector("dialog").contains(document.activeElement)`), await evaluate("at()"));
  }

  const menus = [
    ["menu", "mn-3", "new-mn-1", "new-mn-trigger"],
    ["split-button", "sp-3", "new-sp-1", "new-sp-trailing"],
    ["fab-menu", "fm-3", "new-fm-1", "toggle"],
  ];
  for (const [name, last, first, trigger] of menus) {
    const inside = `host.querySelector('[data-key="${last}"]').focus()`;
    is(`focus ${name}: new items`, await focusAfter(name, inside, `host.querySelector("[role=menu]").innerHTML = fresh("[role=menu]").innerHTML`), first);
    is(`focus ${name}: replaced and open`, await focusAfter(name, inside, "swapHost()"), first);
    await press("Escape");
    is(`focus ${name}: then Escape goes to the trigger`, await evaluate("at()"), trigger);
    is(
      `focus ${name}: replaced and closed`,
      await focusAfter(name, inside, `server.innerHTML = ${JSON.stringify(renamed(cases[`${name}-closed`]))}; swapHost()`),
      trigger
    );
    is(`focus ${name}: outside stays outside`, await focusAfter(name, `${byId("before")}.focus()`, "swapHost()"), "before");
  }

  // Only a part is replaced: what the other parts say follows it.
  is("focus menu: an open menu closes with a new closed list", await focusAfter("menu", `host.querySelector('[data-key="mn-3"]').focus()`,
    `const list = fresh("[role=menu]"); list.hidden = true; host.querySelector("[role=menu]").replaceWith(list)`), "mn-trigger");
  is("menu: the trigger and the class follow the new list", await evaluate(`host.querySelector("#mn-trigger").getAttribute("aria-expanded") + host.querySelector("#mn").classList.contains("sm-menu--open")`), "falsefalse");
  await load("fab-menu-closed");
  await evaluate(`host.querySelector("[data-sm-fab-toggle]").click(); swap("[data-sm-fab-toggle]"); true`);
  await sleep(20);
  is("fab-menu: a new toggle has the state and icon of the open menu", await evaluate(`host.querySelector("[data-sm-fab-toggle]").getAttribute("aria-label") + host.querySelector("[data-sm-fab-toggle]").getAttribute("aria-expanded") + host.querySelector(".sm-fab-menu__icon-close").hidden`), "Createtruefalse");
  await load("search");
  await evaluate(`host.querySelector(".sm-search__input").focus(); true`);
  await press("ArrowDown");
  await evaluate(`const list = fresh("[role=listbox]"); list.hidden = true; host.querySelector("[role=listbox]").replaceWith(list); true`);
  await sleep(20);
  is("search: the input follows a new closed list", await evaluate(`(() => { const i = host.querySelector(".sm-search__input"); return [i.getAttribute("aria-expanded"), i.getAttribute("aria-activedescendant"), host.querySelector(".sm-search").classList.contains("sm-search--open")].join(); })()`), "false,,false");

  // A tooltip that was open for a trigger that is gone.
  await load("tooltip");
  await evaluate(`document.getElementById("open").focus(); true`);
  await press("Tab");
  is("tooltip: open", await evaluate(`${byId("tt-tip")}.hidden`), false);
  await evaluate(`swap("[data-sm-tooltip-trigger]"); true`);
  await sleep(100);
  is("tooltip: closes when its trigger is replaced", await evaluate(`${byId("tt-tip")}.hidden`), true);

  await load("snackbar");
  await sleep(250);
  await evaluate(`swapHost(); true`);
  await sleep(250);
  is("snackbar: a new one starts its time again", await evaluate(`${byId("sb")}.hidden`), false);
  await sleep(300);
  is("snackbar: a new one closes by itself", await evaluate(`${byId("sb")}.hidden`), true);

  await load("carousel");
  await evaluate(`${focus("cr-1")}; true`);
  await press("ArrowRight");
  await evaluate(`swap("[data-sm-carousel-next]"); true`);
  await sleep(20);
  await evaluate(`host.querySelector("[data-sm-carousel-next]").click(); true`);
  is("carousel: a new button steps from the present slide", await evaluate(`host.querySelector('.sm-carousel__item[tabindex="0"]').id`), "cr-3");

  // A menu in a dialog: the menu decides, not the dialog.
  const nested = cases.dialog.replace(/<input id="dg-name"[^>]*>/, `<input id="dg-name">${families.menu}`);
  await load("dialog", nested);
  // The click on the opener is outside the menu and closes it.
  await evaluate(`${openIt}; ${byId("mn-trigger")}.click(); host.querySelector('[data-key="mn-3"]').focus(); true`);
  is("focus menu in a dialog: before the replacement", await evaluate("at()"), "mn-3");
  await evaluate(`host.querySelector("[role=menu]").innerHTML = fresh("[role=menu]").innerHTML.replaceAll('data-key="mn', 'data-key="new'); true`);
  await sleep(40);
  is("focus menu in a dialog: the menu keeps it", await evaluate("at()"), "new-1");

  // The cases of the review of the pull request.
  const touch = (type, x, y) =>
    send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x: Math.round(x), y: Math.round(y) }] });
  const swipeUp = async (selector) => {
    const [x, y] = await center(selector);
    await touch("touchStart", x, y);
    for (let i = 1; i <= 8; i += 1) await touch("touchMove", x, y - i * 15);
    // A rest before the finger lifts: no fling moves the box later.
    await sleep(200);
    await touch("touchEnd");
    await sleep(300);
  };
  const tap = async (selector) => {
    const [x, y] = await center(selector);
    await touch("touchStart", x, y);
    await touch("touchEnd");
    await sleep(100);
  };
  const run = async (script, wait = 60) => {
    await evaluate(`${script}; true`);
    await sleep(wait);
  };

  // A focused control is removed from a scrolled overlay: the position stays.
  const rows = Array.from({ length: 60 }, (_, i) => `<p><button type="button" id="row-${i}">Row ${i}</button></p>`).join("");
  const longDialog = cases.dialog.replace(/<input id="dg-name"[^>]*>/, rows);
  const links = Array.from({ length: 40 }, (_, i) => `<li class="sm-drawer__item"><a id="row-${i}" href="#x" class="sm-drawer__link">Row ${i}</a></li>`).join("");
  const longDrawer = cases.drawer.replace("</ul>", `${links}</ul>`);
  for (const [name, body, scroller] of [
    ["dialog", longDialog, ".sm-dialog__content"],
    ["drawer", longDrawer, ".sm-drawer__panel"],
  ]) {
    await load(name, body);
    await run(openIt, 500);
    await swipeUp(scroller);
    check(`549 review ${name}: a swipe scrolls it`, (await evaluate(`host.querySelector("${scroller}").scrollTop`)) > 0);
    await run(`host.querySelector("${scroller}").style.overflowAnchor = "none"; host.querySelector("${scroller}").scrollTop = 500; ${byId("row-14")}.focus({ preventScroll: true })`);
    const was = await evaluate(`host.querySelector("${scroller}").scrollTop`);
    await run(`${byId("row-14")}.closest("p, li").remove()`);
    // The bug moves it by hundreds of pixels; a zoomed or rounded box by one.
    const now = await evaluate(`host.querySelector("${scroller}").scrollTop`);
    check(`549 ${name}: keeps its scroll position when the focused control is removed`, Math.abs(now - was) <= 1, `was ${was}, now ${now}`);
    check(`549 review ${name}: the focus stays inside`, await evaluate(`host.querySelector("dialog").contains(document.activeElement)`));
  }

  // The same for a control beside the rows: the actions of a dialog and of a
  // sheet, the footer of a drawer. An emptied menu in the actions too.
  const button = `<button type="button" id="beside">Beside</button>`;
  const long = {
    dialog: longDialog,
    drawer: longDrawer.replace("</nav>", `<div class="sm-drawer__footer">${button}</div></nav>`),
    sheet: cases.sheet.replace(/<input id="sh-name"[^>]*>/, rows),
  };
  for (const [what, name, scroller, change, body] of [
    ["dialog actions", "dialog", ".sm-dialog__content", `host.querySelector(".sm-dialog__actions").innerHTML = fresh(".sm-dialog__actions").innerHTML.replaceAll("dg-ok", "new-ok")`, long.dialog],
    ["dialog menu in the actions", "dialog", ".sm-dialog__content", `host.querySelector("surface-menu").innerHTML = ""`, long.dialog.replace('<div class="sm-dialog__actions">', `<div class="sm-dialog__actions">${families.menu}`)],
    ["drawer footer", "drawer", ".sm-drawer__panel", `host.querySelector(".sm-drawer__footer").innerHTML = ""`, long.drawer],
    ["sheet actions", "sheet", ".sm-sheet__surface", `host.querySelector(".sm-sheet__actions").innerHTML = ""`, long.sheet],
  ]) {
    await load(name, body);
    await run(openIt, 500);
    const box = `host.querySelector("${scroller}")`;
    await run(`${box}.style.overflowAnchor = "none"; ${box}.scrollTop = 500`);
    if (what === "dialog menu in the actions") {
      await run(`${byId("mn-trigger")}.click(); host.querySelector('[data-key="mn-3"]').focus({ preventScroll: true })`);
    } else {
      const last = { dialog: "dg-ok", drawer: "beside", sheet: "sh-ok" }[name];
      await run(`${byId(last)}.focus({ preventScroll: true })`);
    }
    const was = await evaluate(`${box}.scrollTop`);
    check(`549 ${what}: scrolled before`, was > 100, `${was}`);
    await run(change);
    const now = await evaluate(`${box}.scrollTop`);
    // Content that shrinks can only lower the last position.
    const most = await evaluate(`${box}.scrollHeight - ${box}.clientHeight`);
    check(`549 ${what}: keeps the scroll position`, Math.abs(now - Math.min(was, most)) <= 1, `was ${was}, now ${now}`);
    check(`549 ${what}: the focus stays inside`, await evaluate(`host.querySelector("dialog").contains(document.activeElement)`), await evaluate("at()"));
  }

  // An overlay inside a scrolled one has the focus and leaves the page: the
  // box of the outer one decides about its position, not the box of the inner.
  const inner = (kind) => cases[kind].replace(/ (id|for|aria-labelledby|data-sm-[a-z]+-id)="/g, "$&in-");
  const innerId = { dialog: "in-dg", sheet: "in-sh", drawer: "in-dr" };
  const around = {
    dialog: [".sm-dialog__content", (kind) => long.dialog.replace(rows, rows + inner(kind))],
    sheet: [".sm-sheet__surface", (kind) => long.sheet.replace(rows, rows + inner(kind))],
    drawer: [".sm-drawer__panel", (kind) => long.drawer.replace(links, `${links}<li>${inner(kind)}</li>`)],
  };
  const openInner = async (kind, box) => {
    await run(openIt, 500);
    await run(`${box}.style.overflowAnchor = "none"; ${box}.scrollTop = 500`);
    await run(`${byId(innerId[kind])}.showModal(); ${byId(innerId[kind])}.querySelector("input, a[href], button").focus({ preventScroll: true })`);
  };
  for (const [outer, kind] of [["dialog", "dialog"], ["dialog", "sheet"], ["dialog", "drawer"], ["sheet", "dialog"], ["drawer", "dialog"]]) {
    const what = `${kind} in a ${outer}`;
    const [scroller, body] = around[outer];
    const box = `host.querySelector("${scroller}")`;
    await load(outer, body(kind));
    await openInner(kind, box);
    const was = await evaluate(`${box}.scrollTop`);
    check(`549 ${what}: scrolled before`, was > 100, `${was}`);
    check(`549 ${what}: the inner one has the focus`, await evaluate(`${byId(innerId[kind])}.contains(document.activeElement)`), await evaluate("at()"));
    await run(`${byId(innerId[kind])}.parentElement.remove()`);
    const now = await evaluate(`${box}.scrollTop`);
    const most = await evaluate(`${box}.scrollHeight - ${box}.clientHeight`);
    check(`549 ${what}: removed, the outer keeps its scroll position`, Math.abs(now - Math.min(was, most)) <= 1, `was ${was}, now ${now}`);
    check(`549 ${what}: removed, the focus stays inside`, await evaluate(`host.querySelector("dialog").contains(document.activeElement)`), await evaluate("at()"));
  }
  // The box of an inner overlay before the outer one in document order.
  const content = `host.querySelector("#dg > .sm-dialog__surface > .sm-dialog__content")`;
  await load("dialog", long.dialog.replace("</h2>", `</h2>${inner("dialog")}`));
  await run(openIt, 500);
  await run(`${content}.style.overflowAnchor = "none"; ${content}.scrollTop = 500; ${byId("dg-ok")}.focus({ preventScroll: true })`);
  const top = await evaluate(`${content}.scrollTop`);
  await run(`${byId("in-dg")}.parentElement.remove(); host.querySelector(".sm-dialog__actions").innerHTML = ""`);
  const kept = await evaluate(`${content}.scrollTop`);
  check("549 dialog in the header of a dialog: removed with the actions, the outer keeps its scroll position", top > 100 && Math.abs(kept - top) <= 1, `was ${top}, now ${kept}`);

  // An element that an application registers under its own tag has a box of
  // its own too, also around or inside one of ours.
  const mine = (html) => html.replace(/(<\/?)surface-dialog\b/g, "$1my-dialog");
  for (const [what, body, change] of [
    ["my-dialog actions emptied", mine(long.dialog), ""],
    ["my-dialog in the header of a surface-dialog", long.dialog.replace("</h2>", `</h2>${mine(inner("dialog"))}`), `${byId("in-dg")}.parentElement.remove();`],
    ["surface-dialog in the header of a my-dialog", mine(long.dialog).replace("</h2>", `</h2>${inner("dialog")}`), `${byId("in-dg")}.parentElement.remove();`],
  ]) {
    await load("dialog", body);
    await run(`customElements.define("my-dialog", class extends customElements.get("surface-dialog") {})`);
    await run(openIt, 500);
    await run(`${content}.style.overflowAnchor = "none"; ${content}.scrollTop = 500; ${byId("dg-ok")}.focus({ preventScroll: true })`);
    const was = await evaluate(`${content}.scrollTop`);
    check(`549 ${what}: scrolled before`, was > 100, `${was}`);
    await run(`${change} host.querySelector("#dg > .sm-dialog__surface > .sm-dialog__actions").innerHTML = ""`);
    const now = await evaluate(`${content}.scrollTop`);
    check(`549 ${what}: keeps the scroll position`, Math.abs(now - was) <= 1, `was ${was}, now ${now}`);
    check(`549 ${what}: the focus stays inside`, await evaluate(`host.querySelector("dialog").contains(document.activeElement)`), await evaluate("at()"));
  }

  // The control case: the box of the outer overlay itself is replaced. The
  // new one starts at the top, also when the application scrolls it at once.
  await load("dialog", around.dialog[1]("dialog"));
  await openInner("dialog", content);
  await run(`const next = fresh(".sm-dialog__content"); next.querySelector("surface-dialog").remove(); ${content}.replaceWith(next); next.scrollTop = 300`);
  is("dialog in a dialog: a new outer box starts at the top", await evaluate(`${content}.scrollTop`), 0);

  // A tooltip that waits, and its button changes.
  const hover = async (selector) => {
    const [x, y] = await center(selector);
    await mouse("mouseMoved", x, y);
  };
  const tipHidden = () => evaluate(`${byId("tt-tip")}.hidden`);
  for (const [way, change] of [
    ["nothing changes", "0"],
    ["becomes disabled", `${byId("tt-b")}.disabled = true; ${byId("tt-b")}.innerHTML = "<span>Wait</span>"`],
    ["is replaced", `${byId("tt-b")}.replaceWith(fresh("#tt-b"))`],
    ["has its wrapper replaced", `swap("[data-sm-tooltip-trigger]")`],
  ]) {
    await load("tooltip");
    await mouse("mouseMoved", 600, 500);
    await hover("#tt-b");
    await sleep(150);
    await run(change, 900);
    is(`tooltip: opens when the button ${way} while it waits`, await tipHidden(), false);
  }
  await load("tooltip");
  await mouse("mouseMoved", 600, 500);
  await hover("#tt-b");
  await sleep(150);
  await run(`${byId("tt-b")}.replaceWith(fresh("#tt-b"))`, 50);
  await mouse("mouseMoved", 600, 500);
  await sleep(700);
  is("tooltip: stays closed when the pointer left after the replacement", await tipHidden(), true);

  // A flipped popup: the next start prefers the side of the server again.
  const side = () => evaluate(`host.querySelector("[data-sm-placement]").getAttribute("data-sm-placement")`);
  await load("tooltip");
  await run(`${byId("open")}.focus()`);
  await press("Tab");
  is("tooltip: flips below at the top of the page", await side(), "bottom");
  await run(`${byId("tt-b")}.replaceWith(fresh("#tt-b"))`);
  await press("Escape");
  await run(`host.style.display = "block"; host.style.marginTop = "300px"; ${byId("open")}.focus()`);
  await press("Tab");
  is("tooltip: prefers above after a new start", await side(), "top");

  // A window with room for the menu above and below the button.
  await send("Emulation.setDeviceMetricsOverride", { width: 800, height: 900, deviceScaleFactor: 1, mobile: false });
  await load("split-button-closed");
  await run(`host.style.display = "block"; host.style.marginTop = (innerHeight - 90) + "px"; ${focus("sp-trailing")}`);
  await press("ArrowDown");
  is("split-button: flips above at the bottom of the page", await side(), "top-end");
  await press("Escape");
  await run(`swap("[data-sm-split-trigger]"); host.style.marginTop = "350px"; host.style.marginLeft = "300px"; ${focus("sp-trailing")}`);
  await press("ArrowDown");
  is("split-button: prefers below after a new start", await side(), "bottom-end");

  // The application changes the side on the same node: that is the new wish.
  const place = `host.querySelector("[data-sm-placement]")`;
  const tipAgain = async () => {
    await press("Escape");
    await run(focus("open"));
    await press("Tab");
    return side();
  };
  await load("tooltip");
  await run(`host.style.display = "block"; host.style.margin = "300px"; ${focus("open")}`);
  await press("Tab");
  is("tooltip: above, as the server says", await side(), "top");
  await run(`${place}.setAttribute("data-sm-placement", "bottom")`);
  is("tooltip: takes the side that the application writes", await tipAgain(), "bottom");
  await run(`host.style.margin = "0"; ${place}.setAttribute("data-sm-placement", "top")`);
  is("tooltip: flips that one when there is no room", await tipAgain(), "bottom");
  await run(`host.style.margin = "300px"`);
  is("tooltip: and takes it again with room", await tipAgain(), "top");

  await load("split-button-closed");
  await run(`host.style.display = "block"; host.style.margin = "350px 300px"; ${focus("sp-trailing")}`);
  await press("ArrowDown");
  is("split-button: below, as the server says", await side(), "bottom-end");
  await press("Escape");
  await run(`${place}.setAttribute("data-sm-placement", "top-end")`);
  await press("ArrowDown");
  is("split-button: takes the side that the application writes", await side(), "top-end");
  await send("Emulation.clearDeviceMetricsOverride");

  // close() and an emptied host in one task.
  for (const name of ["dialog", "sheet", "drawer"]) {
    await load(name);
    await run(`${focus("before")}; ${byId("open")}.click()`, 100);
    await run(`host.querySelector("dialog").close(); host.innerHTML = ""`);
    is(`${name}: close() and emptying give the focus back`, await evaluate("at()"), "open");
    if (name === "drawer") is("drawer: close() and emptying say it is closed", await evaluate(`${byId("open")}.getAttribute("aria-expanded")`), "false");

    // An emptied host that was open: the focus goes to the opener.
    await load(name);
    await run(openIt, 100);
    await run(`host.innerHTML = ""`);
    is(`${name}: an emptied host gives the focus to the opener`, await evaluate("at()"), "open");
    if (name === "drawer") is("drawer: an emptied host says it is closed", await evaluate(`${byId("open")}.getAttribute("aria-expanded")`), "false");
  }
  await load("dialog", nested);
  await run(`${openIt}; ${byId("mn-trigger")}.click(); host.querySelector('[data-key="mn-3"]').focus()`);
  await run(`host.querySelector("surface-menu").innerHTML = ""`);
  check("549 review menu in a dialog: emptied, the focus stays in the dialog", await evaluate(`host.querySelector("dialog").contains(document.activeElement)`), await evaluate("at()"));

  // Search.
  const combo = () => evaluate(`(() => { const i = host.querySelector(".sm-search__input"); const l = host.querySelector("[role=listbox]"); return [i.getAttribute("aria-expanded") === String(!l.hidden), i.getAttribute("aria-activedescendant"), l.hidden, host.querySelector(".sm-search").classList.contains("sm-search--open") === !l.hidden].join(); })()`);
  await load("search");
  await run(focus("se-input"));
  await press("ArrowDown");
  await run(`swap("[data-sm-search-clear]")`);
  is("search: a new clear button keeps the active suggestion", await combo(), "true,se-1,false,true");
  await press("Enter");
  is("search: and Enter picks it", await evaluate(`host.querySelector("[role=listbox]").hidden`), true);
  for (const [way, open] of [["focused", () => run(focus("se-input"))], ["tapped", () => tap(".sm-search__input")]]) {
    await load("search");
    await open();
    await run(`swap(".sm-search__input")`, 100);
    is(`search: a new input of a ${way} one tells the truth about the list`, await combo(), "true,,true,true");
  }

  // Split button: the lost focus of the leading button goes to the new one.
  for (const [way, change] of [
    ["host content", "swapHost()"],
    ["leading button", `swap(".sm-split-button__leading")`],
  ]) {
    is(`split-button: focus of the leading button after a new ${way}`, await focusAfter("split-button-closed", focus("sp-leading"), change), "new-sp-leading");
  }

  // Carousel: the buttons and keys follow new slides.
  const slides = () => evaluate(`[host.querySelector('.sm-carousel__item[tabindex="0"]')?.id, host.querySelector("[data-sm-carousel-prev]").disabled, host.querySelector("[data-sm-carousel-next]").disabled].join()`);
  await load("carousel");
  await run(focus("cr-1"));
  await press("ArrowRight");
  await press("ArrowRight");
  is("carousel: at the last slide", await slides(), "cr-3,false,true");
  await run(`host.querySelector(".sm-carousel__track").innerHTML = fresh(".sm-carousel__track").innerHTML.replaceAll('id="cr', 'id="new')`);
  is("carousel: the buttons follow new slides", await slides(), "new-1,true,false");
  await run(focus("new-1"));
  await press("ArrowRight");
  is("carousel: the keys follow new slides", await slides(), "new-2,false,false");

  // Also when the track is still scrolled, or scrolls, at the replacement.
  for (const pause of [160, 300, 600]) {
    await load("carousel");
    await run(`host.style.display = "block"; host.style.width = "240px"; ${focus("cr-1")}`);
    await press("ArrowRight");
    await press("ArrowRight");
    await sleep(pause);
    await run(`host.querySelector(".sm-carousel__track").innerHTML = fresh(".sm-carousel__track").innerHTML.replaceAll('id="cr', 'id="new')`, 500);
    is(`carousel: new slides start at the marked one after ${pause} ms`, await slides(), "new-1,true,false");
    is(`carousel: and the track is there after ${pause} ms`, await evaluate(`Math.abs(Math.round(host.querySelector(".sm-carousel__track").scrollLeft)) <= 1`), true);
  }

  // Tabs: the panels follow a new tab list.
  await load("tabs");
  await run(focus("tb-tab-tb-1"));
  await press("ArrowRight");
  await run(`swap("[role=tablist]")`);
  is("tabs: the panels follow a new tab list", await evaluate(`[...host.querySelectorAll("[role=tabpanel]")].map((e) => Number(!e.hidden)).join("")`), "1000");

  // Text field: a new counter shows the count.
  await load("text-field");
  await run(focus("tf"));
  await press("d");
  await press("e");
  await run(`swap("[data-sm-counter]")`);
  is("text-field: a new counter shows the count", await evaluate(`host.querySelector("[data-sm-counter]").textContent`), "2/20");
};
