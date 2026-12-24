// A close control belongs to the nearest host of its kind that holds it
// (issue 617): a dialog, sheet or drawer written inside another one closes
// alone. With real clicks and keys. The tasks run with those of page-lock.mjs,
// on its pages with a strict content security policy.

const KINDS = {
  dialog: {
    attr: "data-sm-dialog-close",
    opener: "data-sm-dialog-open",
    // `content` comes after the close button, so that the button has the first focus.
    markup: (id, content) =>
      `<surface-dialog data-sm-dialog-id="${id}"><dialog class="sm-dialog" id="${id}"><div class="sm-dialog__surface"><div class="sm-dialog__content"><button type="button" id="${id}-x" data-sm-dialog-close="${id}-ok">Close ${id}</button>${content}</div></div></dialog></surface-dialog>`,
  },
  sheet: {
    attr: "data-sm-sheet-close",
    opener: "data-sm-sheet-open",
    markup: (id, content) =>
      `<surface-sheet data-sm-sheet-id="${id}"><dialog id="${id}" class="sm-sheet sm-sheet--bottom sm-sheet--modal"><div class="sm-sheet__surface"><div class="sm-sheet__body"><button type="button" id="${id}-x" data-sm-sheet-close>Close ${id}</button>${content}</div></div></dialog></surface-sheet>`,
  },
  drawer: {
    attr: "data-sm-drawer-close",
    opener: "data-sm-drawer-toggle",
    markup: (id, content) =>
      `<surface-drawer data-sm-drawer-id="${id}"><dialog id="${id}" class="sm-drawer sm-drawer--modal" data-sm-open="false" aria-label="${id}"><div class="sm-drawer__scrim" data-sm-drawer-close="true" aria-hidden="true"></div><nav class="sm-drawer__panel"><button type="button" id="${id}-x" data-sm-drawer-close>Close ${id}</button>${content}</nav></dialog></surface-drawer>`,
  },
  "standard sheet": {
    attr: "data-sm-sheet-close",
    opener: "data-sm-sheet-open",
    standard: true,
    markup: (id, content) =>
      `<surface-sheet data-sm-sheet-id="${id}"><aside id="${id}" class="sm-sheet sm-sheet--side sm-sheet--standard" hidden><div class="sm-sheet__surface"><div class="sm-sheet__body"><button type="button" id="${id}-x" data-sm-sheet-close>Close ${id}</button>${content}</div></div></aside></surface-sheet>`,
  },
  "standard drawer": {
    attr: "data-sm-drawer-close",
    opener: "data-sm-drawer-toggle",
    standard: true,
    markup: (id, content) =>
      `<surface-drawer data-sm-drawer-id="${id}"><div id="${id}" class="sm-drawer sm-drawer--standard" data-sm-open="false"><nav class="sm-drawer__panel" aria-label="${id}"><button type="button" id="${id}-x" data-sm-drawer-close>Close ${id}</button>${content}</nav></div></surface-drawer>`,
  },
};

/** `outer` with `inner` written inside it, and the control that opens each. */
const nested = (outer, inner, { inInner = "" } = {}) => {
  const o = KINDS[outer];
  const i = KINDS[inner];
  const markup = o.markup("a", `<button type="button" id="open-b" ${i.opener}="b">Open b</button>${i.markup("b", inInner)}`);
  // A standard one is in the page: keep it in the window of the tall page.
  return `<div class="triggers"><button type="button" id="open-a" ${o.opener}="a">Open a</button></div>${o.standard ? `<div class="at-top below">${markup}</div>` : markup}`;
};

/** Past the tasks and animations that the last input started. */
const rest = (tab) =>
  tab.evaluate(
    "new Promise((r) => requestAnimationFrame(() => setTimeout(() => requestAnimationFrame(() => r(true)), 30))).then(() => Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {})))).then(() => true)"
  );
