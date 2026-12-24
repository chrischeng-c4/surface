// The page lock behind a modal and the server-open modals (issue 509), with
// real wheel, touch and key input. Used by elements-js-probe.mjs.
//
// The cases are independent tasks, run by several headless Chrome processes at
// once. Smooth scrolling is off, so an input has moved the page a few frames
// after the browser handled it.
//
// The cases of the modal drawer alone are in drawer.mjs, those of the handle of
// a bottom sheet in sheet.mjs, those of a tooltip at the edge in tooltip.mjs,
// those of the value bubble of a slider in slider.mjs, those of the column and
// the keys of a scroll field in scroll-field.mjs, those of a host that changes
// an element in host-sync.mjs, those of an overlay inside another one in
// nested-close.mjs.
//
// Each shape of page is crossed with the dialog, and each kind of modal with
// the plain page: the page decides what gets the lock, the modal only whether
// the rule names it. Left out: sheets and date pickers on the other shapes, and
// keys with the focus on a control of a sheet or date picker.
//
// Each page comes from a local server with a strict content security policy:
// no inline script and no inline style. The page CSS is a file of its own.
import { createServer } from "node:http";
import { availableParallelism } from "node:os";
import { launch, sleep, until } from "./cdp.mjs";
import { drawerTasks } from "./drawer.mjs";
import { hostSyncTasks } from "./host-sync.mjs";
import { linkTasks } from "./links.mjs";
import { nestedCloseTasks } from "./nested-close.mjs";
import { SCROLL_FIELD_CSS, scrollFieldTasks } from "./scroll-field.mjs";
import { sheetTasks } from "./sheet.mjs";
import { SLIDER_PAGE_CSS, sliderTasks } from "./slider.mjs";
import { TOOLTIP_CSS, tooltipTasks } from "./tooltip.mjs";

const CSP = "default-src 'none'; script-src 'self'; style-src 'self'";

// --- Markup, as the Rust builders write it. ---

const paragraphs = (n) => "<p>Text</p>".repeat(n);
const openFlag = (open) => (open ? " open" : "");

export const MODALS = {
  dialog: {
    id: "dlg",
    panel: ".sm-dialog__surface",
    scroller: ".sm-dialog__content",
    close: "#dlg-close",
    first: "dlg-close",
    opener: `<button type="button" data-sm-dialog-open="dlg">Dialog</button>`,
    trigger: "[data-sm-dialog-open]",
    markup: (open, long = 60) =>
      `<surface-dialog data-sm-dialog-id="dlg"><dialog class="sm-dialog" id="dlg"${openFlag(open)}><div class="sm-dialog__surface"><h2 class="sm-dialog__headline">Title</h2><div class="sm-dialog__content">${paragraphs(long)}</div><div class="sm-dialog__actions"><button type="button" id="dlg-close" data-sm-dialog-close>Close</button></div></div></dialog></surface-dialog>`,
  },
  "bottom-sheet": sheet("bs", "bottom"),
  "side-sheet": sheet("ss", "side"),
  drawer: {
    id: "nd",
    panel: ".sm-drawer__panel",
    scroller: ".sm-drawer__panel",
    close: "#nd-close",
    first: "nd-close",
    opener: `<button type="button" data-sm-drawer-toggle="nd">Drawer</button>`,
    trigger: `[data-sm-drawer-toggle="nd"]`,
    markup: (open, long = 60) =>
      drawerMarkup(open, `<button type="button" id="nd-close" data-sm-drawer-close>Close</button>${paragraphs(long)}`),
  },
  "date-picker": {
    id: "dp-panel",
    panel: ".sm-date-picker__surface",
    scroller: null,
    close: "#dp-panel [data-sm-date-close]",
    first: "dp-day-15",
    opener: "",
    trigger: "#dp-toggle",
    markup: (open) => {
      const day = (d) =>
        `<td class="sm-date-picker__cell" role="gridcell" aria-selected="${d === 15}"><button type="button" id="dp-day-${d}" class="sm-date-picker__day${d === 15 ? " sm-date-picker__day--selected" : ""}" data-sm-date="2026-12-${d}" tabindex="${d === 15 ? 0 : -1}">${d}</button></td>`;
      return `<surface-date-picker data-sm-picker-mode="modal"><div class="sm-date-picker sm-date-picker--modal${open ? " sm-date-picker--open" : ""}"><input type="date" data-sm-date-input value="2026-12-15"><button type="button" id="dp-toggle" data-sm-date-toggle aria-expanded="${open}">Calendar</button><dialog id="dp-panel" class="sm-date-picker__dialog" aria-label="Choose date"${openFlag(open)}><div class="sm-date-picker__surface"><div class="sm-date-picker__header"><button type="button" data-sm-date-prev>Previous</button><span class="sm-date-picker__month-label" data-sm-year="2026" data-sm-month="12">December 2026</span><button type="button" data-sm-date-next>Next</button></div><table class="sm-date-picker__grid" role="grid"><tbody><tr>${[14, 15, 16].map(day).join("")}</tr></tbody></table><div class="sm-date-picker__actions"><button type="button" class="sm-date-picker__action-btn" data-sm-date-close>Close</button></div></div></dialog></div></surface-date-picker>`;
    },
  },
};

