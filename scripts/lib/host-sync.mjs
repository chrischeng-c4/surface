// Issue 577: a host changes an element in place, and the control follows. Real
// keys and clicks before and after each change. The tasks run with those of
// page-lock.mjs, on its pages with a strict content security policy.
import { sleep } from "./cdp.mjs";

export const hostSyncTasks = ({ task, js, MODALS, drawerMarkup }) => {
  const button = (id, attrs = "") => `<button type="button" id="${id}" ${attrs}>${id}</button>`;
  const bar = (...items) => `<div class="triggers">${items.join("")}</div>`;
  const dialog = (id, content = "") =>
    `<surface-dialog data-sm-dialog-id="${id}"><dialog class="sm-dialog" id="${id}"><div class="sm-dialog__surface"><h2 class="sm-dialog__headline">${id}</h2><div class="sm-dialog__content">${content}</div><div class="sm-dialog__actions">${button(`${id}-ok`, "data-sm-dialog-close")}</div></div></dialog></surface-dialog>`;
  const modalSheet = (id, side) =>
    `<surface-sheet data-sm-sheet-id="${id}"><dialog id="${id}" class="sm-sheet sm-sheet--${side} sm-sheet--modal"><div class="sm-sheet__surface"><h2 class="sm-sheet__headline">${id}</h2>${button(`${id}-ok`, "data-sm-sheet-close")}</div></dialog></surface-sheet>`;
  const standardSheet = (open) =>
    `<surface-sheet data-sm-sheet-id="st"><aside id="st" class="sm-sheet sm-sheet--side sm-sheet--standard${open ? " sm-sheet--open" : ""}" data-sm-open="${open}"${open ? "" : " hidden"}><div class="sm-sheet__surface"><input id="st-name" aria-label="Name">${button("st-ok", "data-sm-sheet-close")}</div></aside></surface-sheet>`;
  const standardDrawer = `<surface-drawer data-sm-drawer-id="sd"><div id="sd" class="sm-drawer sm-drawer--standard" data-sm-open="false"><nav class="sm-drawer__panel">${button("sd-in")}</nav></div></surface-drawer>`;

  /** Writes of a host, as the bindings of `live_open` make them. */
  const HOST = `
    window.$ = (id) => document.getElementById(id);
    window.heard = [];
    for (const type of ["input", "change", "close"]) addEventListener(type, (e) => heard.push(type + ":" + (e.target.id || e.target.className)), true);
    window.hostOpen = (id, on) => { const el = $(id);
      if (el.matches(".sm-sheet")) el.classList.toggle("sm-sheet--open", on);
      if (el.matches(".sm-drawer")) el.classList.toggle("sm-drawer--open", on);
      if (el.matches(".sm-sheet--standard, .sm-drawer")) el.setAttribute("data-sm-open", String(on));
      if (el.matches(".sm-sheet--standard")) el.hidden = !on;
      if (el.matches("dialog")) el.toggleAttribute("open", on); };
    window.modal = (id) => $(id).matches(":modal");
    window.top_ = () => document.elementFromPoint(innerWidth / 2, innerHeight / 2)?.closest("dialog")?.id || "page";
    window.heardNow = () => heard.splice(0).join();
    true`;
  const setup = async (tab, body) => {
    await tab.open("plain", body);
    await tab.evaluate(HOST);
  };
  const run = async (tab, code) => {
    await tab.evaluate(`${code}; true`);
    await tab.frame();
  };
  const locked = (tab) => tab.evaluate(`getComputedStyle(document.documentElement).overflow === "hidden"`);
  /** Whole page: how many changes the script still makes once all is settled. */
  const quiet = (tab) =>
    tab.evaluate(`new Promise((resolve) => { let n = 0; const o = new MutationObserver((r) => (n += r.length));
      o.observe(document, { subtree: true, attributes: true, childList: true, characterData: true });
      setTimeout(() => { o.disconnect(); resolve(n); }, 40); })`);
  const reader = (tab, check) => async (name, code, want) => {
    const got = await tab.evaluate(code);
    check(`577 ${name}`, got === want, got === want ? "" : `got ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`);
  };
  const FOCUS = "(document.activeElement.id || document.activeElement.tagName)";

  // --- Dialog and modal sheet ---

  for (const [name, id, markup] of [
    ["dialog", "a", dialog("a")],
    ["bottom sheet", "bs", modalSheet("bs", "bottom")],
    ["side sheet", "ss", modalSheet("ss", "side")],
  ]) {
    task(`host, ${name}`, async (tab, check) => {
      const is = reader(tab, check);
      await setup(tab, bar(button("one"), button("two")) + markup);
      await run(tab, `window.clicks = 0; $("two").onclick = () => clicks++; $("one").focus(); hostOpen("${id}", true)`);
      await is(`${name}: a written open is modal`, `modal("${id}")`, true);
      await is(`${name}: it takes the focus`, FOCUS, `${id}-ok`);
      check(`577 ${name}: the page behind is locked`, await locked(tab));
      check(`577 ${name}: nothing goes on changing`, (await quiet(tab)) === 0);
      await is(`${name}: opening fires no event`, "heardNow()", "");
      await tab.press("Escape");
      await is(`${name}: Escape closes it`, `$("${id}").open + "," + modal("${id}")`, "false,false");
      await is(`${name}: the focus returns to the control that had it`, FOCUS, "one");
      await is(`${name}: one close event`, "heardNow()", `close:${id}`);
      check(`577 ${name}: the page is free again`, !(await locked(tab)));

      await run(tab, `$("two").focus(); hostOpen("${id}", true)`);
      await run(tab, `hostOpen("${id}", false)`);
      await is(`${name}: opens again, and the host closes it`, `$("${id}").open + "," + modal("${id}") + "," + $("${id}").matches(".sm-sheet--open")`, "false,false,false");
      await is(`${name}: the focus returns after the host closed it`, FOCUS, "two");
      await is(`${name}: one close event from the host`, "heardNow()", `close:${id}`);

      await run(tab, `hostOpen("${id}", true)`);
      await tab.clickOn("#two");
      await is(`${name}: a click beside it does not reach the page`, "clicks", 0);
      await is(`${name}: a click beside it closes it`, `$("${id}").open`, false);

      await run(tab, `heardNow(); $("${id}").show()`);
      await is(`${name}: show() stays in place`, `$("${id}").open + "," + modal("${id}")`, "true,false");
      await run(tab, `$("${id}").close()`);
      await run(tab, `$("${id}").open = true`);
      await is(`${name}: a written open after show() and close() is modal`, `modal("${id}")`, true);
      await run(tab, `$("${id}").close(); $("${id}").show(); $("${id}").close(); $("${id}").open = true`);
      await is(`${name}: also in one task`, `modal("${id}")`, true);
    });
  }

  task("host, focus put inside in the same task", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + dialog("a", `<input id="a-name" aria-label="Name">${button("a-late")}`));
    await run(tab, `$("one").focus(); hostOpen("a", true); $("a-late").focus()`);
    await is("the focus of the host inside a dialog stays", FOCUS, "a-late");
    await tab.press("Escape");
    await is("then it returns to the control before", FOCUS, "one");
  });

  task("host, focus put inside a sheet or drawer in the same task", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + standardSheet(false) + standardDrawer + drawerMarkup(false, button("nd-in")));
    for (const [id, inside] of [["st", "st-name"], ["sd", "sd-in"], ["nd", "nd-in"]]) {
      await run(tab, `$("one").focus(); hostOpen("${id}", true); $("${inside}").focus()`);
      await is(`${id}: the focus of the host stays`, FOCUS, inside);
      await run(tab, `hostOpen("${id}", false)`);
      await is(`${id}: then it returns to the control before`, FOCUS, "one");
    }
  });

  task("host, a dialog in a hidden place", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one"), button("two")) + `<div id="panel" hidden>${dialog("a")}${dialog("b")}${drawerMarkup(false, button("nd-in"))}</div>`);
    const PAGE = `[modal("a"), modal("b"), modal("nd"), clicks, ${FOCUS}].join()`;
    await run(tab, `window.clicks = 0; $("two").onclick = () => clicks++; $("one").focus(); hostOpen("b", true); hostOpen("a", true)`);
    await tab.clickOn("#two");
    check("577 hidden place: the page is not locked", !(await locked(tab)));
    await is("hidden place: the page goes on working", PAGE, "false,false,false,1,two");
    await run(tab, `$("panel").hidden = false`);
    await is("shown place: the dialogs are modal, in the order of the writes", `[modal("a"), modal("b"), top_(), ${FOCUS}].join()`, "true,true,a,a-ok");
    await tab.press("Escape");
    await tab.press("Escape");
    await is("shown place: the focus returns", `[$("a").open, $("b").open, ${FOCUS}].join()`, "false,false,two");

    await run(tab, `heardNow(); hostOpen("a", true)`);
    await run(tab, `$("panel").hidden = true`);
    await is("the place is hidden: the dialog closes, once", `[$("a").open, heardNow(), ${FOCUS}].join()`, "false,close:a,two");
    check("577 the place is hidden: the page is free", !(await locked(tab)));

    await run(tab, `$("nd").classList.add("sm-drawer--open")`);
    check("577 hidden place: a drawer does not lock the page", !(await locked(tab)));
    await run(tab, `$("panel").hidden = false`);
    await is("shown place: the drawer is modal", `[modal("nd"), ${FOCUS}].join()`, "true,nd-in");
    await run(tab, `hostOpen("nd", false); $("panel").hidden = true`);
    await run(tab, `hostOpen("a", true)`);
    await run(tab, `hostOpen("a", false)`);
    await run(tab, `$("panel").hidden = false`);
    await is("closed while it waited: it stays closed", `[$("a").open, modal("nd")].join()`, "false,false");
  });

  task("host, a dialog in closed details", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + `<details id="more"><summary>More</summary><div id="part">${dialog("a")}</div></details>`);
    const NOW = `[$("a").open, modal("a"), ${FOCUS}].join()`;
    await run(tab, `$("one").focus(); hostOpen("a", true)`);
    await is("closed details: the dialog waits", NOW, "true,false,one");
    check("577 closed details: the page is not locked", !(await locked(tab)));
    await run(tab, `$("more").open = true`);
    await tab.frame();
    await is("open details: the dialog is modal", NOW, "true,true,a-ok");
    await run(tab, `heardNow(); $("more").open = false`);
    await tab.frame();
    await is("details closed around it: it closes, once", `${NOW} + "," + heardNow()`, "false,false,one,close:a");
    check("577 details closed around it: the page is free", !(await locked(tab)));

    await run(tab, `$("more").open = true; hostOpen("a", true)`);
    await run(tab, `heardNow(); $("part").setAttribute("hidden", "until-found")`);
    await tab.frame();
    await is("hidden until found: it closes, once", `${NOW} + "," + heardNow()`, "false,false,one,close:a");
    await run(tab, `hostOpen("a", true)`);
    await is("hidden until found: it waits", NOW, "true,false,one");
    await run(tab, `$("part").hidden = false`);
    await tab.frame();
    await is("found: it is modal", NOW, "true,true,a-ok");

    await run(tab, `hostOpen("a", false)`);
    await run(tab, `heardNow(); hostOpen("a", true); setTimeout(() => { window.was = modal("a"); $("part").hidden = true; })`);
    await tab.frame();
    await is("hidden before the first frame: it closes", `[was, $("a").open, heardNow()].join()`, "true,false,close:a");
  });

  task("host, a date picker of the server in a hidden place", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + `<div id="panel" hidden>${MODALS["date-picker"].markup(true, 1)}</div>`);
    const NOW = `(() => { const d = document.querySelector(".sm-date-picker__dialog"); return [d.open, d.matches(":modal"), d.contains(document.activeElement)].join(); })()`;
    await is("date picker in a hidden place: it waits", NOW, "true,false,false");
    check("577 date picker in a hidden place: the page is not locked", !(await locked(tab)));
    await run(tab, `$("panel").hidden = false`);
    await tab.frame();
    await is("date picker: it is modal when its place is shown", NOW, "true,true,true");
  });

  task("host, a drawer in a closed dialog", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + dialog("a", drawerMarkup(false, button("nd-in"))));
    await run(tab, `$("one").focus(); hostOpen("nd", true)`);
    check("577 a drawer in a closed dialog does not lock the page", !(await locked(tab)));
    await run(tab, `hostOpen("a", true)`);
    await is("a drawer in a closed dialog opens with it", `[modal("a"), modal("nd"), ${FOCUS}].join()`, "true,true,nd-in");
  });

  task("host, two dialogs", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one"), button("two", `data-sm-dialog-open="a"`)) + dialog("a", button("a-more", `data-sm-dialog-open="b"`)) + dialog("b"));
    // Against the order in the page.
    await run(tab, `$("one").focus(); hostOpen("b", true); hostOpen("a", true)`);
    await is("two dialogs in one task: the last written is on top", `[modal("a"), modal("b"), top_()].join()`, "true,true,a");
    await tab.press("Escape");
    await is("two dialogs: Escape closes only the top one", `[$("a").open, $("b").open, top_()].join()`, "false,true,b");
    await is("two dialogs: the focus is in the lower one", FOCUS, "b-ok");
    await tab.press("Escape");
    await is("two dialogs: the second Escape closes the lower one", `[$("a").open, $("b").open, ${FOCUS}].join()`, "false,false,one");
    await run(tab, `heardNow(); hostOpen("a", true); hostOpen("b", true)`);
    await is("two dialogs: the other order", "top_()", "b");
    await run(tab, `hostOpen("a", false); hostOpen("b", false)`);
    await is("two dialogs closed in one task", `[heardNow(), ${FOCUS}].join()`, "close:a,close:b,one");

    // The lower one goes first.
    await tab.clickOn("#two");
    await run(tab, `$("a-more").focus(); $("a-more").click()`);
    await run(tab, `hostOpen("a", false)`);
    await is("the lower one closed first: the upper one stays", `[$("a").open, modal("b"), top_()].join()`, "false,true,b");
    await tab.press("Escape");
    await is("the lower one closed first: the focus goes to its opener", FOCUS, "two");

    await run(tab, `$("one").focus(); hostOpen("b", true)`);
    await run(tab, `hostOpen("a", true); hostOpen("b", false)`);
    await is("one dialog for another", `[modal("a"), $("b").open, top_()].join()`, "true,false,a");
    await tab.press("Escape");
    await is("one dialog for another: the focus returns to the page", FOCUS, "one");
  });

  task("host, a dialog in a dialog", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + dialog("a", `<p>Text</p>${dialog("b")}`) + dialog("c"));
    await run(tab, `$("one").focus(); hostOpen("b", true); hostOpen("a", true)`);
    await is("the inner dialog is on top, though written first", `[modal("a"), modal("b"), top_()].join()`, "true,true,b");
    await run(tab, `hostOpen("a", false)`);
    await is("the outer dialog closes: the inner one goes with it", `[$("b").open, modal("b"), ${FOCUS}].join()`, "false,false,one");
    check("577 the outer dialog closes: the page is free", !(await locked(tab)));
    await run(tab, `heardNow(); hostOpen("b", true)`);
    check("577 an inner dialog in a closed one does not lock the page", !(await locked(tab)));
    await run(tab, `hostOpen("a", true)`);
    await is("it opens with the outer one, on top", `[modal("a"), modal("b"), top_()].join()`, "true,true,b");
  });

  task("host, the last change wins", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + dialog("a"));
    await run(tab, `$("one").focus(); hostOpen("a", true)`);
    await tab.press("Escape");
    await is("a host that ignores close: it stays closed", `$("a").open`, false);
    await run(tab, `hostOpen("a", true)`);
    await run(tab, `$("a").addEventListener("close", () => hostOpen("a", true), { once: true })`);
    await tab.press("Escape");
    await is("a host that opens it again in close", `[modal("a"), ${FOCUS}].join()`, "true,a-ok");
    await tab.press("Escape");
    await is("and the focus still returns", `[$("a").open, ${FOCUS}].join()`, "false,one");
    await run(tab, `hostOpen("a", true)`);
    await run(tab, `$("a").close(); hostOpen("a", true)`);
    await is("closed and opened in one task", `modal("a")`, true);
    await tab.press("Escape");
    await is("closed and opened in one task: the focus returns", FOCUS, "one");
  });

  task("host, showModal() throws", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + dialog("a"));
    await run(tab, `window.tries = 0; $("a").showModal = () => { if (++tries > 20) return; throw new DOMException("no", "InvalidStateError"); }; hostOpen("a", true)`);
    await is("showModal() throws: tried once, and it stays shown", `[tries, $("a").open].join()`, "1,true");
    await run(tab, `delete $("a").showModal; $("a").close()`);
    await run(tab, `hostOpen("a", true)`);
    await is("showModal() works again: the next open is modal", `modal("a")`, true);
  });

  task("host, showModal() of a drawer throws", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + drawerMarkup(false, button("nd-in")));
    await run(tab, `$("nd").showModal = () => { throw new DOMException("no", "InvalidStateError"); }; hostOpen("nd", true)`);
    await run(tab, `delete $("nd").showModal; hostOpen("nd", false)`);
    await run(tab, `hostOpen("nd", true)`);
    await is("a drawer that failed once is modal the next time", `modal("nd")`, true);
  });

  task("host, an error of one overlay", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + dialog("a") + drawerMarkup(false, button("nd-in")));
    // The error is wanted: keep it from the list of problems of the page.
    await run(tab, `addEventListener("error", () => problems.splice(0)); $("nd").showModal = () => { throw new DOMException("no", "InvalidStateError"); }; $("nd").classList.add("sm-drawer--open"); hostOpen("a", true)`);
    await is("an error of one overlay does not stop the next one", `modal("a")`, true);
  });

  task("host, a modal drawer and a dialog", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + dialog("a") + drawerMarkup(false, button("nd-in")));
    await run(tab, `$("one").focus(); hostOpen("nd", true); hostOpen("a", true)`);
    await is("drawer, then dialog: both modal, the dialog on top", `[modal("nd"), modal("a"), ${FOCUS}].join()`, "true,true,a-ok");
    await tab.press("Escape");
    await is("Escape closes the dialog and not the drawer", `[modal("nd"), $("a").open].join()`, "true,false");
    await tab.press("Escape");
    await is("Escape closes the drawer, the focus returns", `[$("nd").open, ${FOCUS}].join()`, "false,one");
    await run(tab, `hostOpen("a", true); hostOpen("nd", true)`);
    await tab.press("Escape");
    await is("dialog, then drawer: the drawer was on top", `[$("nd").open, modal("a")].join()`, "false,true");
  });

  // --- Standard drawer and sheet ---

  task("host, standard drawer", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("toggle", `data-sm-drawer-toggle="sd"`), button("one")) + standardDrawer);
    const STATE = `[$("sd").matches(".sm-drawer--open"), $("sd").dataset.smOpen, $("toggle").getAttribute("aria-expanded")].join()`;
    await run(tab, `$("one").focus(); hostOpen("sd", true)`);
    await is("standard drawer: the toggle follows", STATE, "true,true,true");
    await is("standard drawer: opening moves no focus", FOCUS, "one");
    await run(tab, `$("sd-in").focus(); hostOpen("sd", false)`);
    await is("standard drawer: the toggle follows a close", STATE, "false,false,false");
    await is("standard drawer: the focus inside returns", FOCUS, "one");
    await tab.clickOn("#toggle");
    await run(tab, `$("sd-in").focus(); $("sd").classList.remove("sm-drawer--open")`);
    await is("standard drawer: only the class changed", `${STATE} + "," + ${FOCUS}`, "false,false,false,toggle");
    await tab.clickOn("#toggle");
    await run(tab, `$("one").focus(); hostOpen("sd", false)`);
    await is("standard drawer: a focus outside stays", FOCUS, "one");
    await run(tab, `hostOpen("sd", true)`);
    await tab.clickOn("#toggle");
    await is("standard drawer: the toggle closes what the host opened and keeps the focus", FOCUS, "toggle");
    await run(tab, `$("sd").hidden = true`);
    await run(tab, `$("sd").hidden = false`);
    await is("standard drawer: a closed one stays closed when the page hides and shows it", STATE, "false,false,false");
    await is("standard drawer: no event", "heardNow()", "");
    check("577 standard drawer: nothing goes on changing", (await quiet(tab)) === 0);
  });

  task("host, standard sheet", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("open", `data-sm-sheet-open="st"`), button("one")) + standardSheet(false));
    await tab.clickOn("#open");
    await run(tab, `$("st-name").focus(); hostOpen("st", false)`);
    await is("standard sheet: one close event from the host", "heardNow()", "close:st");
    await is("standard sheet: the focus inside returns", FOCUS, "open");
    await tab.clickOn("#open");
    await run(tab, `$("one").focus(); hostOpen("st", false); heardNow()`);
    await is("standard sheet: a focus outside stays", FOCUS, "one");
    await run(tab, `hostOpen("st", true)`);
    await run(tab, `$("open").focus()`);
    await run(tab, `$("st-ok").click()`);
    await is("standard sheet: the user closes what the host opened, and a focus outside stays", FOCUS, "open");
    await run(tab, `$("one").focus()`);
    await run(tab, `heardNow(); hostOpen("st", true)`);
    await is("standard sheet: opening moves no focus", FOCUS, "one");
    await run(tab, `$("st").hidden = true`);
    await is("standard sheet: only hidden changed", `[$("st").matches(".sm-sheet--open"), $("st").dataset.smOpen, ${FOCUS}, heardNow()].join()`, "false,false,one,close:st");
    await run(tab, `hostOpen("st", true)`);
    await run(tab, `$("st").addEventListener("close", () => hostOpen("st", true), { once: true }); hostOpen("st", false)`);
    await is("standard sheet: opened again in close", `[$("st").hidden, $("st").matches(".sm-sheet--open"), $("st").dataset.smOpen, heardNow()].join()`, "false,true,true,close:st");
    await run(tab, `hostOpen("st", false)`);
    await is("standard sheet: and the next close of the host counts", "heardNow()", "close:st");
    await run(tab, `hostOpen("st", true); $("st").addEventListener("close", () => hostOpen("st", false))`);
    await run(tab, `$("st-ok").click()`);
    await is("standard sheet: the host that answers close gets no second one", "heardNow()", "close:st");
    check("577 standard sheet: nothing goes on changing", (await quiet(tab)) === 0);
  });

  // --- The other controls ---

  const field = (id, tag) =>
    `<surface-text-field><div class="sm-text-field sm-text-field--outlined${tag ? " sm-text-field--grow" : ""}"><div class="sm-text-field__face">${tag ? `<textarea id="${id}" class="sm-text-field__input" rows="1" placeholder=" "></textarea>` : `<input id="${id}" class="sm-text-field__input" type="text" value="" placeholder=" ">`}<label class="sm-text-field__label" for="${id}">Name</label></div><div class="sm-text-field__below"><p class="sm-text-field__count" data-sm-counter="5">0/5</p></div></div></surface-text-field>`;

  task("host, text field", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(field("tf"), field("area", true)));
    const STATE = `(() => { const r = $("tf").closest(".sm-text-field"), c = r.querySelector("[data-sm-counter]"); return [c.textContent, c.matches(".sm-text-field__count--error"), r.matches(".sm-text-field--over-limit")].join(); })()`;
    const LABEL = `document.querySelector("label[for=tf]").getBoundingClientRect().top`;
    const low = await tab.evaluate(LABEL);
    await run(tab, `$("tf").value = "👩‍👩‍👧 seven"`);
    await is("text field: the counter and its color follow value", STATE, "7/5,true,true");
    await tab.evaluate("Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {}))).then(() => true)");
    const high = await tab.evaluate(LABEL);
    check("577 text field: the label floats", high < low, `${low} -> ${high}`);
    await run(tab, `$("tf").disabled = true`);
    await is("text field: disabled takes the color away", STATE, "7/5,false,false");
    await run(tab, `$("tf").disabled = false`);
    await is("text field: enabled brings it back", STATE, "7/5,true,true");
    await is("text field: no input and no change", "heardNow()", "");
    await run(tab, `$("tf").value = ""; $("tf").focus()`);
    await tab.press("d");
    await is("text field: the user goes on typing", `${STATE} + "," + heardNow()`, "1/5,false,false,input:tf");
    await run(tab, `$("area").defaultValue = "abc"`);
    await is("text field: a default text counts", `$("area").closest(".sm-text-field").querySelector("[data-sm-counter]").textContent`, "3/5");
    // The error state, as the bindings of `live_error` write it.
    const COLOR = `getComputedStyle(document.querySelector("label[for=tf]")).color`;
    const plain = await tab.evaluate(COLOR);
    const error = (on) => `$("tf").closest(".sm-text-field").classList.toggle("sm-text-field--error", ${on}); $("tf").toggleAttribute("aria-invalid", ${on}); if (${on}) $("tf").setAttribute("aria-invalid", "true"); $("tf").value = "${on ? "wrong" : "right"}"`;
    await run(tab, `heardNow(); $("tf").blur()`);
    await run(tab, `heardNow(); ${error(true)}`);
    await tab.evaluate("Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {}))).then(() => true)");
    const wrong = await tab.evaluate(COLOR);
    check("577 text field: the error state shows", wrong !== plain, `${plain} -> ${wrong}`);
    await is("text field: the counter is right in the error state", `${STATE} + "," + $("tf").getAttribute("aria-invalid")`, "5/5,false,false,true");
    await run(tab, error(false));
    await tab.evaluate("Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {}))).then(() => true)");
    const now = await tab.evaluate(COLOR);
    check("577 text field: the error state goes away", now !== wrong, `${wrong} -> ${now}`);
    await is("text field: the error state fires no event", "heardNow()", "");
    check("577 text field: nothing goes on changing", (await quiet(tab)) === 0);
  });

  // React puts its own `value` or `checked` on a control when it takes over the
  // HTML of the server, unless there is one already. Then it hears a change twice.
  task("host, a framework that tracks a value", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(field("tf"), table));
    await run(tab, `window.track = (el, name) => { if (Object.hasOwn(el, name)) return "no tracker";
      const own = Object.getOwnPropertyDescriptor(el.constructor.prototype, name); el.seen = [];
      Object.defineProperty(el, name, { configurable: true, get() { return own.get.call(this); }, set(v) { el.seen.push(v); own.set.call(this, v); } }); return "tracker"; }`);
    await is("the script leaves the value to a framework", `[track($("tf"), "value"), track($("c1"), "checked")].join()`, "tracker,tracker");
    await is("the controls are still inputs", `[$("tf") instanceof HTMLInputElement, $("tf").constructor === HTMLInputElement].join()`, "true,true");
    // It writes the attribute when it takes over.
    await run(tab, `$("tf").setAttribute("value", ""); $("c2").setAttribute("checked", ""); $("c2").removeAttribute("checked")`);
    await run(tab, `track($("c2"), "checked")`);
    await run(tab, `$("tf").value = "ab"`);
    await is("the framework wrote the attribute: its writes count", `[document.querySelector("[data-sm-counter]").textContent, $("tf").seen.splice(0)].join()`, "2/5,ab");
    // A write that nobody sees, and the row beside it.
    await run(tab, `Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "checked").set.call($("c1"), true); $("r1").setAttribute("aria-selected", "true")`);
    await is("a row that is written after its checkbox follows", `[$("r1").matches(".sm-table__row--selected"), $("all").indeterminate].join()`, "true,true");
    await run(tab, `Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "checked").set.call($("c1"), false); $("r1").setAttribute("aria-selected", "false"); $("tf").value = ""; $("tf").seen.length = 0`);
    await tab.evaluate(`$("tf").focus(); true`);
    await tab.press("d");
    await run(tab, `$("tf").value = "abc"; $("c1").focus(); $("c1").checked = true`);
    await is("after the user came, the writes of the framework count", `[document.querySelector("[data-sm-counter]").textContent, $("r1").getAttribute("aria-selected"), $("tf").seen, $("c1").seen].join()`, "3/5,true,abc,true");
    await run(tab, `document.querySelectorAll("surface-text-field, surface-table").forEach((e) => e.remove())`);
  });

  task("host, a table in a table", async (tab, check) => {
    const is = reader(tab, check);
    const inner = table.replaceAll(/id="(all|rows|[rc]\d)"/g, 'id="in-$1"');
    await setup(tab, bar(table.replace("<td>2</td>", `<td>${inner}</td>`)));
    await run(tab, `{ const el = $("in-c1"), own = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "checked"); Object.defineProperty(el, "checked", { configurable: true, get() { return own.get.call(this); }, set(v) { own.set.call(this, v); } }); el.focus(); el.checked = true; }`);
    await is("a table in a table: both see a row of the inner one", `[$("in-r1").getAttribute("aria-selected"), $("in-all").indeterminate, $("all").indeterminate].join()`, "true,true,true");
    check("577 a table in a table: nothing goes on changing", (await quiet(tab)) === 0);
  });

  task("host, a field that grows without field-sizing", async (tab, check) => {
    const is = reader(tab, check);
    await tab.open("plain", bar(field("area", true)), { script: false });
    await tab.evaluate(`CSS.supports = () => false; (() => { ${js}\n })(); ${HOST}`);
    await run(tab, `$("area").value = "a\\nb\\nc"`);
    await is("text field: the height follows value", `$("area").rows`, 3);
  });

  const tabs = `<surface-tabs><div id="tb" class="sm-tabs"><div class="sm-tabs__list" role="tablist">${[1, 2, 3].map((n) => `<button type="button" id="t${n}" class="sm-tabs__tab${n === 1 ? " sm-tabs__tab--active" : ""}" role="tab" aria-selected="${n === 1}" aria-controls="p${n}" tabindex="${n === 1 ? 0 : -1}">${n}</button>`).join("")}</div>${[1, 2, 3].map((n) => `<div id="p${n}" class="sm-tabs__panel" role="tabpanel"${n === 1 ? "" : " hidden"}>${n}</div>`).join("")}</div></surface-tabs>`;
  task("host, tabs", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one"), tabs));
    const STATE = `[1, 2, 3].map((n) => [$("t" + n).getAttribute("aria-selected"), $("t" + n).tabIndex, $("t" + n).matches(".sm-tabs__tab--active"), !$("p" + n).hidden].map((v) => Number(v === true || v === "true" || v === 0)).join("")).join()`;
    await run(tab, `$("one").focus(); $("t1").setAttribute("aria-selected", "false"); $("t2").setAttribute("aria-selected", "true")`);
    await is("tabs: class, Tab stop and panel follow", STATE, "0000,1111,0000");
    await is("tabs: the focus stays", FOCUS, "one");
    await run(tab, `$("t3").setAttribute("aria-selected", "true")`);
    await is("tabs: only the new tab was written", STATE, "0000,0000,1111");
    await is("tabs: no event", "heardNow()", "");
    check("577 tabs: nothing goes on changing", (await quiet(tab)) === 0);
    await tab.press("Tab");
    await is("tabs: Tab goes to the selected tab", FOCUS, "t3");
    await run(tab, `$("p3").tabIndex = 0; $("p3").focus(); $("t2").setAttribute("aria-selected", "true")`);
    await is("tabs: a focus in the panel that goes away moves to the tab", FOCUS, "t2");
    await run(tab, `$("p2").innerHTML = '<div role="tabpanel" id="deep" tabindex="0">x</div>'; $("deep").focus(); $("t3").setAttribute("aria-selected", "true")`);
    await is("tabs: also from a panel of tabs inside it", FOCUS, "t3");
    await run(tab, `$("t3").setAttribute("aria-selected", "true"); $("t3").focus()`);
    await tab.press("ArrowRight");
    await is("tabs: the arrow goes on from it", `${FOCUS} + ":" + ${STATE} + ":" + heardNow()`, "t1:1111,0000,0000:change:tb");
  });

  const row = (n) => `<tr id="r${n}" class="sm-table__row" aria-selected="false"><td data-sm-row-select="true"><input type="checkbox" id="c${n}" aria-label="${n}"></td><td>${n}</td></tr>`;
  const table = `<surface-table><div class="sm-table" tabindex="0"><table class="sm-table__table"><thead><tr><th><span data-sm-select-all="true"><input type="checkbox" id="all" aria-label="All"></span></th><th>Name</th></tr></thead><tbody id="rows">${row(1)}${row(2)}</tbody></table></div></surface-table>`;
  task("host, table", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(table));
    const STATE = `[...document.querySelectorAll("tbody tr")].map((r) => [r.querySelector("input").checked, r.getAttribute("aria-selected") === "true", r.matches(".sm-table__row--selected")].map(Number).join("")).join() + " " + [$("all").checked, $("all").indeterminate].map(Number).join("")`;
    await run(tab, `$("c1").checked = true`);
    await is("table: the row and select all follow checked", STATE, "111,000 01");
    await run(tab, `$("r2").setAttribute("aria-selected", "true")`);
    await is("table: the checkbox follows the row", STATE, "111,111 10");
    await run(tab, `$("c1").checked = false; $("r1").setAttribute("aria-selected", "true"); $("r2").setAttribute("aria-selected", "false"); $("c2").checked = true`);
    await is("table: the checkbox wins in one task", STATE, "000,111 01");
    await is("table: no event", "heardNow()", "");
    check("577 table: nothing goes on changing", (await quiet(tab)) === 0);
    await run(tab, `$("rows").insertAdjacentHTML("beforeend", ${JSON.stringify(row(3))})`);
    await run(tab, `$("c3").checked = true`);
    await is("table: a new row follows too", STATE, "000,111,111 01");
    await run(tab, `$("c1").focus()`);
    await tab.press("ArrowDown");
    await tab.press("Space");
    await is("table: the keys go on, with one change", `${FOCUS} + ":" + ${STATE} + ":" + heardNow()`, "c2:000,000,111 01:input:c2,change:c2");
    await is("table: a row that left is free", `(() => { window.old = $("c3"); $("r3").remove(); return true; })()`, true);
    await tab.frame();
    await is("table: its checkbox is the browser's again", `Object.hasOwn(old, "checked") || Object.getPrototypeOf(old) !== HTMLInputElement.prototype`, false);
  });

  const checkbox = `<surface-checkbox><div class="sm-checkbox sm-checkbox--indeterminate"><input id="cb" class="sm-checkbox__input" type="checkbox" aria-checked="mixed" data-sm-indeterminate="true"><label for="cb">All</label></div></surface-checkbox>`;
  task("host, checkbox", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(checkbox));
    const STATE = `[$("cb").indeterminate, $("cb").getAttribute("aria-checked"), $("cb").parentElement.matches(".sm-checkbox--indeterminate")].join()`;
    await run(tab, `$("cb").removeAttribute("data-sm-indeterminate")`);
    await is("checkbox: no longer mixed", STATE, "false,,false");
    await run(tab, `$("cb").setAttribute("data-sm-indeterminate", "true")`);
    await is("checkbox: mixed again", STATE, "true,mixed,true");
    await is("checkbox: no event", "heardNow()", "");
    await run(tab, `$("cb").addEventListener("change", () => { $("cb").indeterminate = true; }, { once: true })`);
    await tab.clickOn("#cb");
    await is("checkbox: a mixed state that the application sets in change stays", `$("cb").indeterminate`, true);
  });

  const snackbar = `<surface-snackbar><div id="sb" class="sm-snackbar sm-snackbar--open" role="status" data-sm-timeout-ms="150"><span>Saved.</span></div></surface-snackbar>`;
  task("host, snackbar", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, snackbar);
    await run(tab, `$("sb").hidden = true`);
    await is("snackbar: hidden by the host", `$("sb").matches(".sm-snackbar--open")`, false);
    await sleep(200);
    await is("snackbar: no close event for it", "heardNow()", "");
    await tab.evaluate(`$("sb").hidden = false; true`);
    await is("snackbar: shown again", `!$("sb").hidden && $("sb").matches(".sm-snackbar--open")`, true);
    await sleep(250);
    await is("snackbar: its time ran again", `$("sb").hidden + "," + heardNow()`, "true,close:sb");
    await run(tab, `$("sb").setAttribute("data-sm-timeout-ms", "300"); $("sb").hidden = false`);
    await sleep(200);
    await tab.evaluate(`$("sb").hidden = true; $("sb").hidden = false; true`);
    await sleep(180);
    await is("snackbar: hidden and shown in one task starts its time again", `$("sb").hidden`, false);
  });

  const menu = `<surface-menu><div id="mn" class="sm-menu sm-menu--bottom-start"><div class="sm-menu__trigger" data-sm-menu-trigger="true">${button("mt")}</div><div id="ml" class="sm-menu__list" role="menu" hidden><button type="button" class="sm-menu__item" role="menuitem" id="m1">Edit</button><button type="button" class="sm-menu__item" role="menuitem" id="m2">Share</button></div></div></surface-menu>`;
  task("host, menu", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, `<div class="page">${menu}</div>` + bar(button("one"), button("two")));
    const STATE = `[!$("ml").hidden, $("mn").matches(".sm-menu--open"), $("mt").getAttribute("aria-expanded"), $("mn").dataset.smPlacement].join()`;
    await run(tab, `$("one").focus(); $("ml").hidden = false`);
    await is("menu: class, aria-expanded and position follow", STATE, "true,true,true,bottom-start");
    await is("menu: the focus stays", FOCUS, "one");
    await tab.clickOn("#two");
    await is("menu: a click elsewhere closes it", STATE, "false,false,false,bottom-start");
    await run(tab, `$("two").onclick = () => { $("ml").hidden = false; }`);
    await tab.clickOn("#two");
    await is("menu: shown by a click elsewhere, it stays", STATE, "true,true,true,bottom-start");
    await run(tab, `$("m2").focus(); $("ml").hidden = true`);
    await is("menu: hidden with the focus inside", `${STATE} + ":" + ${FOCUS}`, "false,false,false,bottom-start:mt");
    await run(tab, `$("mt").click()`);
    await is("menu: the trigger still works", `${STATE} + ":" + ${FOCUS}`, "true,true,true,bottom-start:m1");
    check("577 menu: nothing goes on changing", (await quiet(tab)) === 0);
  });

  const items = (id) => `<div id="${id}-list" role="menu" class="MENU" hidden><button type="button" role="menuitem" id="${id}-1">Edit</button></div>`;
  const split = `<surface-split-button><div id="sp" class="sm-split-button">${button("sp-lead")}<button type="button" id="sp-trigger" data-sm-split-trigger="true">v</button>${items("sp").replace("MENU", "sm-split-button__menu")}</div></surface-split-button>`;
  const fab = `<surface-fab-menu><div id="fm" class="sm-fab-menu"><button type="button" id="fm-trigger" data-sm-fab-toggle="true" aria-label="Create" data-sm-open-label="Create" data-sm-close-label="Close"><span class="sm-fab-menu__icon-open">+</span><span class="sm-fab-menu__icon-close" hidden>x</span></button>${items("fm").replace("MENU", "sm-fab-menu__list")}</div></surface-fab-menu>`;
  task("host, split button and FAB menu", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one")) + `<div class="page">${split}${fab}</div>`);
    await run(tab, `$("one").focus(); $("sp-list").hidden = false; $("fm-list").hidden = false`);
    const STATE = `[$("sp").matches(".sm-split-button--open"), $("sp-trigger").getAttribute("aria-expanded"), $("fm").matches(".sm-fab-menu--open"), $("fm-trigger").getAttribute("aria-expanded"), $("fm-trigger").getAttribute("aria-label"), !document.querySelector(".sm-fab-menu__icon-close").hidden, ${FOCUS}].join()`;
    await is("split button and FAB menu shown", STATE, "true,true,true,true,Create,true,one");
    await run(tab, `$("sp-list").hidden = true; $("fm-list").hidden = true`);
    await is("split button and FAB menu hidden", STATE, "false,false,false,false,Create,false,one");
  });

  // --- Nothing is left ---

  task("host, removed elements", async (tab, check) => {
    const is = reader(tab, check);
    await setup(tab, bar(button("one"), field("tf"), table) + dialog("a") + standardSheet(true));
    await run(tab, `$("one").focus(); hostOpen("a", true)`);
    await run(tab, `window.kept = ["a", "tf", "c1", "st"].map($); document.querySelectorAll("surface-dialog, surface-text-field, surface-table, surface-sheet").forEach((e) => e.remove())`);
    check("577 a removed modal leaves the page free", !(await locked(tab)));
    await is("removed: the nodes have the properties of the browser", `kept.map((e) => ["show", "close", "value", "checked"].filter((n) => Object.hasOwn(e, n)).join("+") + (Object.getPrototypeOf(e) === e.constructor.prototype)).join()`, "true,true,true,true");
    await run(tab, `kept[1].value = "too long"; kept[2].checked = true; kept[3].hidden = true; document.body.append(kept[0]); kept[0].removeAttribute("open")`);
    await run(tab, `kept[0].setAttribute("open", "")`);
    await is("removed: nothing follows any more", `[kept[0].matches(":modal"), kept[1].closest(".sm-text-field").querySelector("[data-sm-counter]").textContent, kept[2].closest("tr").getAttribute("aria-selected"), kept[3].matches(".sm-sheet--open")].join()`, "false,0/5,false,true");
    await is("removed: no event", "heardNow()", "");
  });
};