const click = async (tab, id) => {
  await tab.clickOn(`#${id}`);
  await rest(tab);
};
const press = async (tab, key) => {
  await tab.press(key);
  await rest(tab);
};

const IS_OPEN = `((id) => { const e = document.getElementById(id); if (!e) return false; return e.matches("dialog") ? e.open : e.matches(".sm-drawer") ? e.classList.contains("sm-drawer--open") : !e.hidden; })`;
/** Which of the two are open, as "a,b". */
const openOnes = (tab) => tab.evaluate(`["a", "b"].filter(${IS_OPEN}).join()`);
const closes = (tab) => tab.evaluate("`${window.closes.a},${window.closes.b}`");
const zero = (tab) => tab.evaluate("window.closes = { a: 0, b: 0 }; true");
const hash = (tab) => tab.evaluate("location.hash");
const locked = (tab) => tab.evaluate(`getComputedStyle(document.documentElement).overflow === "hidden"`);

/** Open the page, then `a`, then `b` inside it. */
const start = async (tab, outer, inner, content) => {
  await tab.open("plain", nested(outer, inner, content));
  await tab.evaluate(`window.closes = { a: 0, b: 0 }; for (const id of ["a", "b"]) document.getElementById(id).addEventListener("close", () => window.closes[id]++);
    window.heard = []; document.addEventListener("click", (e) => window.heard.push(e.target.id)); true`);
  await click(tab, "open-a");
  await click(tab, "open-b");
  // Else every "it stays open" below would pass on a page that never opened.
  const open = await openOnes(tab);
  if (open !== "a,b") throw new Error(`open: ${open}`);
  await zero(tab);
};
const openB = async (tab) => {
  await click(tab, "open-b");
  const open = await openOnes(tab);
  if (open !== "a,b") throw new Error(`open again: ${open}`);
  await zero(tab);
};