/** A modal drawer, as the Rust builder writes it, with `content` in its panel. */
export function drawerMarkup(open, content) {
  return `<surface-drawer class="sm-drawer-host" data-sm-drawer-id="nd"><dialog id="nd" class="sm-drawer sm-drawer--modal${open ? " sm-drawer--open" : ""}" data-sm-open="${open}" aria-label="Main"${openFlag(open)}><div class="sm-drawer__scrim" data-sm-drawer-close="true" aria-hidden="true"></div><nav class="sm-drawer__panel">${content}</nav></dialog></surface-drawer>`;
}

function sheet(id, side) {
  return {
    id,
    panel: ".sm-sheet__surface",
    scroller: ".sm-sheet__surface",
    close: `#${id}-close`,
    first: `${id}-close`,
    opener: `<button type="button" data-sm-sheet-open="${id}">${side} sheet</button>`,
    trigger: `[data-sm-sheet-open="${id}"]`,
    markup: (open, long = 60) =>
      `<surface-sheet data-sm-sheet-id="${id}"><dialog id="${id}" class="sm-sheet sm-sheet--${side} sm-sheet--modal${side === "side" ? " sm-sheet--edge-end" : ""}${open ? " sm-sheet--open" : ""}"${openFlag(open)}><div class="sm-sheet__surface"><div class="sm-sheet__header"><h2 class="sm-sheet__headline">Sheet</h2><button type="button" id="${id}-close" data-sm-sheet-close>Close</button></div><div class="sm-sheet__body">${paragraphs(long)}</div></div></dialog></surface-sheet>`,
  };
}

// --- Page shapes. `target` is what gets the lock. ---

const SHAPES = {
  plain: { css: "" },
  "html overflow-y scroll": { css: "html { overflow-y: scroll; }" },
  "html overflow auto important": { css: "html { overflow: auto !important; }" },
  "height 100%, body overflow auto": {
    css: "html, body { height: 100%; } body { overflow: auto; margin: 0; }",
  },
  "body overflow-x hidden": { css: "body { overflow-x: hidden; }" },
  "html and body overflow-x hidden": { css: "html, body { overflow-x: hidden; }" },
  "gutter on both edges": { css: "html { scrollbar-gutter: stable both-edges; }" },
  "body that scrolls itself": {
    css: "html { overflow-y: auto; } html, body { height: 100%; margin: 0; } body { overflow: auto; }",
    scroller: "document.body",
    inner: true,
  },
  "app shell": {
    css: "html, body { margin: 0; } .shell { block-size: 100vh; overflow: auto; }",
    shell: true,
    inner: true,
  },
};

const BASE_PAGE_CSS = `
.tall { block-size: 3000px; }
.page { position: fixed; inset-block-start: 200px; inset-inline-start: 8px; }
.triggers { position: fixed; inset-block-start: 0; inset-inline-start: 0; display: flex; gap: 8px; }
.at-top { position: absolute; inset-block-start: 0; inset-inline-start: 0; }
.below { inset-block-start: 100px; }
`;

const START = 500;

