// The modal navigation drawer (issue 509): a `<dialog>` with real keys and
// pointer input. The tasks run with those of page-lock.mjs, which also covers
// the drawer as one of its kinds of modal.

export const drawerTasks = ({ task, js, MODALS, drawerMarkup }) => {
  const link = (id, attrs = "") =>
    `<li class="sm-drawer__item"><a class="sm-drawer__link" id="${id}" href="#${id}" ${attrs}>${id}</a></li>`;
  const list = (...items) => `<ul class="sm-drawer__list">${items.join("")}</ul>`;
  const CLOSE = `<button type="button" id="nd-close" data-sm-drawer-close>Close</button>`;
  const PLAIN = CLOSE + list(link("home"), link("mail"));
  const CURRENT = CLOSE + list(link("home"), link("mail", `aria-current="page"`));
  const toggle = `<button type="button" id="toggle" data-sm-drawer-toggle="nd">Drawer</button>`;
  const behind = `<button type="button" id="behind">Behind</button>`;
  // Past the 300 px of the drawer.
  const bar = `<div class="triggers">${toggle}${behind}</div>`;
  const page = (content, open = false) => bar + drawerMarkup(open, content);

  const STATE = `(() => { const d = document.getElementById("nd"); return [d.matches(":modal"), d.open, d.classList.contains("sm-drawer--open"), d.dataset.smOpen, document.getElementById("toggle")?.getAttribute("aria-expanded")].join(); })()`;
  const OPEN = "true,true,true,true,true";
  const CLOSED = "false,false,false,false,false";
  const state = (tab) => tab.evaluate(STATE);
  const inside = (tab) => tab.evaluate(`document.getElementById("nd").contains(document.activeElement)`);
  const locked = (tab) => tab.evaluate(`getComputedStyle(document.documentElement).overflow === "hidden"`);
  const openIt = async (tab, body) => {
    await tab.open("plain", body);
    await tab.clickOn("#toggle");
    await tab.frame();
  };

  task("drawer, opened by a click", async (tab, check) => {
    const { evaluate, open, focused, press, frame } = tab;
    await open("plain", page(PLAIN));
    check("509 drawer closed: the toggle says so", (await state(tab)) === CLOSED, await state(tab));
    const at = await evaluate(`(() => { document.getElementById("toggle").click(); return ${STATE}; })()`);
    check("509 drawer: modal at the click", at === OPEN, at);
    await frame();
    const { result } = await tab.send("Accessibility.getFullAXTree");
    const named = result.nodes.filter((n) => !n.ignored && n.name?.value === "Main").map((n) => n.role.value);
    check("509 drawer: the dialog has the name, once", named.join() === "dialog", named.join());
    check("509 drawer: the first control takes the focus", (await focused()) === "nd-close", await focused());
    const inert = await evaluate(`(() => { document.getElementById("behind").focus(); return document.activeElement?.id !== "behind"; })()`);
    check("509 drawer: the page behind takes no focus", inert);
    check("509 drawer: the page is locked", await locked(tab));

    const seen = [];
    for (const shift of [0, 8]) {
      for (let i = 0; i < 6; i += 1) {
        await press("Tab", shift);
        // At its ends Chrome may give the focus to the browser: `body`.
        if (!(await inside(tab)) && (await focused()) !== "BODY") seen.push(await focused());
      }
    }
    check("509 drawer: Tab does not leave it for the page", seen.length === 0, seen.join());

    await evaluate(`document.getElementById("home").focus(); true`);
    await press("Escape");
    await frame();
    check("509 drawer: Escape closes it", (await state(tab)) === CLOSED, await state(tab));
    check("509 drawer: Escape returns the focus to the toggle", (await focused()) === "toggle", await focused());
    check("509 drawer: the page is free after it", !(await locked(tab)));
  });

  for (const [name, content, want] of [
    ["the current destination", CURRENT, "mail"],
    ["autofocus", CURRENT.replace(`id="home"`, `id="home" autofocus`), "home"],
    ["no control but links", list(link("home"), link("mail")), "home"],
  ]) {
    task(`drawer, first focus: ${name}`, async (tab, check) => {
      const { open, frame, focused } = tab;
      await openIt(tab, page(content));
      check(`509 drawer, first focus by a click: ${name}`, (await focused()) === want, await focused());
      await open("plain", page(content, true));
      await frame();
      check(`509 drawer, first focus of a server-open one: ${name}`, (await focused()) === want, await focused());
    });
  }

  task("drawer, a current destination low in a long list", async (tab, check) => {
    const { evaluate, open, frame, focused } = tab;
    const links = Array.from({ length: 40 }, (_, i) => link(`d${i}`));
    links.push(link("last", `aria-current="page"`));
    const seen = () => evaluate(`(() => { const r = document.getElementById("last").getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight; })()`);
    await openIt(tab, page(CLOSE + list(...links)));
    check("509 drawer, long list: the current destination is focused and in view", (await focused()) === "last" && (await seen()), await focused());
    await open("plain", page(CLOSE + list(...links), true));
    await frame();
    check("509 drawer, long list, server-open: in view", (await focused()) === "last" && (await seen()), await focused());
  });

  task("drawer, scrim and panel", async (tab, check) => {
    const { evaluate, frame, clickAt, focused, center } = tab;
    await openIt(tab, page(PLAIN));
    const [w, h] = await evaluate(`[innerWidth, innerHeight]`);
    await clickAt(150, h - 100);
    await frame();
    check("509 drawer: a press on the panel keeps it open", (await state(tab)) === OPEN, await state(tab));
    await clickAt(w - 40, h - 100);
    await frame();
    check("509 drawer: a press on the scrim closes it", (await state(tab)) === CLOSED, await state(tab));
    check("509 drawer: the focus returns after the scrim", (await focused()) === "toggle", await focused());
  });

  task("drawer, links", async (tab, check) => {
    const { evaluate, frame, clickOn, focused } = tab;
    await openIt(tab, page(CLOSE + list(link("home"), link("bye", "data-sm-drawer-close"))));
    await clickOn("#home");
    await frame();
    check("553 drawer: a destination closes it and navigates", (await state(tab)) === CLOSED && (await evaluate("location.hash")) === "#home", await state(tab));
    await clickOn("#toggle");
    await frame();
    await clickOn("#bye");
    await frame();
    check("509 drawer: a link that closes it", (await state(tab)) === CLOSED, await state(tab));
    check("509 drawer: the focus returns after the link", (await focused()) === "toggle", await focused());
  });

  // What a re-render of the server writes, and what the application may change.
  const byServer = (open) =>
    `{ const d = document.getElementById("nd"); d.className = "sm-drawer sm-drawer--modal${open ? " sm-drawer--open" : ""}"; d.setAttribute("data-sm-open", "${open}"); ${open ? `d.setAttribute("open", "")` : `d.removeAttribute("open")`}; }`;
  const changes = {
    "the server": [byServer(true), byServer(false)],
    "the class": [
      `document.getElementById("nd").classList.add("sm-drawer--open")`,
      `document.getElementById("nd").classList.remove("sm-drawer--open")`,
    ],
    "data-sm-open": [
      `document.getElementById("nd").setAttribute("data-sm-open", "true")`,
      `document.getElementById("nd").setAttribute("data-sm-open", "false")`,
    ],
    "showModal() and close()": [
      `document.getElementById("nd").showModal()`,
      `document.getElementById("nd").close()`,
    ],
  };
  for (const [name, [show, hide]] of Object.entries(changes)) {
    task(`drawer, changed by ${name}`, async (tab, check) => {
      const { evaluate, frame, open, focused } = tab;
      await open("plain", page(PLAIN));
      await evaluate(`document.getElementById("behind").focus(); ${show}; true`);
      await frame();
      check(`509 drawer opened by ${name}: modal and true to it`, (await state(tab)) === OPEN, await state(tab));
      check(`509 drawer opened by ${name}: the focus is inside`, await inside(tab), await focused());
      check(`509 drawer opened by ${name}: the page is locked`, await locked(tab));
      await evaluate(`${hide}; true`);
      await frame();
      await frame();
      check(`509 drawer closed by ${name}: closed and true to it`, (await state(tab)) === CLOSED, await state(tab));
      check(`509 drawer closed by ${name}: the focus is back`, (await focused()) === "behind", await focused());
      check(`509 drawer closed by ${name}: the page is free`, !(await locked(tab)));
    });
  }

  task("drawer, another class of the application", async (tab, check) => {
    const { evaluate, frame } = tab;
    await openIt(tab, page(PLAIN));
    await evaluate(`document.getElementById("nd").classList.add("mine"); true`);
    await frame();
    check("509 drawer: another class leaves it open", (await state(tab)) === OPEN, await state(tab));
    await evaluate(`{ const t = document.getElementById("nd-close"); t.click(); document.getElementById("toggle").click(); } true`);
    await frame();
    await frame();
    check("509 drawer: closed and opened in one task stays open", (await state(tab)) === OPEN, await state(tab));
  });

  const DIALOG = MODALS.dialog.markup(false, 1);
  const opener = `<button type="button" id="ask" data-sm-dialog-open="dlg">Ask</button>`;
  for (const [where, body] of [
    ["beside", page(CLOSE + opener) + DIALOG],
    ["inside", page(CLOSE + opener + DIALOG)],
  ]) {
    task(`drawer with a dialog ${where} it`, async (tab, check) => {
      const { evaluate, frame, clickOn, press, focused, isModal } = tab;
      await openIt(tab, body);
      await clickOn("#ask");
      await frame();
      const top = () => evaluate(`(() => { const r = document.querySelector("#dlg-close").getBoundingClientRect(); return document.getElementById("dlg").contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); })()`);
      check(`509 drawer, dialog ${where}: the dialog is on top`, (await isModal("dialog")) && (await top()));
      await press("Escape");
      await frame();
      check(`509 drawer, dialog ${where}: the first Escape closes the dialog only`, !(await isModal("dialog")) && (await state(tab)) === OPEN, await state(tab));
      check(`509 drawer, dialog ${where}: the focus returns into the drawer`, (await focused()) === "ask", await focused());
      check(`509 drawer, dialog ${where}: the page stays locked`, await locked(tab));
      await press("Escape");
      await frame();
      check(`509 drawer, dialog ${where}: the second Escape closes the drawer`, (await state(tab)) === CLOSED, await state(tab));
      check(`509 drawer, dialog ${where}: the page is free`, !(await locked(tab)));
    });
  }

  task("drawer with a menu inside", async (tab, check) => {
    const { evaluate, frame, clickOn, press, focused } = tab;
    const menu = `<surface-menu><div class="sm-menu"><span data-sm-menu-trigger><button type="button" id="more">More</button></span><ul role="menu" hidden><li role="menuitem" tabindex="-1">One</li></ul></div></surface-menu>`;
    await openIt(tab, page(CLOSE + menu));
    await clickOn("#more");
    await frame();
    await press("Escape");
    await frame();
    check("509 drawer: Escape closes an inner menu first", (await state(tab)) === OPEN && !(await evaluate(`!!document.querySelector(".sm-menu--open")`)), await state(tab));
    check("509 drawer: the focus returns to the menu trigger", (await focused()) === "more", await focused());

    // A close request without a key, as the Android back gesture sends.
    await clickOn("#more");
    await frame();
    const prevented = await evaluate(`(() => { const e = new Event("cancel", { cancelable: true }); document.getElementById("nd").dispatchEvent(e); return e.defaultPrevented; })()`);
    await frame();
    check("509 drawer: a close request closes an inner menu first", prevented && (await state(tab)) === OPEN && !(await evaluate(`!!document.querySelector(".sm-menu--open")`)), `${prevented}`);
  });

  task("standard drawer with the script", async (tab, check) => {
    const { evaluate, frame, open, clickOn, focused } = tab;
    const standard = `<surface-drawer class="sm-drawer-host" data-sm-drawer-id="nd"><div id="nd" class="sm-drawer sm-drawer--standard sm-drawer--open" data-sm-open="true"><nav class="sm-drawer__panel" aria-label="Main">${PLAIN}</nav></div></surface-drawer>`;
    await open("plain", `${bar}<div class="page">${standard}</div>`);
    const now = () => evaluate(`(() => { const d = document.getElementById("nd"); return [d.classList.contains("sm-drawer--open"), d.dataset.smOpen, document.getElementById("toggle").getAttribute("aria-expanded"), !!d.getClientRects().length].join(); })()`);
    await clickOn("#nd-close");
    await frame();
    check("509 standard drawer: its close control closes it", (await now()) === "false,false,false,false", await now());
    await clickOn("#toggle");
    await frame();
    check("509 standard drawer: the toggle opens it", (await now()) === "true,true,true,true", await now());
    await clickOn("#toggle");
    await frame();
    check("509 standard drawer: and closes it, with the focus on the toggle", (await now()) === "false,false,false,false" && (await focused()) === "toggle", await focused());
  });

  task("drawer without the script", async (tab, check) => {
    const { evaluate, open, reset, wheel, settled } = tab;
    const after = `<p id="after">After</p>`;
    await open("plain", drawerMarkup(true, PLAIN) + after, { script: false });
    const style = await evaluate(`(() => { const d = document.getElementById("nd"), p = d.querySelector("nav"), s = getComputedStyle(d);
      return [s.position, getComputedStyle(p).position, getComputedStyle(d.querySelector(".sm-drawer__scrim")).display, s.borderTopWidth, s.marginTop, Math.round(d.getBoundingClientRect().width), Math.round(p.getBoundingClientRect().width), document.getElementById("after").getBoundingClientRect().top >= d.getBoundingClientRect().bottom].join(); })()`);
    check("509 drawer without the script: in the flow, 300 wide, no scrim", style === "static,relative,none,0px,0px,300,300,true", style);
    await reset("plain");
    await wheel(600, 400);
    check("509 drawer without the script: the page scrolls", (await settled("plain")) > 500);
    await open("plain", drawerMarkup(false, PLAIN) + after, { script: false });
    check("509 drawer without the script: a closed one is hidden", await evaluate(`document.getElementById("nd").getClientRects().length === 0`));
    // An application without surface-elements.js that sets the class itself
    // keeps the overlay.
    await open("plain", drawerMarkup(false, PLAIN) + after, { script: false });
    await evaluate(`document.getElementById("nd").classList.add("sm-drawer--open"); true`);
    const own = await evaluate(`(() => { const d = document.getElementById("nd"), p = d.querySelector("nav"), s = d.querySelector(".sm-drawer__scrim");
      return [getComputedStyle(d).position, getComputedStyle(p).position, getComputedStyle(s).display, Math.round(d.getBoundingClientRect().height) === innerHeight].join(); })()`);
    check("509 drawer without the script, class set by the application: an overlay with its scrim", own === "fixed,fixed,block,true", own);
    // With the script it is out of the flow again.
    await open("plain", drawerMarkup(true, PLAIN) + after, { script: false });
    await evaluate(`(() => { ${js}\n })(); true`);
    await tab.frame();
    const upgraded = await evaluate(`[getComputedStyle(document.getElementById("nd")).position, getComputedStyle(document.querySelector("#nd .sm-drawer__scrim")).display].join()`);
    check("509 drawer with a late script: over the page, with its scrim", upgraded === "fixed,block", upgraded);
  });
};