export const nestedCloseTasks = ({ task }) => {
  const pairs = [
    ["dialog", "dialog"],
    ["sheet", "sheet"],
    ["drawer", "drawer"],
    ["dialog", "sheet"],
    ["sheet", "dialog"],
    ["dialog", "drawer"],
    ["drawer", "dialog"],
    ["dialog", "standard sheet"],
    ["sheet", "standard sheet"],
    ["dialog", "standard drawer"],
    ["drawer", "standard drawer"],
  ];
  for (const [outer, inner] of pairs) {
    const name = `617 ${inner} in ${outer}`;
    const { standard } = KINDS[inner];
    // A standard sheet or drawer reports no `close` for a drawer, and Escape
    // and a click beside it are not its own.
    const events = inner === "standard drawer" ? "0,0" : "0,1";

    task(`${name}: its close button`, async (tab, check) => {
      await start(tab, outer, inner);
      await click(tab, "b-x");
      check(`${name}, close button: closes only the inner one`, (await openOnes(tab)) === "a", await openOnes(tab));
      check(`${name}, close button: close events`, (await closes(tab)) === events, await closes(tab));
      check(`${name}, close button: the focus is back on the control that opened it`, (await tab.focused()) === "open-b", await tab.focused());
      check(`${name}, close button: the page still hears the click`, await tab.evaluate(`window.heard.includes("b-x")`));
      check(`${name}, close button: the page stays locked`, await locked(tab));
      if (inner === "dialog") {
        const values = await tab.evaluate(`[document.getElementById("a").returnValue, document.getElementById("b").returnValue].join()`);
        check(`${name}, close button: the return value is the inner one's alone`, values === ",b-ok", values);
      }
      await zero(tab);
      await click(tab, "a-x");
      check(`${name}, then the outer button: closes the outer one`, (await openOnes(tab)) === "" && (await closes(tab)) === "1,0", `${await openOnes(tab)} ${await closes(tab)}`);
      check(`${name}, then the outer button: the page is free`, !(await locked(tab)));
      check(`${name}, then the outer button: the focus is back on the control that opened it`, (await tab.focused()) === "open-a", await tab.focused());
    });

    if (standard) continue;

    task(`${name}: Escape and a click beside`, async (tab, check) => {
      await start(tab, outer, inner);
      await press(tab, "Escape");
      check(`${name}, Escape: closes only the inner one`, (await openOnes(tab)) === "a" && (await closes(tab)) === "0,1", `${await openOnes(tab)} ${await closes(tab)}`);
      await openB(tab);
      const width = await tab.evaluate("innerWidth");
      // Left of a scrollbar that takes width.
      await tab.clickAt(width - 40, 10);
      await rest(tab);
      check(`${name}, a click beside it: closes only the inner one`, (await openOnes(tab)) === "a" && (await closes(tab)) === "0,1", `${await openOnes(tab)} ${await closes(tab)}`);
    });

    task(`${name}: the outer one closes`, async (tab, check) => {
      await start(tab, outer, inner);
      // The inner modal makes the outer button inert for a pointer.
      await tab.evaluate(`document.getElementById("a-x").click(); true`);
      await rest(tab);
      check(`${name}, the outer button: closes both`, (await openOnes(tab)) === "" && (await closes(tab)) === "1,1", `${await openOnes(tab)} ${await closes(tab)}`);
    });
  }

  for (const kind of ["dialog", "sheet", "drawer"]) {
    const name = `617 ${kind} in ${kind}`;
    const { attr } = KINDS[kind];

    task(`${name}: a close link`, async (tab, check) => {
      await start(tab, kind, kind, { inInner: `<a id="link" href="#/route" ${attr}>Route</a>` });
      await click(tab, "link");
      check(`${name}, close link: closes only the inner one`, (await openOnes(tab)) === "a" && (await closes(tab)) === "0,1", `${await openOnes(tab)} ${await closes(tab)}`);
      check(`${name}, close link: the browser follows it`, (await hash(tab)) === "#/route", await hash(tab));
      check(`${name}, close link: the focus is back on the control that opened it`, (await tab.focused()) === "open-b", await tab.focused());
    });

    task(`${name}: a disabled close button`, async (tab, check) => {
      await start(tab, kind, kind, { inInner: `<button type="button" id="off" disabled ${attr}>Off</button>` });
      await click(tab, "off");
      check(`${name}, a disabled close button: both stay open`, (await openOnes(tab)) === "a,b", await openOnes(tab));
    });
  }

  // A control of one kind whose nearest host is of another kind.
  for (const [outer, inner] of [
    ["dialog", "sheet"],
    ["sheet", "dialog"],
    ["dialog", "drawer"],
  ]) {
    const name = `617 ${outer} control in a ${inner} in a ${outer}`;
    task(name, async (tab, check) => {
      await start(tab, outer, inner, { inInner: `<button type="button" id="other" ${KINDS[outer].attr}>Close all</button>` });
      await click(tab, "other");
      check(`${name}: closes the ${outer}, and the ${inner} with it`, (await openOnes(tab)) === "" && (await closes(tab)) === "1,1", `${await openOnes(tab)} ${await closes(tab)}`);
    });
  }

  // An application may register its own tag for a class of the script.
  for (const kind of ["dialog", "sheet", "drawer"]) {
    for (const own of ["outer", "inner"]) {
      const name = `617 ${kind} with an own tag for the ${own} one`;
      task(name, async (tab, check) => {
        const k = KINDS[kind];
        const owned = (html) =>
          html.replace(`<surface-${kind} `, "<own-host ").replace(new RegExp(`</surface-${kind}>$`), "</own-host>");
        const inner = k.markup("b", "");
        const outer = k.markup("a", `<button type="button" id="open-b" ${k.opener}="b">Open b</button>${own === "inner" ? owned(inner) : inner}`);
        await tab.open(
          "plain",
          `<div class="triggers"><button type="button" id="open-a" ${k.opener}="a">Open a</button></div>${own === "outer" ? owned(outer) : outer}`
        );
        await tab.evaluate(`customElements.define("own-host", class extends customElements.get("surface-${kind}") {}); true`);
        await click(tab, "open-a");
        await click(tab, "open-b");
        const before = await openOnes(tab);
        await click(tab, "b-x");
        const after = await openOnes(tab);
        check(`${name}: the inner button closes only the inner one`, before === "a,b" && after === "a", `${before} then ${after}`);
      });
    }
  }

  task("617 a close button three levels down", async (tab, check) => {
    const sheet = KINDS.sheet.markup("c", `<button type="button" id="other" data-sm-dialog-close>Close b</button>`);
    await start(tab, "dialog", "dialog", { inInner: `<button type="button" id="open-c" data-sm-sheet-open="c">Open c</button>${sheet}` });
    await click(tab, "open-c");
    await click(tab, "other");
    const open = await tab.evaluate(`["a", "b", "c"].filter(${IS_OPEN}).join()`);
    check("617 a dialog control in a sheet in a dialog in a dialog: closes the middle one and the sheet", open === "a", open);
  });

  // A standard drawer prevents the default action of its own close link, not of
  // one that belongs to a drawer inside it.
  task("617 a close link in a drawer in a standard drawer", async (tab, check) => {
    await start(tab, "standard drawer", "drawer", { inInner: `<a id="link" href="#/route" data-sm-drawer-close>Route</a>` });
    await click(tab, "link");
    check("617 a close link in a drawer in a standard drawer: closes the inner one alone", (await openOnes(tab)) === "a", await openOnes(tab));
    check("617 a close link in a drawer in a standard drawer: the browser follows it", (await hash(tab)) === "#/route", await hash(tab));
  });

  // A close button that the nearest host cannot close belongs to a host that
  // can: the nearest one whose overlay holds it. In a form it submits nothing.
  for (const kind of ["dialog", "sheet", "drawer"]) {
    const k = KINDS[kind];
    const host = `surface-${kind}`;
    const button = `<form action="/sent"><button id="btn" ${k.attr}>Cancel</button></form>`;
    const around = (content) => `<${host} data-sm-${kind}-id="b">${content}</${host}>`;
    const besides = (content) => k.markup("b", "").replace(">", `><button type="button" id="open-b" ${k.opener}="b">Edit</button>${content}`);
    const unclassed = kind === "dialog" ? `<dialog open>${button}</dialog>` : `<div>${button}</div>`;
    for (const [what, inner] of [
      ["a host without an overlay", around(button)],
      ["a host whose element lacks the class", around(unclassed)],
      ["a host that wraps its opener and its closed overlay", besides(button)],
    ]) {
      const name = `617 a ${kind} close button in ${what}, in a ${kind}`;
      task(name, async (tab, check) => {
        await tab.open("plain", `<div class="triggers"><button type="button" id="open-a" ${k.opener}="a">Open a</button></div>${k.markup("a", inner)}`);
        await click(tab, "open-a");
        const before = await tab.evaluate(`[location.href, ${IS_OPEN}("a")].join()`);
        await click(tab, "btn");
        const after = await tab.evaluate(`[location.href, ${IS_OPEN}("a")].join()`);
        check(`${name}: closes the outer one and submits nothing`, before.endsWith(",true") && after === before.replace(/true$/, "false"), `${before} then ${after}`);
      });
    }

    const name = `617 a ${kind} close button beside the ${kind} in its host`;
    task(name, async (tab, check) => {
      await tab.open("plain", `<div class="triggers"><button type="button" id="open-b" ${k.opener}="b">Open b</button></div>${k.markup("b", "").replace(">", `>${button}`)}`);
      await click(tab, "open-b");
      const before = await tab.evaluate(`[location.href, ${IS_OPEN}("b")].join()`);
      // The modal makes it inert for a pointer.
      await tab.evaluate(`document.getElementById("btn").click(); true`);
      await rest(tab);
      const after = await tab.evaluate(`[location.href, ${IS_OPEN}("b")].join()`);
      check(`${name}: closes it and submits nothing`, before.endsWith(",true") && after === before.replace(/true$/, "false"), `${before} then ${after}`);
    });
  }

  // A button beside an open overlay in its host closes that one, not the one
  // around it. Once it is closed, the button belongs to the outer one.
  const byId = `document.getElementById("b")`;
  for (const [what, kind, open] of [
    ["a dialog opened with show()", "dialog", `${byId}.show()`],
    ["a standard sheet opened by its trigger", "standard sheet", null],
    ["a standard sheet whose hidden the application removed", "standard sheet", `${byId}.removeAttribute("hidden")`],
    ["a standard sheet whose class the application wrote", "standard sheet", `${byId}.classList.add("sm-sheet--open")`],
    ["a standard drawer opened by its toggle", "standard drawer", null],
    ["a standard drawer whose class the application wrote", "standard drawer", `${byId}.classList.add("sm-drawer--open")`],
  ]) {
    const k = KINDS[kind];
    const outer = KINDS[kind.replace("standard ", "")];
    const name = `617 a button beside ${what}`;
    task(name, async (tab, check) => {
      const button = `<form action="/sent"><button id="btn" ${k.attr}>Cancel</button></form>`;
      // The panel of a drawer covers what comes before it in a modal drawer.
      const inner = kind.endsWith("drawer")
        ? k.markup("b", "").replace("</surface-drawer>", `${button}</surface-drawer>`)
        : k.markup("b", "").replace(">", `>${button}`);
      const content = `<button type="button" id="open-b" ${k.opener}="b">Open b</button>${inner}`;
      await tab.open("plain", `<div class="triggers"><button type="button" id="open-a" ${outer.opener}="a">Open a</button></div>${outer.markup("a", content)}`);
      await click(tab, "open-a");
      if (open) await tab.evaluate(`${open}; true`);
      else await click(tab, "open-b");
      await rest(tab);
      const state = () => tab.evaluate(`[location.pathname.endsWith("/sent") ? "sent" : "", ...["a", "b"].filter(${IS_OPEN})].join()`);
      // The panel of a drawer covers the button: there the program clicks it.
      const hit = async () => {
        if (!kind.endsWith("drawer")) return click(tab, "btn");
        await tab.evaluate(`document.getElementById("btn").click(); true`);
        await rest(tab);
      };
      const before = await state();
      await hit();
      const after = await state();
      check(`${name}: closes it alone`, before === ",a,b" && after === ",a", `${before} then ${after}`);
      await hit();
      const last = await state();
      check(`${name}, a second click: closes the outer one`, last === "", last);
    });
  }

  const link = (id, attrs) => `<a id="${id}" href="#/route" ${attrs}>${id}</a>`;
  for (const [what, outer, inner, attrs, left] of [
    ["a close link in a dialog in a drawer", "drawer", "dialog", "data-sm-dialog-close", "a"],
    // A destination closes each modal drawer around it.
    ["a destination that closes a dialog in a drawer", "drawer", "dialog", `class="sm-drawer__link" data-sm-dialog-close`, ""],
    ["a destination that closes a drawer in a drawer", "drawer", "drawer", `class="sm-drawer__link" data-sm-drawer-close`, ""],
    ["a destination in a drawer in a drawer", "drawer", "drawer", `class="sm-drawer__link"`, ""],
  ]) {
    task(`617 ${what}`, async (tab, check) => {
      await start(tab, outer, inner, { inInner: link("link", attrs) });
      await click(tab, "link");
      check(`617 ${what}: leaves ${left ? "the drawer" : "nothing"} open`, (await openOnes(tab)) === left, await openOnes(tab));
      check(`617 ${what}: the browser follows it`, (await hash(tab)) === "#/route", await hash(tab));
    });
  }
};