export const pageLockChecks = async ({ check, js, css }) => {
  const pages = new Map();
  const server = createServer((request, response) => {
    const file = pages.get(request.url);
    if (!file) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "content-type": file[0], "content-security-policy": CSP });
    response.end(file[1]);
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const origin = `http://127.0.0.1:${server.address().port}`;
  pages.set("/surface.css", ["text/css", css]);
  pages.set("/elements.js", ["text/javascript", `${js}`]);
  pages.set("/watch.js", [
    "text/javascript",
    `window.problems = [];
     document.addEventListener("securitypolicyviolation", (e) => window.problems.push(e.violatedDirective));
     window.addEventListener("error", (e) => window.problems.push(String(e.message)));`,
  ]);

  const problems = [];
  let count = 0;
  const ALL = Object.keys(MODALS);

  /** The helpers of one browser. */
  const tabOf = (cdp) => {
  const { send, evaluate, frame, press, mouse, center, clickAt, clickOn } = cdp;
  const collect = async () => {
    const found = await evaluate(`(window.problems || []).join("; ")`).catch(() => "");
    if (found) problems.push(found);
  };

  /** Load a page. `script` false leaves the elements undefined. */
  const open = async (shape, body, { script = true } = {}) => {
    await collect();
    const n = (count += 1);
    const { css: shapeCss, shell } = SHAPES[shape];
    pages.set(`/page-${n}.css`, ["text/css", BASE_PAGE_CSS + TOOLTIP_CSS + SLIDER_PAGE_CSS + SCROLL_FIELD_CSS + shapeCss]);
    const content = `<div class="tall">Page</div>`;
    pages.set(`/page-${n}.html`, [
      "text/html",
      `<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="/surface.css"><link rel="stylesheet" href="/page-${n}.css"><script src="/watch.js"></script>${script ? `<script type="module" src="/elements.js"></script>` : ""}</head><body>${shell ? `<div class="shell">${content}</div>` : content}${body}</body></html>`,
    ]);
    await send("Page.navigate", { url: `${origin}/page-${n}.html` });
    await until(`page ${n}`, () =>
      evaluate(
        `location.pathname === "/page-${n}.html" && document.readyState === "complete" && ${script ? `!!customElements.get("surface-dialog")` : "true"}`
      )
    );
    await frame();
  };

  const scrollerOf = (shape) =>
    SHAPES[shape].shell ? `document.querySelector(".shell")` : SHAPES[shape].scroller || `document.scrollingElement`;
  const position = (shape) => evaluate(`Math.round(${scrollerOf(shape)}.scrollTop)`);
  const reset = async (shape) => {
    await evaluate(`${scrollerOf(shape)}.scrollTop = ${START}; true`);
    await frame();
  };
  /** The position once it is the same for three frames. */
  const settled = (shape) =>
    evaluate(`new Promise((resolve) => { let last = null, same = 0; const step = () => {
      const now = Math.round(${scrollerOf(shape)}.scrollTop);
      same = now === last ? same + 1 : 0; last = now;
      if (same >= 3) resolve(now); else requestAnimationFrame(step); }; requestAnimationFrame(step); })`);
  const width = () => evaluate(`document.body.getBoundingClientRect().width`);
  const isModal = (kind) =>
    evaluate(`!!document.getElementById("${MODALS[kind].id}")?.matches(":modal")`);
  const focused = () => evaluate(`document.activeElement?.id || document.activeElement?.tagName`);
  const size = () => evaluate(`[innerWidth, innerHeight]`);

  // Input. Each returns after the browser handled it.
  const wheel = async (x, y) => {
    await mouse("mouseMoved", x, y);
    await mouse("mouseWheel", x, y, { deltaX: 0, deltaY: 300 });
    await frame();
  };
  // A finger that moves 150 px, up where there is room, with a frame between
  // the moves. It rests before it lifts, so that there is no fling.
  const touch = async (x, y) => {
    const distance = y >= 150 ? -150 : 150;
    const at = (type, dy) =>
      send("Input.dispatchTouchEvent", {
        type,
        touchPoints: dy === null ? [] : [{ x: Math.round(x), y: Math.round(y + dy) }],
      });
    await at("touchStart", 0);
    for (let step = 1; step <= 10; step += 1) {
      await at("touchMove", (distance * step) / 10);
      await frame();
    }
    await sleep(100);
    await at("touchEnd", null);
    await frame();
  };
  const scrimPoint = async (kind) => {
    const [w, h] = await size();
    // A side sheet covers the end side, a bottom sheet the lower part, a
    // drawer the start side.
    if (kind === "drawer") return [w - 40, h - 200];
    return kind === "bottom-sheet" ? [w / 2, 20] : [40, h - 200];
  };
  const panelPoint = async (kind) => {
    const [x, y] = await center(`#${MODALS[kind].id} ${MODALS[kind].panel}`);
    return [x, y];
  };
  const KEYS = ["PageDown", "End", "ArrowDown", "Space", "ArrowUp", "PageUp", "Home"];

  /** Every input over the scrim and the panel; the names of those that moved the page. */
  const moving = async (shape, kind) => {
    const moved = [];
    const tried = async (name, run) => {
      await reset(shape);
      await run();
      const at = await settled(shape);
      if (at !== START) moved.push(`${name}:${START}->${at}`);
    };
    for (const [where, point] of [
      ["scrim", await scrimPoint(kind)],
      ["panel", await panelPoint(kind)],
    ]) {
      await tried(`wheel ${where}`, () => wheel(...point));
      await tried(`touch ${where}`, () => touch(...point));
    }
      // With the focus on the body of the modal, and on its first control.
      // Space on a button would press it.
      await evaluate(`document.activeElement.blur(); true`);
      for (const key of KEYS) await tried(`${key} on the body`, () => press(key));
    if (kind === "dialog") {
      await evaluate(`document.querySelector(${JSON.stringify(MODALS[kind].close)}).focus(); true`);
      for (const key of KEYS.filter((k) => k !== "Space")) {
        await tried(`${key} on a control`, () => press(key));
      }
    }
    await reset(shape);
    return moved;
  };

  /** The inputs move the page while no modal is open: the test can fail. */
  const control = async (shape) => {
    const still = [];
    const seen = [];
    for (const [name, run] of [
      ["wheel", () => wheel(400, 400)],
      ["touch", () => touch(400, 400)],
      ["PageDown", () => press("PageDown")],
    ]) {
      await reset(shape);
      await run();
      const at = await settled(shape);
      if (at === START) still.push(name);
      seen.push(`${name}:${START}->${at}`);
    }
    // A box that scrolls moves with the pointer over it; its keys need the focus.
    const wanted = SHAPES[shape].inner ? "PageDown" : "";
    check(`509 lock, ${shape}: the input moves the page before`, still.join() === wanted, seen.join(", "));
    await reset(shape);
  };

  const click = async (kind) => {
    await clickOn(MODALS[kind].trigger);
    await frame();
  };
  const closeByButton = async (kind) => {
    // A sheet scrolls its header with its content.
    const { id, scroller, close } = MODALS[kind];
    if (scroller) await evaluate(`document.querySelector("#${id} ${scroller}").scrollTop = 0; true`);
    await clickOn(close);
    await frame();
  };

  // The date picker holds its own toggle, so the whole element stays in view.
  const triggers = (kinds) => {
    const inView = kinds.map((k) => (k === "date-picker" ? MODALS[k].markup(false) : MODALS[k].opener));
    const rest = kinds.filter((k) => k !== "date-picker").map((k) => MODALS[k].markup(false));
    return `<div class="triggers">${inView.join("")}</div>${rest.join("")}`;
  };

  return {
    send, evaluate, frame, press, mouse, center, clickAt, clickOn, collect, open, position, reset, settled,
    width, isModal, focused, wheel, touch, panelPoint, moving, control, click,
    closeByButton, triggers,
  };
  };

  const tasks = [];
  const task = (name, run) => tasks.push({ name, run });

  // Position and width before, during and after, with a scrollbar that takes
  // width and with one that does not.
  const jumpCases = [
    ...Object.keys(SHAPES).map((shape) => [shape, "dialog"]),
    ...ALL.filter((kind) => kind !== "dialog").map((kind) => ["plain", kind]),
  ];
  for (const hidden of [false, true]) {
    const bar = hidden ? "overlay scrollbar" : "classic scrollbar";
    for (const [shape, kind] of jumpCases) {
      task(`no jump, ${shape}, ${kind}, ${bar}`, async (tab, check) => {
        const { send, evaluate, open, reset, position, width, click, isModal, closeByButton, triggers } = tab;
        await send("Emulation.setScrollbarsHidden", { hidden });
        await open(shape, triggers([kind]));
        if (!SHAPES[shape].inner && kind === "dialog") {
          const gap = await evaluate(`innerWidth - document.documentElement.clientWidth`);
          check(`509 lock, ${shape}: ${bar}`, hidden ? gap === 0 : gap > 0, `${gap}`);
        }
        await reset(shape);
        const before = [await position(shape), await width()];
        await click(kind);
        const during = [await position(shape), await width()];
        const shown = await isModal(kind);
        await closeByButton(kind);
        const after = [await position(shape), await width()];
        check(
          `509 lock, ${shape}, ${kind}, ${bar}: no jump`,
          shown && `${during}` === `${before}` && `${after}` === `${before}`,
          `modal=${shown} before=${before} during=${during} after=${after}`
        );
        await send("Emulation.setScrollbarsHidden", { hidden: false });
      });
    }
  }

  // The input does not move the page.
  for (const [shape, kind] of jumpCases) {
    task(`input, ${shape}, ${kind}`, async (tab, check) => {
      const { evaluate, open, reset, position, settled, click, isModal, focused, moving, control, wheel, touch, panelPoint, closeByButton, triggers } = tab;
      await open(shape, triggers([kind]));
      if (kind === "dialog") await control(shape);
      await reset(shape);
      await click(kind);
      check(`509 lock, ${shape}, ${kind}: first focus`, (await focused()) === MODALS[kind].first, await focused());
      const moved = await moving(shape, kind);
      check(
        `509 lock, ${shape}, ${kind}: wheel, touch and keys leave the page`,
        (await isModal(kind)) && moved.length === 0,
        moved.join(", ")
      );
      // The modal still scrolls its own content.
      const { scroller, id } = MODALS[kind];
      if (scroller) {
        const own = `document.querySelector("#${id} ${scroller}")`;
        const scrolls = async (input) => {
          await evaluate(`${own}.scrollTop = 0; true`);
          await input(...(await panelPoint(kind)));
          return until("the panel to scroll", () => evaluate(`${own}.scrollTop`), 2000).catch(() => 0);
        };
        const byWheel = await scrolls(wheel);
        const byTouch = await scrolls(touch);
        check(
          `509 lock, ${shape}, ${kind}: the panel scrolls itself`,
          byWheel > 0 && byTouch > 0,
          `wheel=0->${byWheel} touch=0->${byTouch}`
        );
      }
      await closeByButton(kind);
      await reset(shape);
      await wheel(400, 400);
      check(
        `509 lock, ${shape}, ${kind}: the page scrolls again after the close`,
        (await settled(shape)) > START,
        `${await position(shape)}`
      );
      check(
        `509 lock, ${shape}, ${kind}: focus returns to the trigger`,
        await evaluate(`document.activeElement === document.querySelector(${JSON.stringify(MODALS[kind].trigger)})`),
        await focused()
      );
    });
  }

  // The lock follows the modals that are open.
  const lockedIn = async (tab, shape = "plain") => {
    await tab.reset(shape);
    await tab.wheel(40, 500);
    await tab.press("PageDown");
    const at = await tab.settled(shape);
    await tab.reset(shape);
    return at === START;
  };
  const followIn = (tab, check) => async (name, script, want) => {
    await tab.evaluate(`{ ${script} } true`);
    await tab.frame();
    const got = await lockedIn(tab);
    check(`509 lock ${name}: ${want ? "locked" : "free"}`, got === want, `locked=${got}`);
  };
  const byId = (id) => `document.getElementById("${id}")`;
  task("lock, two modals", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  await open("plain", two);
  await follow("before any modal", "", false);
  await follow("with a first modal", `document.querySelector("[data-sm-dialog-open]").click()`, true);
  await follow("with two modals", `document.querySelector("[data-sm-sheet-open]").click()`, true);
  await follow("after the outer closed first", `${byId("dlg")}.close()`, true);
  await follow("after the last closed", `${byId("bs")}.close()`, false);
  });
  task("lock, nested and removed", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  await open("plain", two);
  await follow("nested, opened", `document.querySelector("[data-sm-dialog-open]").click(); document.querySelector("[data-sm-sheet-open]").click()`, true);
  await follow("after the inner is removed", `${byId("bs")}.closest("surface-sheet").remove()`, true);
  await follow("after the open modal left the document", `${byId("dlg")}.closest("surface-dialog").remove()`, false);
  });
  task("lock, a moved modal", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  await open("plain", `${two}<div id="elsewhere"></div>`);
  await follow("before a move", `document.querySelector("[data-sm-dialog-open]").click()`, true);
  await follow("after the modal moved", `${byId("elsewhere")}.append(${byId("dlg")}.closest("surface-dialog"))`, true);
  check("509 lock: a moved dialog is still modal", await isModal("dialog"));
  await follow("after the moved modal closed", `${byId("dlg")}.close()`, false);
  });
  task("lock, opened by the application", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  await open("height 100%, body overflow auto", two);
  await reset("height 100%, body overflow auto");
  await evaluate(`${byId("dlg")}.showModal(); true`);
  await frame();
  check(
    "509 lock: a dialog that the application opens itself",
    await locked("height 100%, body overflow auto")
  );
  check(
    "509 lock: the body gets the lock when it gives the viewport its overflow",
    (await evaluate(`document.documentElement.getAttribute("data-sm-scroll-lock")`)) === "body"
  );
  await evaluate(`${byId("dlg")}.close(); true`);
  });
  task("lock, a dialog without its element", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  await open("plain", `<dialog class="sm-dialog" id="bare"><button>x</button></dialog>`);
  await follow("with a Surface dialog without its element", `${byId("bare")}.showModal()`, true);
  await follow("after it closed", `${byId("bare")}.close()`, false);
  });
  task("lock, read again before showModal()", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  // The element reads the page again before each showModal().
  await open("plain", triggers(["dialog"]));
  await evaluate(`document.styleSheets[1].insertRule("html, body { height: 100%; margin: 0; }"); document.styleSheets[1].insertRule("body { overflow: auto; }"); true`);
  await reset("plain");
  await click("dialog");
  check(
    "509 lock: the page's overflow is read again before the element opens a modal",
    (await position("plain")) === START && (await evaluate(`document.documentElement.getAttribute("data-sm-scroll-lock")`)) === "body",
    `${await position("plain")}`
  );
  });
  task("a short page", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  // A page without a scrollbar keeps its width too.
  await open("plain", triggers(["dialog"]));
  await evaluate(`document.styleSheets[1].insertRule(".tall { block-size: 10px !important; }"); true`);
  await frame();
  const short = await width();
  await click("dialog");
  check(
    "509 lock, a short page: no jump",
    (await isModal("dialog")) && (await width()) === short,
    `before=${short} during=${await width()}`
  );
  });
  task("server-open dialog in a sheet", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  // A server-open dialog inside a server-open sheet stays on top of it.
  const inner = `<div class="sm-sheet__body">${MODALS.dialog.markup(true, 1)}`;
  const nested = MODALS["bottom-sheet"].markup(true, 1).replace(`<div class="sm-sheet__body">`, inner);
  const onTop = () =>
    evaluate(`(() => { const r = document.querySelector("#dlg-close").getBoundingClientRect(); return document.getElementById("dlg").contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); })()`);
  await open("plain", nested);
  await frame();
  check("509 server-open dialog in a sheet: on top on load", await onTop());
  check("509 server-open dialog in a sheet: holds the focus", (await focused()) === "dlg-close", await focused());
  });
  task("server-open date-picker with no enabled day", async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
  // With every day out of range, the first control takes the focus.
  const disabled = MODALS["date-picker"].markup(true).replaceAll('class="sm-date-picker__day', 'disabled class="sm-date-picker__day');
  await open("plain", disabled);
  await frame();
  check(
    "509 server-open date-picker with no enabled day: the focus is on a control inside",
    await evaluate(`document.activeElement?.matches("#dp-panel button:not(:disabled)") ?? false`),
    await focused()
  );
  });
  // Server-open: modal on load, in the same task as an insertion, with the
  // first focus inside.
  for (const kind of ALL) {
  task(`server-open, ${kind}`, async (tab, check) => {
    const { send, evaluate, frame, press, clickOn, open, reset, position, settled, width, isModal, focused, wheel, click, closeByButton, triggers } = tab;
    const locked = (shape) => lockedIn(tab, shape);
    const follow = followIn(tab, check);
    const two = triggers(["dialog", "bottom-sheet"]);
    const { id, first, markup, close } = MODALS[kind];
    await open("plain", markup(true));
    await frame();
    check(`509 server-open ${kind}: modal on load`, await isModal(kind));
    check(`509 server-open ${kind}: first focus on load`, (await focused()) === first, await focused());
    check(`509 server-open ${kind}: the page is locked on load`, await locked());
    await evaluate(`document.querySelector(${JSON.stringify(close)}).focus(); true`);
    await closeByButton(kind);
    check(`509 server-open ${kind}: closes and unlocks`, !(await isModal(kind)) && !(await locked()));
    if (kind === "drawer") {
      const state = await evaluate(`[document.getElementById("nd").matches(".sm-drawer--open"), document.getElementById("nd").dataset.smOpen, document.getElementById("nd").open].join()`);
      check("509 server-open drawer: class and attributes say closed", state === "false,false,false", state);
    }
    if (kind === "date-picker") {
      check("509 server-open date-picker: focus returns to the toggle", (await focused()) === "dp-toggle", await focused());
    }

    // Read in the task that made it: modal, and the page behind takes no focus.
    const now = `(() => { const d = document.getElementById("${id}"); const behind = document.getElementById("behind");
      const modal = d.matches(":modal"); behind.focus(); return [modal, document.activeElement === behind].join(); })()`;
    const behind = `<button type="button" id="behind">Behind</button>`;

    await open("plain", behind + markup(true), { script: false });
    const onDefine = await evaluate(`(() => { ${js}\n; return ${now}; })()`);
    check(`509 server-open ${kind}: modal in the task that defines the element`, onDefine === "true,false", onDefine);
    await frame();
    check(`509 server-open ${kind}: first focus after a late script`, (await focused()) === first, await focused());

    await open("plain", behind);
    const inserted = await evaluate(`(() => { document.body.append(document.createRange().createContextualFragment(${JSON.stringify(markup(true))})); return ${now}; })()`);
    check(`509 server-open ${kind}: modal in the task that inserts it`, inserted === "true,false", inserted);
    await frame();
    check(`509 server-open ${kind}: first focus after an insertion`, (await focused()) === first, await focused());
    check(`509 server-open ${kind}: locked after an insertion`, await locked());

    // Focus that the application or the user put inside stays.
    const other = kind === "date-picker" ? "dp-day-16" : null;
    const kept = other ? `document.getElementById("${other}")` : `document.querySelector("#${id} .keep")`;
    const withKeep = other ? markup(true) : markup(true).replace("<p>Text</p>", `<button type="button" class="keep" id="keep">Keep</button>`);
    await open("plain", withKeep, { script: false });
    await evaluate(`${kept}.focus(); true`);
    await evaluate(`(() => { ${js}\n })(); true`);
    await frame();
    check(`509 server-open ${kind}: a late script keeps the focus`, (await isModal(kind)) && (await focused()) === (other || "keep"), await focused());

    await open("plain", "");
    await evaluate(`document.body.append(document.createRange().createContextualFragment(${JSON.stringify(withKeep)})); ${kept}.focus(); true`);
    await frame();
    check(`509 server-open ${kind}: keeps the focus that the application set`, (await isModal(kind)) && (await focused()) === (other || "keep"), await focused());

    await open("plain", "");
    await evaluate(`document.body.append(document.createRange().createContextualFragment(${JSON.stringify(markup(true))})); document.getElementById("${id}").close(); true`);
    await frame();
    check(`509 server-open ${kind}: closed in the same task stays closed`, !(await isModal(kind)) && !(await locked()));
  });
  }

  // A modal whose `open` attribute a re-render of the server removes closes as
  // with close(): the page is free again.
  for (const kind of ALL) {
    for (const how of ["the server", "a click", "the application"]) {
      task(`open removed, ${kind}, opened by ${how}`, async (tab, check) => {
        const { evaluate, frame, clickOn, open, position, reset, settled, wheel, isModal, focused, click, triggers } = tab;
        const { id, markup, trigger } = MODALS[kind];
        const behind = `<button type="button" id="behind">Behind</button>`;
        const byServer = how === "the server";
        // The opener of a server-open modal, to open it again.
        const body = !byServer
          ? triggers([kind])
          : kind === "date-picker"
            ? `<div class="triggers">${markup(true)}</div>`
            : `<div class="triggers">${MODALS[kind].opener}</div>${markup(true)}`;
        await open("plain", `<div class="page">${behind}</div>${body}`);
        await frame();
        await evaluate(`window.closes = 0; document.getElementById("${id}").addEventListener("close", () => window.closes++); window.presses = 0; document.getElementById("behind").addEventListener("click", () => window.presses++); true`);
        if (how === "a click") await click(kind);
        if (how === "the application") await evaluate(`document.getElementById("${id}").showModal(); true`);
        const name = `509 ${kind} opened by ${how}, open removed`;
        const was = await isModal(kind);
        await evaluate(`document.getElementById("${id}").returnValue = "chosen"; true`);
        await evaluate(`document.getElementById("${id}").removeAttribute("open"); true`);
        await frame();
        await frame();
        check(`${name}: not modal`, was && !(await isModal(kind)), `was=${was}`);
        check(`${name}: one close event`, (await evaluate("window.closes")) === 1, `${await evaluate("window.closes")}`);
        const value = await evaluate(`document.getElementById("${id}").returnValue`);
        check(`${name}: returnValue is empty`, value === "", value);
        if (how === "a click") {
          check(`${name}: focus returns to the trigger`, await evaluate(`document.activeElement === document.querySelector(${JSON.stringify(trigger)})`), await focused());
        }
        if (kind === "drawer") {
          const state = await evaluate(`[document.getElementById("nd").matches(".sm-drawer--open"), document.getElementById("nd").dataset.smOpen].join()`);
          check(`${name}: class and attribute say closed`, state === "false,false", state);
        }
        if (kind === "date-picker") {
          check(
            `${name}: the toggle says closed`,
            await evaluate(`document.getElementById("dp-toggle").getAttribute("aria-expanded") === "false" && !document.querySelector(".sm-date-picker--open")`)
          );
        }
        await reset("plain");
        await wheel(40, 500);
        check(`${name}: the page scrolls`, (await settled("plain")) > START, `${await position("plain")}`);
        await evaluate(`document.scrollingElement.scrollTop = 0; true`);
        await clickOn("#behind");
        check(`${name}: the page takes a click`, (await evaluate("window.presses")) === 1);
        await clickOn(trigger);
        await frame();
        check(`${name}: opens again`, await isModal(kind));
      });
    }
    // Removed and written again in one task: it stays open.
    task(`open written again, ${kind}`, async (tab, check) => {
      const { evaluate, frame, open, isModal } = tab;
      const { id, markup } = MODALS[kind];
      await open("plain", markup(true));
      await frame();
      await evaluate(`{ const d = document.getElementById("${id}"); window.closes = 0; d.addEventListener("close", () => window.closes++); d.removeAttribute("open"); d.setAttribute("open", ""); } true`);
      await frame();
      check(`509 ${kind}, open written again in the same task: stays modal`, (await isModal(kind)) && (await evaluate("window.closes")) === 0);
    });
    // showModal() that throws leaves the modal as the server rendered it.
    task(`showModal() throws, ${kind}`, async (tab, check) => {
      const { evaluate, frame, open } = tab;
      const { id, markup, close } = MODALS[kind];
      await open("plain", markup(true, 1), { script: false });
      await evaluate(`HTMLDialogElement.prototype.showModal = () => { throw new DOMException("no", "InvalidStateError"); }; true`);
      await evaluate(`(() => { ${js}\n })(); true`);
      await frame();
      const shown = await evaluate(`(() => { const d = document.getElementById("${id}"); return d.open && d.getClientRects().length > 0; })()`);
      check(`509 ${kind}, showModal() throws: it stays shown`, shown);
      // The element finished its upgrade: its close control works.
      await evaluate(`document.querySelector(${JSON.stringify(close)}).click(); true`);
      await frame();
      check(`509 ${kind}, showModal() throws: its close control works`, !(await evaluate(`document.getElementById("${id}").open`)));
    });
  }

  drawerTasks({ task, js, MODALS, drawerMarkup });
  // The page that a link leads to.
  pages.set("/other.html", ["text/html", "<!doctype html><title>Other</title>Other"]);
  linkTasks({ task, drawerMarkup });
  sheetTasks({ task });
  nestedCloseTasks({ task });
  hostSyncTasks({ task, js, MODALS, drawerMarkup });
  tooltipTasks({ task, js, drawerMarkup });
  sliderTasks({ task });
  scrollFieldTasks({ task, js });

  // Elements that upgrade together read the page once.
  task("one read at upgrade", async (tab, check) => {
    const { evaluate, frame, open } = tab;
    const many = Array.from({ length: 10 }, (_, i) =>
      ["dialog", "bottom-sheet", "date-picker", "drawer"].map((k) => MODALS[k].markup(false, 1).replaceAll(`id="`, `id="n${i}-`)).join("")
    ).join("");
    await open("plain", many, { script: false });
    await evaluate(`window.reads = 0; const real = window.getComputedStyle; window.getComputedStyle = (el, ...rest) => { if (el === document.documentElement) window.reads++; return real(el, ...rest); }; true`);
    await evaluate(`(() => { ${js}\n })(); true`);
    await frame();
    const reads = await evaluate("window.reads");
    check("509 lock: 40 elements that upgrade together read the page once", reads === 1, `reads=${reads}`);
  });

  // A task that takes longer hangs: a page that loops answers nothing. Its
  // browser stops and the task fails. After a few of those the rest does not
  // run, so that the probe ends.
  const TASK_LIMIT_MS = 60_000;
  const MOST_HUNG = 4;
  let hung = 0;
  const startTab = async () => {
    // Scrollbars that take width, also on a Mac that hides them until a scroll.
    const cdp = await launch({
      name: "surface-lock-probe",
      args: ["--disable-features=OverlayScrollbar,OverlayScrollbars", "--disable-smooth-scrolling"],
    });
    const tab = tabOf(cdp);
    await tab.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
    return { cdp, tab };
  };
  const workers = Math.max(1, Math.min(4, availableParallelism()));
  const results = tasks.map(() => []);
  let next = 0;
  await Promise.all(
    Array.from({ length: workers }, async () => {
      let browser = null;
      while (next < tasks.length) {
        const n = (next += 1) - 1;
        const { name, run } = tasks[n];
        if (hung >= MOST_HUNG) {
          results[n].push([`509 lock: ${name}`, false, "did not run: other tasks hung"]);
          continue;
        }
        browser ||= await startTab();
        let over = false;
        const report = (...line) => over || results[n].push(line);
        let timer;
        const limit = new Promise((resolve) => (timer = setTimeout(resolve, TASK_LIMIT_MS, "hung")));
        const done = run(browser.tab, report).catch((error) => report(`509 lock: ${name}`, false, String(error)));
        if ((await Promise.race([done, limit])) === "hung") {
          report(`509 lock: ${name}`, false, `did not finish in ${TASK_LIMIT_MS / 1000} s`);
          over = true;
          hung += 1;
          await browser.cdp.close();
          browser = null;
        }
        clearTimeout(timer);
        // After two emulated fingers, headless Chrome delivers no more touch
        // input to that browser.
        if (browser?.tab.spent) {
          await browser.tab.collect();
          await browser.cdp.close();
          browser = null;
        }
      }
      if (browser) {
        await browser.tab.collect();
        await browser.cdp.close();
      }
    })
  );
  for (const line of results.flat()) check(...line);
  check("509 lock: no error and no content security policy violation", problems.length === 0, [...new Set(problems)].join("; "));
  server.close();
};
