// The handle of a bottom sheet (issue 509): a button that closes it, and that
// can be dragged down, with real mouse, pen, touch and key input. The tasks run
// with those of page-lock.mjs, on its pages with a strict content security
// policy.
import { sleep } from "./cdp.mjs";

const HANDLE = `<span class="sm-sheet__handle"></span>`;
const BUTTON = `<button type="button" class="sm-sheet__handle-wrap" aria-label="Dismiss sheet">${HANDLE}</button>`;
const STRIP = `<div class="sm-sheet__handle-wrap" aria-hidden="true">${HANDLE}</div>`;

export const sheetTasks = ({ task }) => {
  /** A bottom sheet, as the Rust builder writes it. */
  const sheet = ({ open = false, handle = BUTTON, scrim = true, long = 2, body = "" } = {}) =>
    `<surface-sheet class="sm-sheet-host" data-sm-sheet-id="bs"><dialog id="bs" class="sm-sheet sm-sheet--bottom sm-sheet--modal${open ? " sm-sheet--open" : ""}" aria-label="Filter"${open ? " open" : ""}${scrim ? "" : ` data-sm-close-on-backdrop="false"`}><div class="sm-sheet__surface">${handle}<div class="sm-sheet__header"><h2 class="sm-sheet__headline">Filter</h2><button type="button" class="sm-sheet__close" id="bs-close" aria-label="Close" data-sm-sheet-close>x</button></div><div class="sm-sheet__body">${body}${"<p>Text</p>".repeat(long)}</div></div></dialog></surface-sheet>`;
  // Fixed, so that it is in the window on the tall page.
  const opener = `<div class="triggers"><button type="button" id="opener" data-sm-sheet-open="bs">Open</button></div>`;

  const SEL = "#bs button.sm-sheet__handle-wrap";
  /** Past the tasks and animations that the last input started. */
  const rest = (tab) =>
    tab.evaluate(
      "new Promise((r) => requestAnimationFrame(() => setTimeout(() => requestAnimationFrame(() => r(true)), 30))).then(() => Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {})))).then(() => true)"
    );
  const isOpen = (tab) => tab.evaluate(`document.getElementById("bs").open`);
  const top = (tab) => tab.evaluate(`Math.round(document.querySelector("#bs .sm-sheet__surface").getBoundingClientRect().top)`);
  const closes = (tab) => tab.evaluate("window.closes");
  const value = (tab) => tab.evaluate(`document.getElementById("bs").returnValue`);
  /** What a drag may leave on the sheet: nothing. */
  const leftovers = (tab) =>
    tab.evaluate(`(() => { const d = document.getElementById("bs"); const s = d.querySelector(".sm-sheet__surface");
      return [d.matches(".sm-sheet--dragged"), !!d.querySelector(".sm-sheet__handle-wrap--dragging"), s.getAttribute("style"), d.getAttribute("data-sm-drag"), document.adoptedStyleSheets.length].join(); })()`);
  const NOTHING = "false,false,,,0";
  const state = async (tab) => `open=${await isOpen(tab)} closes=${await closes(tab)} returnValue=${await value(tab)}`;

  /** Count `close` events, and record the pointer events that reach the handle. */
  const watch = (tab) =>
    tab.evaluate(`window.closes = 0; window.seen = []; const d = document.getElementById("bs");
      d.addEventListener("close", () => window.closes++);
      for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel"]) d.addEventListener(type, (e) => window.seen.push(e.type + ":" + e.pointerType + ":" + e.pointerId), true); true`);
  const openByClick = async (tab) => {
    await tab.clickOn("#opener");
    await rest(tab);
    // Else every "it closes" below would pass on a sheet that never opened.
    if (!(await isOpen(tab))) throw new Error("the sheet did not open");
  };
  const start = async (tab, options) => {
    await tab.open("plain", `${opener}${sheet(options)}`);
    await watch(tab);
    await openByClick(tab);
  };
  const reopen = async (tab) => {
    if (!(await isOpen(tab))) await openByClick(tab);
    await tab.evaluate(`window.closes = 0; window.seen = []; document.getElementById("bs").returnValue = ""; true`);
  };
  const handleAt = async (tab, selector = SEL) => (await tab.center(selector))?.map(Math.round) || null;

  // Drags. `moves` are offsets from the start; `during` runs before the release.
  const byMouse = (pointerType) => async (tab, from, moves, during) => {
    const [x, y] = from;
    const at = (type, dx, dy, buttons) =>
      tab.mouse(type, x + dx, y + dy, { button: "left", buttons, clickCount: 1, pointerType });
    await at("mouseMoved", 0, 0, 0);
    await at("mousePressed", 0, 0, 1);
    for (const [dx, dy] of moves) await at("mouseMoved", dx, dy, 1);
    await tab.frame();
    if (during) await during();
    const [dx, dy] = moves.at(-1) || [0, 0];
    await at("mouseReleased", dx, dy, 0);
    await rest(tab);
  };
  const touches = (tab, type, points) =>
    tab.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y, id = 0]) => ({ x, y, id })) });
  const byTouch = async (tab, from, moves, during) => {
    const [x, y] = from;
    await touches(tab, "touchStart", [[x, y]]);
    for (const [dx, dy] of moves) {
      await touches(tab, "touchMove", [[x + dx, y + dy]]);
      await tab.frame();
    }
    if (during) await during();
    // It rests before it lifts, so that there is no fling.
    await sleep(100);
    await touches(tab, "touchEnd", []);
    await rest(tab);
  };
  const INPUTS = { mouse: byMouse("mouse"), pen: byMouse("pen"), touch: byTouch };
  /** To `dx`, `dy` in five steps. */
  const to = (dx, dy) => [1, 2, 3, 4, 5].map((i) => [Math.round((dx * i) / 5), Math.round((dy * i) / 5)]);

  for (const [name, drag] of Object.entries(INPUTS)) {
    task(`sheet handle, drag by ${name}`, async (tab, check) => {
      const { focused } = tab;
      await start(tab);
      const rested = await top(tab);
      const from = await handleAt(tab);
      check(`509 sheet, ${name}: the handle is shown`, from !== null);
      if (!from) return;

      let during = null;
      let layer = null;
      const fill = () => tab.evaluate(`getComputedStyle(document.querySelector(${JSON.stringify(SEL)})).backgroundColor`);
      await drag(tab, from, to(0, 40), async () => {
        during = await top(tab);
        layer = await fill();
      });
      check(`509 sheet, ${name}: the dragged state layer is 16 percent`, /\/ 0\.16\)$/.test(layer), layer);
      check(`509 sheet, ${name}: no dragged layer after it`, !(await tab.evaluate(`!!document.querySelector(".sm-sheet__handle-wrap--dragging")`)));
      const seen = await tab.evaluate("window.seen");
      check(`509 sheet, ${name}: control, the input reaches the handle`, seen.includes(seen.find((s) => s.startsWith(`pointermove:${name}:`))), seen.slice(0, 4).join());
      check(`509 sheet, ${name}: the sheet moves with a drag of 40 px`, during === rested + 40, `${rested}->${during}`);
      check(`509 sheet, ${name}: 40 px goes back`, (await isOpen(tab)) && (await top(tab)) === rested, `${await state(tab)} top=${await top(tab)}`);
      check(`509 sheet, ${name}: nothing stays after it went back`, (await leftovers(tab)) === NOTHING, await leftovers(tab));
      check(`509 sheet, ${name}: 40 px fires no close`, (await closes(tab)) === 0, await state(tab));

      for (const [what, moves] of [
        ["56 px", to(0, 56)],
        ["a drag up", to(0, -80)],
        ["a drag sideways", to(90, 0)],
        ["a drag down and back to the start", [...to(0, 100), ...to(0, 0)]],
        ["a drag that ends on the scrim above", to(0, -(from[1] - 20))],
      ]) {
        await reopen(tab);
        await drag(tab, await handleAt(tab), moves);
        check(`509 sheet, ${name}: ${what} keeps it open`, (await isOpen(tab)) && (await closes(tab)) === 0, await state(tab));
        check(`509 sheet, ${name}: ${what} leaves it at its place`, (await top(tab)) === rested, `${rested}->${await top(tab)}`);
      }

      for (const [what, moves] of [
        ["57 px", to(0, 57)],
        ["72 px", to(0, 72)],
        ["a drag that ends outside, past the side of the sheet", to(-(from[0] - 20), 150)],
      ]) {
        await reopen(tab);
        await drag(tab, await handleAt(tab), moves);
        check(`509 sheet, ${name}: ${what} closes`, !(await isOpen(tab)), await state(tab));
        check(`509 sheet, ${name}: ${what} fires close once`, (await closes(tab)) === 1, await state(tab));
        check(`509 sheet, ${name}: ${what} has returnValue drag`, (await value(tab)) === "drag", await state(tab));
        check(`509 sheet, ${name}: ${what} returns the focus`, (await focused()) === "opener", await focused());
        check(`509 sheet, ${name}: nothing stays after ${what}`, (await leftovers(tab)) === NOTHING, await leftovers(tab));
      }
      await reopen(tab);
      check(`509 sheet, ${name}: reopened, it starts at its place`, (await top(tab)) === rested, `${rested}->${await top(tab)}`);
    });
  }

  for (const [name, press] of [
    ["a click", (tab) => tab.clickOn(SEL)],
    ["a touch tap", async (tab) => byTouch(tab, await handleAt(tab), [])],
    ["a tap that moves 3 px", async (tab) => byTouch(tab, await handleAt(tab), [[0, 3]])],
    ["Enter", async (tab) => (await tab.evaluate(`document.querySelector(${JSON.stringify(SEL)}).focus(); true`), tab.press("Enter"))],
    ["Space", async (tab) => (await tab.evaluate(`document.querySelector(${JSON.stringify(SEL)}).focus(); true`), tab.press("Space"))],
  ]) {
    task(`sheet handle, ${name}`, async (tab, check) => {
      const { focused } = tab;
      await start(tab);
      if (!(await handleAt(tab))) return check(`509 sheet, ${name}: the handle is shown`, false);
      await press(tab);
      await rest(tab);
      check(`509 sheet, ${name} on the handle closes`, !(await isOpen(tab)), await state(tab));
      check(`509 sheet, ${name}: close once`, (await closes(tab)) === 1, await state(tab));
      check(`509 sheet, ${name}: returnValue is dismiss`, (await value(tab)) === "dismiss", await state(tab));
      check(`509 sheet, ${name}: the focus returns`, (await focused()) === "opener", await focused());
    });
  }

  // The canvas rule: under 6 px on each axis is a press (`drag_motion.rs`).
  for (const [name, drag] of [["mouse", INPUTS.mouse], ["touch", byTouch]]) {
    for (const [what, move, closed] of [
      ["5 px down", [0, 5], true],
      ["5 px on each axis", [5, 5], true],
      ["6 px down", [0, 6], false],
      ["6 px sideways", [6, 0], false],
    ]) {
      task(`sheet handle, ${name}, a pointer that moves ${what}`, async (tab, check) => {
        await start(tab);
        const from = await handleAt(tab);
        if (!from) return check(`509 sheet, ${name}, ${what}: the handle is shown`, false);
        await drag(tab, from, [move]);
        const ok = closed
          ? !(await isOpen(tab)) && (await closes(tab)) === 1 && (await value(tab)) === "dismiss"
          : (await isOpen(tab)) && (await closes(tab)) === 0;
        check(`509 sheet, ${name}: ${what} is ${closed ? "a press and closes once" : "a drag and keeps it open"}`, ok, await state(tab));
      });
    }
  }

  task("sheet handle, a second finger on it while the first is on the text", async (tab, check) => {
    // Two fingers: see `spent` in page-lock.mjs.
    tab.spent = true;
    await start(tab);
    const rested = await top(tab);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, finger on the text: the handle is shown", false);
    const [x, y] = from;
    const text = [...(await tab.center("#bs .sm-sheet__body p")).map(Math.round), 0];
    const second = (dy) => [x, y + dy, 1];
    await touches(tab, "touchStart", [text]);
    await touches(tab, "touchStart", [text, second(0)]);
    for (const dy of [40, 80, 120]) await touches(tab, "touchMove", [text, second(dy)]);
    await tab.frame();
    const onHandle = await tab.evaluate(`window.seen.some((s) => s.startsWith("pointerdown:touch"))`);
    check("509 sheet: control, the second finger reaches the sheet", onHandle);
    check("509 sheet: a second finger on the handle does not move it", (await top(tab)) === rested, `${rested}->${await top(tab)}`);
    await touches(tab, "touchEnd", []);
    await rest(tab);
    check("509 sheet: and the sheet stays open", (await isOpen(tab)) && (await closes(tab)) === 0, await state(tab));
  });

  task("sheet handle, a click after a drag that went back", async (tab, check) => {
    await start(tab);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, click after a drag: the handle is shown", false);
    await INPUTS.mouse(tab, from, to(0, 30));
    check("509 sheet: a short drag is no click", await isOpen(tab), await state(tab));
    await tab.clickOn(SEL);
    await rest(tab);
    check("509 sheet: the click after it closes", !(await isOpen(tab)) && (await value(tab)) === "dismiss", await state(tab));
    check("509 sheet: a drag selects no text", (await tab.evaluate("String(getSelection())")) === "");
  });

  task("sheet handle, the right button", async (tab, check) => {
    await start(tab);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, right button: the handle is shown", false);
    const [x, y] = from;
    const at = (type, dy, buttons) => tab.mouse(type, x, y + dy, { button: "right", buttons, clickCount: 1 });
    await at("mousePressed", 0, 2);
    await at("mouseMoved", 100, 2);
    await at("mouseReleased", 100, 0);
    await rest(tab);
    check("509 sheet: the right button does not drag", await isOpen(tab), await state(tab));
  });

  task("sheet handle, a cancelled pointer", async (tab, check) => {
    await start(tab);
    const rested = await top(tab);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, cancel: the handle is shown", false);
    const [x, y] = from;
    await touches(tab, "touchStart", [[x, y]]);
    for (const dy of [30, 60, 100]) await touches(tab, "touchMove", [[x, y + dy]]);
    await tab.frame();
    const during = await top(tab);
    await touches(tab, "touchCancel", []);
    await rest(tab);
    check("509 sheet: control, the browser cancels the pointer", (await tab.evaluate(`window.seen.some((s) => s.startsWith("pointercancel"))`)));
    check("509 sheet: it moved before the cancel", during === rested + 100, `${rested}->${during}`);
    check("509 sheet: a cancelled pointer goes back", (await isOpen(tab)) && (await top(tab)) === rested && (await closes(tab)) === 0, `${await state(tab)} top=${await top(tab)}`);
    await byTouch(tab, await handleAt(tab), to(0, 80));
    check("509 sheet: the next drag works", !(await isOpen(tab)), await state(tab));
  });

  task("sheet handle, a second finger", async (tab, check) => {
    // Two fingers: see `spent` in page-lock.mjs.
    tab.spent = true;
    await start(tab);
    const rested = await top(tab);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, second finger: the handle is shown", false);
    const [x, y] = from;
    const first = (dy) => [x, y + dy, 0];
    const second = (dy) => [x + 20, y + dy, 1];
    await touches(tab, "touchStart", [first(0)]);
    await touches(tab, "touchMove", [first(30)]);
    await tab.frame();
    await touches(tab, "touchStart", [first(30), second(0)]);
    await touches(tab, "touchMove", [first(30), second(200)]);
    await tab.frame();
    const downs = await tab.evaluate(`new Set(window.seen.filter((s) => s.startsWith("pointerdown")).map((s) => s.split(":")[2])).size`);
    check("509 sheet: control, the second finger reaches the handle", downs === 2, `${downs}`);
    check("509 sheet: a second finger does not move it", (await top(tab)) === rested + 30, `${rested}->${await top(tab)}`);
    await touches(tab, "touchEnd", []);
    await rest(tab);
    check("509 sheet: both lift, it goes back", (await isOpen(tab)) && (await top(tab)) === rested && (await closes(tab)) === 0, `${await state(tab)} top=${await top(tab)}`);
  });

  task("sheet handle, long content", async (tab, check) => {
    const { evaluate, position, reset } = tab;
    await start(tab, { long: 60 });
    await reset("plain");
    const scroll = () => evaluate(`Math.round(document.querySelector("#bs .sm-sheet__surface").scrollTop)`);
    const [w, h] = await evaluate("[innerWidth, innerHeight]");
    await byTouch(tab, [w / 2, h - 40], to(0, -150));
    check("509 sheet, long: a finger on the content scrolls it", (await scroll()) > 0, `${await scroll()}`);
    check("509 sheet, long: and leaves the sheet open", await isOpen(tab), await state(tab));
    check("509 sheet, long: the page stays still", (await position("plain")) === 500, `${await position("plain")}`);
    await evaluate(`document.querySelector("#bs .sm-sheet__surface").scrollTop = 0; true`);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, long: the handle is shown", false);
    let sideways = null;
    await byTouch(tab, from, to(0, 40), async () => {
      sideways = await evaluate(`(() => { const d = document.getElementById("bs"); return [getComputedStyle(d).overflowY, d.scrollTop].join(); })()`);
    });
    check("509 sheet, long: the dialog gets no scroll box during a drag", sideways === "visible,0", sideways);
    check("509 sheet, long: a drag does not scroll the content", (await scroll()) === 0 && (await position("plain")) === 500, `${await scroll()} ${await position("plain")}`);
    await byTouch(tab, await handleAt(tab), to(0, 80));
    check("509 sheet, long: a drag closes it", !(await isOpen(tab)), await state(tab));
  });

  task("sheet handle, a sheet that the server rendered open", async (tab, check) => {
    const { focused, frame, isModal } = tab;
    await tab.open("plain", `${opener}${sheet({ open: true })}`);
    await watch(tab);
    await frame();
    await rest(tab);
    check("509 sheet, server-open: modal", await isModal("bottom-sheet"));
    check("509 sheet, server-open: the close button has the focus, not the handle", (await focused()) === "bs-close", await focused());
    const rested = await top(tab);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, server-open: the handle is shown", false);
    await INPUTS.mouse(tab, from, to(0, 80));
    check("509 sheet, server-open: a drag closes it", !(await isOpen(tab)) && (await closes(tab)) === 1, await state(tab));
    await openByClick(tab);
    check("509 sheet, server-open, reopened: at its place", (await top(tab)) === rested, `${rested}->${await top(tab)}`);
  });

  for (const [what, options, want] of [
    ["opened by a click", {}, "bs-close"],
    ["with autofocus", { body: `<input id="field" autofocus>` }, "field"],
  ]) {
    task(`sheet handle, first focus ${what}`, async (tab, check) => {
      const { focused, press } = tab;
      await start(tab, options);
      check(`509 sheet, first focus ${what}`, (await focused()) === want, await focused());
      await tab.evaluate(`document.getElementById("bs-close").focus(); true`);
      await press("Tab", 8);
      const at = await tab.evaluate(`document.activeElement.matches(${JSON.stringify(SEL)})`);
      check(`509 sheet, ${what}: the handle is the Tab stop before the close button`, at, await focused());
    });
  }

  task("sheet handle, closed in the middle of a drag", async (tab, check) => {
    await start(tab);
    const rested = await top(tab);
    const from = await handleAt(tab);
    if (!from) return check("509 sheet, closed mid-drag: the handle is shown", false);
    await INPUTS.mouse(tab, from, to(0, 90), () => tab.press("Escape"));
    check("509 sheet: Escape in a drag closes once", !(await isOpen(tab)) && (await closes(tab)) === 1 && (await value(tab)) === "escape", await state(tab));
    await openByClick(tab);
    check("509 sheet: reopened after it, at its place", (await top(tab)) === rested, `${rested}->${await top(tab)}`);
  });

  for (const reduced of [false, true]) {
    task(`sheet handle, back ${reduced ? "with" : "without"} reduced motion`, async (tab, check) => {
      const { send, evaluate, frame } = tab;
      await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: reduced ? "reduce" : "no-preference" }] });
      try {
        await start(tab);
        const rested = await top(tab);
        const from = await handleAt(tab);
        if (!from) return check(`509 sheet, reduced=${reduced}: the handle is shown`, false);
        const [x, y] = from;
        const at = (type, dy, buttons) => tab.mouse(type, x, y + dy, { button: "left", buttons, clickCount: 1 });
        await at("mousePressed", 0, 1);
        await at("mouseMoved", 50, 1);
        await frame();
        // Animations that the release starts, the CSS enter animation aside.
        await evaluate(`window.started = 0; const real = Element.prototype.animate; Element.prototype.animate = function (...a) { window.started++; window.slide = real.apply(this, a); window.slide.pause(); window.slide.currentTime = 0; return window.slide; }; true`);
        await at("mouseReleased", 50, 0);
        await frame();
        const started = await evaluate("window.started");
        check(`509 sheet: ${reduced ? "no slide back under reduced motion" : "it slides back"}`, started === (reduced ? 0 : 1), `${started}`);
        if (started) {
          const overflow = await evaluate(`getComputedStyle(document.getElementById("bs")).overflowY`);
          check("509 sheet: the slide starts where the finger left it", (await top(tab)) === rested + 50, `${rested}->${await top(tab)}`);
          check("509 sheet: no scroll box while it slides", overflow === "visible", overflow);
          await evaluate(`window.slide.finish(); true`);
        }
        await rest(tab);
        check(`509 sheet, reduced=${reduced}: nothing stays`, (await leftovers(tab)) === NOTHING, await leftovers(tab));
        check(`509 sheet, reduced=${reduced}: at its place`, (await top(tab)) === rested, `${rested}->${await top(tab)}`);
      } finally {
        await send("Emulation.setEmulatedMedia", { features: [] });
      }
    });
  }

  task("sheet handle, sheets that do not close by their scrim", async (tab, check) => {
    await start(tab, { handle: STRIP, scrim: false });
    const rested = await top(tab);
    const from = await handleAt(tab, "#bs .sm-sheet__handle-wrap");
    check("509 sheet, no scrim close: the strip is shown", from !== null && from[1] > 0, `${from}`);
    await INPUTS.mouse(tab, from, to(0, 100));
    await byTouch(tab, from, to(0, 100));
    await tab.clickOn("#bs .sm-sheet__handle-wrap");
    await rest(tab);
    check("509 sheet, no scrim close: drag and click do nothing", (await isOpen(tab)) && (await top(tab)) === rested && (await closes(tab)) === 0, await state(tab));
  });

  task("sheet handle without the script", async (tab, check) => {
    const { evaluate, frame } = tab;
    const shown = (selector) => evaluate(`document.querySelector(${JSON.stringify(selector)}).getClientRects().length > 0`);
    await tab.open("plain", sheet({ open: true }), { script: false });
    await frame();
    check("509 sheet, no script: control, the sheet is shown", await shown("#bs-close"));
    check("509 sheet, no script: the handle button is not shown", !(await shown(SEL)));
    await tab.open("plain", sheet({ open: true, handle: STRIP, scrim: false }), { script: false });
    await frame();
    check("509 sheet, no script: the strip of the other sheets stays", await shown("#bs .sm-sheet__handle-wrap"));
  });
};
