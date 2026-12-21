// The page lock behind a modal and the server-open modals (issue 509), with
// real wheel, touch and key input. Used by elements-js-probe.mjs.
//
// Each page comes from a local server with a strict content security policy:
// no inline script and no inline style. The page CSS is a file of its own.
import { createServer } from "node:http";
import { sleep, until } from "./cdp.mjs";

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
  "app shell": {
    css: "html, body { margin: 0; } .shell { block-size: 100vh; overflow: auto; }",
    shell: true,
  },
};

const BASE_PAGE_CSS = `
.tall { block-size: 3000px; }
.triggers { position: fixed; inset-block-start: 0; inset-inline-start: 0; display: flex; gap: 8px; }
`;

const START = 500;

export const pageLockChecks = async ({ cdp, check, js, css }) => {
  const { send, evaluate, frame, press, mouse, center, clickAt, clickOn } = cdp;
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
  const collect = async () => {
    const found = await evaluate(`(window.problems || []).join("; ")`).catch(() => "");
    if (found) problems.push(found);
  };

  let count = 0;
  /** Load a page. `script` false leaves the elements undefined. */
  const open = async (shape, body, { script = true } = {}) => {
    await collect();
    const n = (count += 1);
    const { css: shapeCss, shell } = SHAPES[shape];
    pages.set(`/page-${n}.css`, ["text/css", BASE_PAGE_CSS + shapeCss]);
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
    SHAPES[shape].shell ? `document.querySelector(".shell")` : `document.scrollingElement`;
  const position = (shape) => evaluate(`Math.round(${scrollerOf(shape)}.scrollTop)`);
  const reset = async (shape) => {
    await evaluate(`${scrollerOf(shape)}.scrollTop = ${START}; true`);
    await frame();
  };
  /** The position once it stopped changing. */
  const settled = async (shape) => {
    let last = await position(shape);
    for (let same = 0; same < 4; ) {
      await sleep(40);
      const now = await position(shape);
      same = now === last ? same + 1 : 0;
      last = now;
    }
    return last;
  };
  const width = () => evaluate(`document.body.getBoundingClientRect().width`);
  const isModal = (kind) =>
    evaluate(`!!document.getElementById("${MODALS[kind].id}")?.matches(":modal")`);
  const focused = () => evaluate(`document.activeElement?.id || document.activeElement?.tagName`);
  const size = () => evaluate(`[innerWidth, innerHeight]`);

  // Input. Each returns after the browser handled it.
  const wheel = async (x, y) => {
    await mouse("mouseMoved", x, y);
    await mouse("mouseWheel", x, y, { deltaX: 0, deltaY: 300 });
    await sleep(80);
  };
  const touch = async (x, y) => {
    await send("Input.synthesizeScrollGesture", {
      x: Math.round(x),
      y: Math.round(y),
      yDistance: -150,
      gestureSourceType: "touch",
      speed: 4000,
      preventFling: true,
    });
    await sleep(80);
  };
  const scrimPoint = async (kind) => {
    const [w, h] = await size();
    // A side sheet covers the end side, a bottom sheet the lower part.
    return kind === "bottom-sheet" ? [w / 2, 20] : [40, h - 200];
  };
  const panelPoint = async (kind) => {
    const [x, y] = await center(`#${MODALS[kind].id} ${MODALS[kind].panel}`);
    return [x, y];
  };
  const KEYS = ["PageDown", "End", "ArrowDown", "Space", "ArrowUp", "PageUp", "Home"];

  /** Every input over the scrim and the panel; the names of those that moved the page. */
  const moving = async (shape, kind, inputs = ["wheel", "touch", "keys"]) => {
    const moved = [];
    const tried = async (name, run) => {
      await reset(shape);
      await run();
      const at = await settled(shape);
      if (at !== START) moved.push(`${name}:${at}`);
    };
    for (const [where, point] of [
      ["scrim", await scrimPoint(kind)],
      ["panel", await panelPoint(kind)],
    ]) {
      if (inputs.includes("wheel")) await tried(`wheel ${where}`, () => wheel(...point));
      if (inputs.includes("touch")) await tried(`touch ${where}`, () => touch(...point));
    }
    if (inputs.includes("keys")) {
      // With the focus on the body of the modal, and on its first control.
      // Space on a button would press it.
      await evaluate(`document.activeElement.blur(); true`);
      for (const key of KEYS) await tried(`${key} on the body`, () => press(key));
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
    for (const [name, run] of [
      ["wheel", () => wheel(400, 400)],
      ["touch", () => touch(400, 400)],
      ["PageDown", () => press("PageDown")],
    ]) {
      await reset(shape);
      await run();
      if ((await settled(shape)) === START) still.push(name);
    }
    // An app shell scrolls with the pointer over it; its keys need the focus.
    const wanted = SHAPES[shape].shell ? "PageDown" : "";
    check(`509 lock, ${shape}: the input moves the page before`, still.join() === wanted, still.join());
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
  const ALL = Object.keys(MODALS);

  await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });

  // Position and width before, during and after, with a scrollbar that takes
  // width and with one that does not.
  for (const hidden of [false, true]) {
    const bar = hidden ? "overlay scrollbar" : "classic scrollbar";
    await send("Emulation.setScrollbarsHidden", { hidden });
    for (const shape of Object.keys(SHAPES)) {
      for (const kind of ALL) {
        await open(shape, triggers([kind]));
        if (!SHAPES[shape].shell) {
          const gap = await evaluate(`innerWidth - document.documentElement.clientWidth`);
          if (kind === "dialog") {
            check(`509 lock, ${shape}: ${bar}`, hidden ? gap === 0 : gap > 0, `${gap}`);
          }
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
      }
    }
  }
  await send("Emulation.setScrollbarsHidden", { hidden: false });

  // The input does not move the page. Every shape with a dialog, and two
  // shapes with the other modals.
  const inputCases = [
    ...Object.keys(SHAPES).map((shape) => [shape, "dialog"]),
    ...["plain", "height 100%, body overflow auto"].flatMap((shape) =>
      ["bottom-sheet", "side-sheet", "date-picker"].map((kind) => [shape, kind])
    ),
  ];
  for (const [shape, kind] of inputCases) {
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
      await wheel(...(await panelPoint(kind)));
      await sleep(300);
      const byWheel = await evaluate(`${own}.scrollTop`);
      await evaluate(`${own}.scrollTop = 0; true`);
      await touch(...(await panelPoint(kind)));
      await sleep(300);
      const byTouch = await evaluate(`${own}.scrollTop`);
      check(
        `509 lock, ${shape}, ${kind}: the panel scrolls itself`,
        byWheel > 0 && byTouch > 0,
        `wheel=${byWheel} touch=${byTouch}`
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
  }

  // The lock follows the modals that are open.
  const locked = async (shape = "plain") => {
    await reset(shape);
    await wheel(40, 500);
    await press("PageDown");
    const at = await settled(shape);
    await reset(shape);
    return at === START;
  };
  const follow = async (name, script, want) => {
    await evaluate(`{ ${script} } true`);
    await frame();
    const got = await locked();
    check(`509 lock ${name}: ${want ? "locked" : "free"}`, got === want, `locked=${got}`);
  };
  const two = triggers(["dialog", "bottom-sheet"]);
  const byId = (id) => `document.getElementById("${id}")`;

  await open("plain", two);
  await follow("before any modal", "", false);
  await follow("with a first modal", `document.querySelector("[data-sm-dialog-open]").click()`, true);
  await follow("with two modals", `document.querySelector("[data-sm-sheet-open]").click()`, true);
  await follow("after the outer closed first", `${byId("dlg")}.close()`, true);
  await follow("after the last closed", `${byId("bs")}.close()`, false);

  await open("plain", two);
  await follow("nested, opened", `document.querySelector("[data-sm-dialog-open]").click(); document.querySelector("[data-sm-sheet-open]").click()`, true);
  await follow("after the inner is removed", `${byId("bs")}.closest("surface-sheet").remove()`, true);
  await follow("after the open modal left the document", `${byId("dlg")}.closest("surface-dialog").remove()`, false);

  await open("plain", `${two}<div id="elsewhere"></div>`);
  await follow("before a move", `document.querySelector("[data-sm-dialog-open]").click()`, true);
  await follow("after the modal moved", `${byId("elsewhere")}.append(${byId("dlg")}.closest("surface-dialog"))`, true);
  check("509 lock: a moved dialog is still modal", await isModal("dialog"));
  await follow("after the moved modal closed", `${byId("dlg")}.close()`, false);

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

  await open("plain", `<dialog class="sm-dialog" id="bare"><button>x</button></dialog>`);
  await follow("with a Surface dialog without its element", `${byId("bare")}.showModal()`, true);
  await follow("after it closed", `${byId("bare")}.close()`, false);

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

  // Server-open: modal on load, in the same task as an insertion, with the
  // first focus inside.
  for (const kind of ALL) {
    const { id, first, markup, close } = MODALS[kind];
    await open("plain", markup(true));
    await sleep(20);
    check(`509 server-open ${kind}: modal on load`, await isModal(kind));
    check(`509 server-open ${kind}: first focus on load`, (await focused()) === first, await focused());
    check(`509 server-open ${kind}: the page is locked on load`, await locked());
    await evaluate(`document.querySelector(${JSON.stringify(close)}).focus(); true`);
    await closeByButton(kind);
    check(`509 server-open ${kind}: closes and unlocks`, !(await isModal(kind)) && !(await locked()));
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
    await sleep(20);
    check(`509 server-open ${kind}: first focus after a late script`, (await focused()) === first, await focused());

    await open("plain", behind);
    const inserted = await evaluate(`(() => { document.body.append(document.createRange().createContextualFragment(${JSON.stringify(markup(true))})); return ${now}; })()`);
    check(`509 server-open ${kind}: modal in the task that inserts it`, inserted === "true,false", inserted);
    await sleep(20);
    check(`509 server-open ${kind}: first focus after an insertion`, (await focused()) === first, await focused());
    check(`509 server-open ${kind}: locked after an insertion`, await locked());

    // Focus that the application or the user put inside stays.
    const other = kind === "date-picker" ? "dp-day-16" : null;
    const kept = other ? `document.getElementById("${other}")` : `document.querySelector("#${id} .keep")`;
    const withKeep = other ? markup(true) : markup(true).replace("<p>Text</p>", `<button type="button" class="keep" id="keep">Keep</button>`);
    await open("plain", withKeep, { script: false });
    await evaluate(`${kept}.focus(); true`);
    await evaluate(`(() => { ${js}\n })(); true`);
    await sleep(20);
    check(`509 server-open ${kind}: a late script keeps the focus`, (await isModal(kind)) && (await focused()) === (other || "keep"), await focused());

    await open("plain", "");
    await evaluate(`document.body.append(document.createRange().createContextualFragment(${JSON.stringify(withKeep)})); ${kept}.focus(); true`);
    await sleep(20);
    check(`509 server-open ${kind}: keeps the focus that the application set`, (await isModal(kind)) && (await focused()) === (other || "keep"), await focused());

    await open("plain", "");
    await evaluate(`document.body.append(document.createRange().createContextualFragment(${JSON.stringify(markup(true))})); document.getElementById("${id}").close(); true`);
    await sleep(20);
    check(`509 server-open ${kind}: closed in the same task stays closed`, !(await isModal(kind)) && !(await locked()));
  }

  // A server-open dialog inside a server-open sheet stays on top of it.
  const inner = `<div class="sm-sheet__body">${MODALS.dialog.markup(true, 1)}`;
  const nested = MODALS["bottom-sheet"].markup(true, 1).replace(`<div class="sm-sheet__body">`, inner);
  const onTop = () =>
    evaluate(`(() => { const r = document.querySelector("#dlg-close").getBoundingClientRect(); return document.getElementById("dlg").contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); })()`);
  await open("plain", nested);
  await sleep(20);
  check("509 server-open dialog in a sheet: on top on load", await onTop());
  check("509 server-open dialog in a sheet: holds the focus", (await focused()) === "dlg-close", await focused());

  // With every day out of range, the first control takes the focus.
  const disabled = MODALS["date-picker"].markup(true).replaceAll('class="sm-date-picker__day', 'disabled class="sm-date-picker__day');
  await open("plain", disabled);
  await sleep(20);
  check(
    "509 server-open date-picker with no enabled day: the focus is on a control inside",
    await evaluate(`document.activeElement?.matches("#dp-panel button:not(:disabled)") ?? false`),
    await focused()
  );

  await collect();
  check("509 lock: no error and no content security policy violation", problems.length === 0, [...new Set(problems)].join("; "));
  await send("Emulation.setTouchEmulationEnabled", { enabled: false });
  server.close();
};
