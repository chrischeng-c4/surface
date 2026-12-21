// A link in a dialog, sheet or drawer (issue 553), with real clicks and keys.
// The tasks run with those of page-lock.mjs, on its pages with a strict content
// security policy.
import { until } from "./cdp.mjs";

export const linkTasks = ({ task, drawerMarkup }) => {
  const dialogKind = {
    id: "o",
    attr: "data-sm-dialog-close",
    opener: `data-sm-dialog-open="o"`,
    markup: (content) =>
      `<surface-dialog data-sm-dialog-id="o"><dialog class="sm-dialog" id="o"><div class="sm-dialog__surface"><div class="sm-dialog__content">${content}</div></div></dialog></surface-dialog>`,
  };
  const sheetKind = (side) => ({
    id: "o",
    attr: "data-sm-sheet-close",
    opener: `data-sm-sheet-open="o"`,
    markup: (content) =>
      `<surface-sheet data-sm-sheet-id="o"><dialog id="o" class="sm-sheet sm-sheet--${side} sm-sheet--modal"><div class="sm-sheet__surface"><div class="sm-sheet__body">${content}</div></div></dialog></surface-sheet>`,
  });
  const drawerKind = (attr) => ({
    id: "nd",
    attr,
    cls: `class="sm-drawer__link"`,
    opener: `data-sm-drawer-toggle="nd"`,
    markup: (content) => drawerMarkup(false, content),
  });
  const KINDS = {
    "dialog close link": dialogKind,
    "bottom sheet close link": sheetKind("bottom"),
    "side sheet close link": sheetKind("side"),
    "drawer close link": drawerKind("data-sm-drawer-close"),
    "drawer destination": drawerKind(""),
  };
  const standardSheet = {
    id: "o",
    attr: "data-sm-sheet-close",
    opener: `data-sm-sheet-open="o"`,
    isOpen: `!document.getElementById("o").hidden`,
    markup: (content) =>
      `<div class="at-top below"><surface-sheet data-sm-sheet-id="o"><aside id="o" class="sm-sheet sm-sheet--side sm-sheet--standard" hidden><div class="sm-sheet__surface"><div class="sm-sheet__body">${content}</div></div></aside></surface-sheet></div>`,
  };

  const linksOf = (kind) => {
    const a = (id, href, extra = "") => `<p><a id="${id}" ${kind.cls || ""} ${kind.attr} href="${href}" ${extra}>${id}</a></p>`;
    return [
      a("page", "/other.html"),
      a("sect", "#section"),
      a("route", "#/route"),
      a("self", "#section", `target="_self"`),
      a("blank", "#section", `target="_blank"`),
      a("named", "#section", `target="elsewhere"`),
      a("file", "#section", "download"),
      a("keep", "#section", "data-sm-drawer-keep-open"),
    ].join("");
  };

  const isOpen = (tab, kind) => tab.evaluate(kind.isOpen || `document.getElementById("${kind.id}").open`);
  /** Past the tasks that the click queued, the `close` event among them. */
  const rest = (tab) =>
    tab.evaluate("new Promise((r) => requestAnimationFrame(() => setTimeout(() => requestAnimationFrame(() => r(true)), 30)))");
  /** Open again, and wait until it no longer moves. */
  const reopen = async (tab, kind) => {
    if (!(await isOpen(tab, kind))) await tab.clickOn("#opener");
    await rest(tab);
    await tab.evaluate("Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {}))).then(() => true)");
  };
  const hash = (tab) => tab.evaluate("location.hash");
  const top = (tab) => tab.evaluate("Math.round(document.scrollingElement.scrollTop)");

  /** A page with the overlay open and its opener at the top of the document. */
  const start = async (tab, kind, content = linksOf(kind)) => {
    const opener = `<button type="button" id="opener" class="at-top" ${kind.opener}>Open</button>`;
    const section = `<section id="section"><a href="#section" id="next-link">next</a></section><div class="tall"></div>`;
    await tab.open("plain", `${opener}${kind.markup(content)}${section}`);
    // The last listener of each click: what the script left of it, and whether
    // the page was still locked. `hold` keeps the browser from following.
    await tab.evaluate(`window.clicks = []; window.hold = false; for (const type of ["click", "auxclick"]) window.addEventListener(type, (e) => {
      window.clicks.push({ type: e.type, on: e.target.closest("a, button")?.id, prevented: e.defaultPrevented, locked: getComputedStyle(document.documentElement).overflow === "hidden" });
      if (window.hold) e.preventDefault(); }); true`);
    await reopen(tab, kind);
  };

  /** What the application does on a click, before or after the script. */
  const app = (tab, capture, more = "") =>
    tab.evaluate(`document.addEventListener("click", (e) => { if (e.target.closest("a")) { e.preventDefault(); ${more} } }, ${capture}); true`);

  /** A long overlay scrolls its own content: bring the link into view first. */
  const show = (tab, selector) =>
    tab.evaluate(`document.querySelector("${selector}").scrollIntoView({ block: "nearest" }); true`);
  const click = async (tab, selector) => {
    await show(tab, selector);
    await tab.clickOn(selector);
  };

  const press = async (tab, selector, button, modifiers = 0) => {
    await show(tab, selector);
    const [x, y] = await tab.center(selector);
    for (const type of ["mousePressed", "mouseReleased"]) await tab.mouse(type, x, y, { button, clickCount: 1, modifiers });
    await rest(tab);
  };

  const followedSection = async (tab, check, kind, name) => {
    const open = await isOpen(tab, kind);
    check(`${name}: closes`, !open);
    check(`${name}: follows`, (await hash(tab)) === "#section", await hash(tab));
    const at = await tab.evaluate(`Math.round(document.getElementById("section").getBoundingClientRect().top)`);
    check(`${name}: the target is at the top and stays there`, at === 0, `${at}`);
    check(`${name}: the focus is not back on the trigger`, (await tab.focused()) !== "opener", await tab.focused());
    await tab.press("Tab");
    check(`${name}: the next Tab stop is in the target`, (await tab.focused()) === "next-link", await tab.focused());
  };

  for (const [what, kind] of Object.entries({ ...KINDS, "standard sheet close link": standardSheet })) {
    const name = `553 ${what}`;

    task(`${what}: another page`, async (tab, check) => {
      await start(tab, kind);
      await click(tab, "#page");
      const there = await until("the other page", () => tab.evaluate(`location.pathname === "/other.html"`), 3000).catch(() => false);
      check(`${name}, another page: follows`, there);
    });

    for (const how of ["click", "Enter", "target _self"]) {
      task(`${what}: #section by ${how}`, async (tab, check) => {
        await start(tab, kind);
        if (how === "Enter") {
          await tab.evaluate(`document.getElementById("sect").focus(); true`);
          await tab.press("Enter");
        } else {
          await click(tab, how === "click" ? "#sect" : "#self");
        }
        await rest(tab);
        const seen = await tab.evaluate(`window.clicks.at(-1)`);
        check(`${name}, #section by ${how}: the script leaves the click`, seen && !seen.prevented, JSON.stringify(seen));
        if (kind !== standardSheet) {
          check(`${name}, #section by ${how}: the page is free before the browser scrolls`, seen && !seen.locked, JSON.stringify(seen));
        }
        await followedSection(tab, check, kind, `${name}, #section by ${how}`);
      });
    }

    task(`${what}: sent somewhere else`, async (tab, check) => {
      await start(tab, kind);
      await tab.evaluate(`window.hold = true; true`);
      const cases = [
        ["Alt", "#sect", "left", 1],
        ["Ctrl", "#sect", "left", 2],
        ["Meta", "#sect", "left", 4],
        ["Shift", "#sect", "left", 8],
        ["the middle button", "#sect", "middle", 0],
        ["target _blank", "#blank", "left", 0],
        ["a named target", "#named", "left", 0],
        ["download", "#file", "left", 0],
      ];
      for (const [by, selector, button, modifiers] of cases) {
        await reopen(tab, kind);
        await tab.evaluate(`window.clicks = []; true`);
        await press(tab, selector, button, modifiers);
        const seen = await tab.evaluate(`window.clicks`);
        check(
          `${name}, ${by}: stays open and the click is not prevented`,
          (await isOpen(tab, kind)) &&
            // On macOS a click with Ctrl asks for the context menu: no click event.
            (by === "Ctrl" || seen.some((c) => c.on === selector.slice(1))) &&
            seen.every((c) => !c.prevented),
          JSON.stringify(seen)
        );
      }
      await tab.evaluate(`document.head.append(Object.assign(document.createElement("base"), { target: "_blank" })); true`);
      await reopen(tab, kind);
      await press(tab, "#sect", "left");
      check(`${name}, <base target="_blank">: stays open`, await isOpen(tab, kind));
    });

    for (const [phase, capture] of [["capture", true], ["bubble", false]]) {
      task(`${what}: preventDefault in the ${phase} phase`, async (tab, check) => {
        await start(tab, kind);
        // The toggle is out of view: a focus return must not scroll to it.
        // The standard sheet is in the page: its links must stay in view.
        const away = kind === standardSheet ? 50 : 500;
        await tab.evaluate(`document.scrollingElement.scrollTop = ${away}; true`);
        await app(tab, capture);
        await click(tab, "#sect");
        await rest(tab);
        const label = `${name}, preventDefault in the ${phase} phase`;
        check(`${label}: closes`, !(await isOpen(tab, kind)));
        check(`${label}: the browser stays`, (await hash(tab)) === "", await hash(tab));
        check(`${label}: the focus returns to the trigger`, (await tab.focused()) === "opener", await tab.focused());
        check(`${label}: the focus return does not scroll`, (await top(tab)) === away, `${await top(tab)}`);
      });
    }

    task(`${what}: the application moves the focus`, async (tab, check) => {
      await start(tab, kind);
      await app(tab, false, `document.getElementById("next-link").focus();`);
      await click(tab, "#sect");
      await rest(tab);
      check(
        `${name}, the application moves the focus: it stays there`,
        !(await isOpen(tab, kind)) && (await tab.focused()) === "next-link",
        await tab.focused()
      );
    });

    task(`${what}: a hash route`, async (tab, check) => {
      await start(tab, kind);
      await click(tab, "#route");
      await rest(tab);
      check(`${name}, a hash route: closes and follows`, !(await isOpen(tab, kind)) && (await hash(tab)) === "#/route", await hash(tab));
      check(`${name}, a hash route: the focus returns to the trigger`, (await tab.focused()) === "opener", await tab.focused());
    });
  }

  for (const [what, kind] of Object.entries({ ...KINDS, "standard sheet close link": standardSheet })) {
    const name = `553 ${what}`;
    const one = (id, href) => `<p><a id="${id}" ${kind.cls || ""} ${kind.attr} href="${href}">${id}</a></p>`;

    task(`${what}: an invalid address`, async (tab, check) => {
      const label = `${name}, an invalid address`;
      if (kind === standardSheet) {
        // Chrome leaves the page for such a link: the error is kept past that.
        await start(tab, kind, one("bad", "http://["));
        await tab.evaluate(`localStorage.removeItem("linkError"); window.addEventListener("error", (e) => localStorage.setItem("linkError", e.message)); true`);
        await click(tab, "#bad").catch(() => {});
        await until("the browser to leave", () => tab.evaluate(`location.protocol !== "http:" || location.pathname === "/"`), 3000).catch(() => {});
        await tab.open("plain", "");
        const error = await tab.evaluate(`localStorage.getItem("linkError") || ""`);
        check(`${label}: no error`, error === "", error);
        return;
      }
      // A modal fires `close` later, so the address can turn invalid in between
      // and the page stays to be looked at.
      await start(tab, kind, one("bad", "#nowhere"));
      await tab.evaluate(`window.errors = []; window.addEventListener("error", (e) => { window.errors.push(e.message); window.problems = []; });
        document.addEventListener("close", () => document.getElementById("bad").setAttribute("href", "http://["), true); true`);
      await click(tab, "#bad");
      await rest(tab);
      const errors = await tab.evaluate(`window.errors.join("; ")`);
      check(`${label}: no error`, errors === "", errors);
      check(`${label}: the focus returns to the trigger`, (await tab.focused()) === "opener", await tab.focused());
    });

    task(`${what}: a target inside the overlay`, async (tab, check) => {
      await start(tab, kind, `${one("inner", "#inside")}<p><span id="inside">inside</span></p>`);
      await click(tab, "#inner");
      await rest(tab);
      check(`${name}, a target inside the overlay: closes`, !(await isOpen(tab, kind)));
      check(`${name}, a target inside the overlay: the focus returns to the trigger`, (await tab.focused()) === "opener", await tab.focused());
    });
  }

  for (const what of ["dialog close link", "bottom sheet close link", "drawer close link"]) {
    const kind = KINDS[what];
    task(`${what}: a close button in a form`, async (tab, check) => {
      const name = `553 ${what.replace("link", "button")} in a form`;
      // A form that submits takes the page away: the error names this case.
      try {
        await start(tab, kind, `<form action="/sent"><input name="q"><button id="btn" ${kind.attr}>Close</button></form>`);
        const before = await tab.evaluate("location.href");
        await click(tab, "#btn");
        await rest(tab);
        check(`${name}: closes`, !(await isOpen(tab, kind)));
        check(`${name}: submits nothing`, (await tab.evaluate("location.href")) === before);
        check(`${name}: the focus returns to the trigger`, (await tab.focused()) === "opener", await tab.focused());
      } catch (error) {
        check(`${name}: submits nothing`, false, String(error));
      }
    });
  }

  task("drawer destination: data-sm-drawer-keep-open", async (tab, check) => {
    const kind = KINDS["drawer destination"];
    await start(tab, kind);
    await click(tab, "#keep");
    await rest(tab);
    check("553 drawer destination with data-sm-drawer-keep-open: stays open and follows", (await isOpen(tab, kind)) && (await hash(tab)) === "#section", await hash(tab));
  });

  task("standard drawer: links", async (tab, check) => {
    const list = `<p><a id="dest" class="sm-drawer__link" href="#section">dest</a></p><p><a id="close" class="sm-drawer__link" href="#section" data-sm-drawer-close>close</a></p>`;
    await tab.open(
      "plain",
      `<div class="at-top"><surface-drawer class="sm-drawer-host" data-sm-drawer-id="nd"><div id="nd" class="sm-drawer sm-drawer--standard sm-drawer--open" data-sm-open="true"><nav class="sm-drawer__panel" aria-label="Main">${list}</nav></div></surface-drawer></div><section id="section">Section</section><div class="tall"></div>`
    );
    const open = () => tab.evaluate(`document.getElementById("nd").classList.contains("sm-drawer--open")`);
    await click(tab, "#dest");
    await rest(tab);
    check("553 standard drawer: a destination leaves it open", (await open()) && (await hash(tab)) === "#section");
    await tab.evaluate(`history.replaceState(null, "", location.pathname); document.scrollingElement.scrollTop = 0; true`);
    await click(tab, "#close");
    await rest(tab);
    check("553 standard drawer: a close link closes and does not follow, as before", !(await open()) && (await hash(tab)) === "", await hash(tab));
  });
};
