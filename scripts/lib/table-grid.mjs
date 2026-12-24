// Issue 509, item 11: the row selection keys and the `grid` option of the HTML
// table. Part of elements-js-probe.mjs. The markup is the output of
// crates/surface-material-html/tests/table_grid_509.rs.
import { readFileSync } from "node:fs";
import { sleep } from "./cdp.mjs";

const fixture = readFileSync(
  new URL("../../crates/surface-material-html/tests/fixtures/table_grid_509.html", import.meta.url),
  "utf8"
);
const cases = Object.fromEntries(
  [...fixture.matchAll(/<section data-case="([^"]+)">(.*?)<\/section>\n/g)].map((m) => [m[1], m[2]])
);

const SHIFT = 8;
const CTRL = 2;

export const tableGridChecks = async ({ check, js, css, send, evaluate, press, mouse, center, clickOn }) => {
  const is = (name, got, want) => {
    const ok = JSON.stringify(got) === JSON.stringify(want);
    check(`509 table ${name}`, ok, ok ? "" : `got ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`);
  };

  const load = async (body, { script = true, dir = "ltr", style = "" } = {}) => {
    await send("Page.navigate", { url: "about:blank" });
    await sleep(30);
    const html = `<!doctype html><html lang="en" dir="${dir}"><head><style>${css}${style}</style></head><body><button type="button" id="before">before</button>${body}<button type="button" id="after">after</button><div style="height:2000px"></div></body></html>`;
    await evaluate(`document.open(); document.write(${JSON.stringify(html)}); document.close();
      addEventListener("click", (e) => { if (e.target.closest("a")) e.preventDefault(); });
      window.changes = []; window.clicks = [];
      addEventListener("change", (e) => changes.push(e.target.id));
      addEventListener("click", (e) => { if (e.target.id) clicks.push(e.target.id); });
      true`);
    if (script) await upgrade();
  };
  const upgrade = async () => {
    await evaluate(`(() => { ${js}\n;defineSurfaceElements(); })(); true`);
    await sleep(30);
  };

  // What has the focus: the id of a control, or the row and column of a cell.
  const at = () =>
    evaluate(`(() => { const e = document.activeElement;
      if (e.matches("th, td")) return "cell " + e.parentElement.rowIndex + "," + e.cellIndex;
      return e.id || e.className.split(" ")[0] || e.tagName; })()`);
  const focus = (selector) => evaluate(`document.querySelector(${JSON.stringify(selector)}).focus(); true`);
  const cell = (row, column) => evaluate(`document.querySelector("table").rows[${row}].cells[${column}].focus(); true`);
  const walk = async (keys) => {
    const seen = [];
    for (const key of keys) {
      const [name, modifiers] = Array.isArray(key) ? key : [key, 0];
      await press(name, modifiers);
      seen.push(await at());
    }
    return seen;
  };
  /** The Tab stops of the page, from `before` to `after`. */
  const tabStops = async () => {
    await focus("#before");
    const seen = [];
    for (let i = 0; i < 60; i += 1) {
      await press("Tab");
      seen.push(await at());
      if (seen.at(-1) === "after") break;
    }
    return seen;
  };

  // The default table: keys for row selection only.
  await load(cases.rows, { script: false });
  const native = await tabStops();
  await load(cases.rows);
  is("default: Tab order does not change", await tabStops(), native);
  is("default: the region keeps its stop", await evaluate(`document.querySelector(".sm-table").getAttribute("tabindex")`), "0");
  is("default: no grid role and no cell tabindex", await evaluate(`[document.querySelector("table").getAttribute("role"), document.querySelectorAll("th[tabindex], td[tabindex]").length].join()`), ",0");
  await focus("#rw-c1");
  is("default: Down, Up, End and Home move between the rows", await walk(["ArrowDown", "ArrowDown", "ArrowUp", "End", "Home"]), ["rw-c4", "rw-c5", "rw-c4", "rw-c5", "rw-c1"]);
  is("default: the arrows stop at the first and the last row", [...(await walk(["ArrowUp"])), ...(await walk(["End", "ArrowDown"]))], ["rw-c1", "rw-c5", "rw-c5"]);
  is("default: a handled key does not scroll the page", await evaluate("scrollY"), 0);
  await focus("#rw-c1");
  is("default: a key with a modifier is not taken", await walk([["ArrowDown", SHIFT]]), ["rw-c1"]);
  is("default: no arrow left or right", await walk(["ArrowRight", "ArrowLeft"]), ["rw-c1", "rw-c1"]);
  await focus("#rw-l1");
  is("default: another control has no row keys", await walk(["ArrowDown"]), ["rw-l1"]);
  await focus("#rw-select-all");
  is("default: the select-all box has no row keys", await walk(["ArrowDown"]), ["rw-select-all"]);
  await focus("#rw-c4");
  await press("Space");
  is("default: Space checks the box, with one change", await evaluate(`[document.getElementById("rw-c4").checked, changes.join(), document.getElementById("rw-4").getAttribute("aria-selected")]`), [true, "rw-c4", "true"]);

  await load(cases.rows, { dir: "rtl" });
  await focus("#rw-c1");
  is("default, right to left: Down and Up are the same", await walk(["ArrowDown", "ArrowUp"]), ["rw-c4", "rw-c1"]);

  await load(cases.rows);
  await evaluate(`document.getElementById("rw-4").hidden = true; true`);
  await focus("#rw-c1");
  is("default: a hidden row is skipped", await walk(["ArrowDown"]), ["rw-c5"]);

  await load(cases.rows);
  await evaluate(`document.querySelector("tbody").append(Object.assign(document.getElementById("rw-5").cloneNode(true), { id: "rw-6" })); document.querySelector("#rw-6 input").id = "rw-c6"; true`);
  await focus("#rw-c5");
  is("default: a row added later is reached", await walk(["ArrowDown"]), ["rw-c6"]);

  // The grid without the script: a native table.
  await load(cases.grid, { script: false });
  const stops = await tabStops();
  is("grid without the script: each control and the region are Tab stops", [stops[0], stops.includes("gr-c1"), stops.includes("gr-y3")], ["gr", true, true]);
  is("grid without the script: no grid role, no focusable cell", await evaluate(`[document.querySelector("table").getAttribute("role"), document.querySelectorAll("th[tabindex], td[tabindex]").length].join()`), ",0");
  await evaluate(`document.querySelector(".sm-table").style.width = "300px"; true`);
  await focus(".sm-table");
  await press("ArrowRight");
  await sleep(300);
  check("509 table grid without the script: the region scrolls by key", (await evaluate(`document.querySelector(".sm-table").scrollLeft`)) > 0);

  // The grid with the script.
  await load(cases.grid);
  is("grid: roles and the region", await evaluate(`[document.querySelector("table").getAttribute("role"), document.querySelector("table").getAttribute("aria-multiselectable"), document.querySelector(".sm-table").hasAttribute("tabindex")]`), ["grid", "true", false]);
  is("grid: one Tab stop", await tabStops(), ["gr-select-all", "after"]);
  await focus("#after");
  is("grid: Shift+Tab comes back to it", await walk([["Tab", SHIFT]]), ["gr-select-all"]);
  is("grid: down the selection column, onto the disabled box's cell", await walk(["ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown"]), ["gr-c1", "cell 2,0", "gr-c3", "gr-c3"]);
  await focus("#gr-c1");
  is("grid: right along a row", await walk(["ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight"]), ["cell 1,1", "cell 1,2", "gr-a1", "cell 1,4", "cell 1,5", "cell 1,5"]);
  is("grid: Home and End in the row", await walk(["Home", "End"]), ["gr-c1", "cell 1,5"]);
  is("grid: Ctrl+Home and Ctrl+End in the table", await walk([["Home", CTRL], ["End", CTRL]]), ["gr-select-all", "cell 3,5"]);
  is("grid: the arrows stop at the edges", await walk(["ArrowDown", "ArrowRight"]), ["cell 3,5", "cell 3,5"]);
  await cell(0, 1);
  is("grid: the header row, with a control in it", await walk(["ArrowRight", "ArrowRight", "ArrowDown", "ArrowUp"]), ["gr-sort", "cell 0,3", "gr-a1", "cell 0,3"]);
  is("grid: the keys did not scroll the page", await evaluate("scrollY"), 0);

  // The stop follows the focus.
  await cell(2, 2);
  await press("Tab");
  is("grid: Tab leaves from any cell", await at(), "after");
  is("grid: and comes back to that cell", await walk([["Tab", SHIFT]]), ["cell 2,2"]);
  await clickOn("#gr-3 td:nth-child(2)");
  is("grid: a click moves the stop", await evaluate(`[...document.querySelectorAll("th, td, input, .sm-table button")].filter((e) => e.tabIndex >= 0 && !e.disabled).map((e) => e.id || e.tagName)`), ["TD"]);
  is("grid: to the clicked cell", await tabStops(), ["cell 3,1", "after"]);

  // Enter and Escape.
  await load(cases.grid);
  await cell(1, 5);
  is("grid: Enter goes into a cell, Tab moves in it", await walk(["Enter", "Tab"]), ["gr-x1", "gr-y1"]);
  is("grid: inside, the arrows belong to the control", await walk(["ArrowLeft", "ArrowDown"]), ["gr-y1", "gr-y1"]);
  is("grid: Escape comes back to the cell", await walk(["Escape"]), ["cell 1,5"]);
  is("grid: the arrows move again", await walk(["ArrowDown"]), ["cell 2,5"]);
  await press("Enter");
  is("grid: Tab after the last control leaves the table", await walk(["Tab", "Tab"]), ["gr-y2", "after"]);
  is("grid: and Shift+Tab comes back to that cell", await walk([["Tab", SHIFT]]), ["cell 2,5"]);
  await cell(1, 4);
  is("grid: a text field is entered", await walk(["Enter"]), ["gr-n1"]);
  await evaluate(`document.getElementById("gr-n1").setSelectionRange(2, 2); true`);
  await press("ArrowLeft");
  is("grid: it keeps its arrow keys", await evaluate(`[document.activeElement.id, document.activeElement.selectionStart]`), ["gr-n1", 1]);
  is("grid: it keeps Home and Space", await (async () => { await press("Home"); await press("Space"); return evaluate(`[document.activeElement.value, changes.filter((c) => c !== "gr-n1").length]`); })(), [" abc", 0]);
  is("grid: and Escape comes back", await walk(["Escape"]), ["cell 1,4"]);
  await cell(1, 3);
  await evaluate(`document.getElementById("gr-a1").focus(); clicks.length = 0; true`);
  await press("Enter");
  is("grid: Enter on a button activates it", await evaluate("clicks.join()"), "gr-a1");
  await evaluate("clicks.length = 0; true");
  await press("Space");
  is("grid: Space on a button keeps what the button does", await evaluate(`[clicks.join(), document.getElementById("gr-c1").checked]`), ["gr-a1", false]);

  // Space toggles the row.
  await load(cases.grid);
  await cell(1, 1);
  await press("Space");
  is("grid: Space on a cell selects the row, with one change", await evaluate(`[document.getElementById("gr-c1").checked, changes.join(), document.getElementById("gr-1").getAttribute("aria-selected"), document.getElementById("gr-1").classList.contains("sm-table__row--selected"), document.getElementById("gr-select-all").indeterminate]`), [true, "gr-c1", "true", true, true]);
  is("grid: the focus stays", await at(), "cell 1,1");
  await press("Space");
  is("grid: and again clears it", await evaluate(`[document.getElementById("gr-c1").checked, changes.length]`), [false, 2]);
  await cell(2, 1);
  await press("Space");
  is("grid: a disabled box stays", await evaluate(`[document.getElementById("gr-c2").checked, changes.length]`), [false, 2]);
  await cell(0, 1);
  await press("Space");
  is("grid: Space in the header selects nothing", await evaluate("changes.length"), 2);
  is("grid: Space does not scroll the page", await evaluate("scrollY"), 0);
  await focus("#gr-c1");
  await press("Space");
  is("grid: Space on the box itself toggles once", await evaluate(`[document.getElementById("gr-c1").checked, changes.length]`), [true, 3]);

  await load(cases.grid, { dir: "rtl" });
  await cell(1, 1);
  is("grid, right to left: the arrows follow the visual order", await walk(["ArrowLeft", "ArrowRight", "ArrowRight", "Home", "End"]), ["cell 1,2", "cell 1,1", "gr-c1", "gr-c1", "cell 1,5"]);

  await load(cases.grid);
  await evaluate(`const t = document.querySelector("table"); t.rows[2].hidden = true; for (const r of t.rows) r.cells[1].style.display = "none"; true`);
  await focus("#gr-c1");
  is("grid: hidden rows and columns are skipped", await walk(["ArrowDown", "ArrowUp", "ArrowRight"]), ["gr-c3", "gr-c1", "cell 1,2"]);

  // The application changes the table.
  await load(cases.grid);
  await evaluate(`const row = document.getElementById("gr-3").cloneNode(true); row.id = "gr-4"; for (const e of row.querySelectorAll("[id]")) e.id += "-new"; for (const e of row.querySelectorAll("[tabindex]")) e.removeAttribute("tabindex"); row.removeAttribute("tabindex"); document.querySelector("tbody").append(row); true`);
  await sleep(30);
  is("grid: a row added later adds no Tab stop", await tabStops(), ["gr-select-all", "after"]);
  await focus("#gr-c3");
  is("grid: and it is reached", await walk(["ArrowDown", "ArrowRight"]), ["gr-c3-new", "cell 4,1"]);
  await evaluate(`document.querySelector("tbody").innerHTML = ""; true`);
  await sleep(30);
  is("grid: one stop when all rows are gone", await tabStops(), ["gr-select-all", "after"]);
  await load(cases.grid);
  await evaluate(`document.getElementById("gr-select-all").disabled = true; true`);
  await sleep(30);
  is("grid: a stop that is disabled moves to its cell", await tabStops(), ["gr-sort", "after"]);
  await load(cases.grid, { script: false });
  await focus("#gr-c3");
  await upgrade();
  is("grid: a late script keeps the focus", await at(), "gr-c3");
  is("grid: and makes it the stop", await tabStops(), ["gr-c3", "after"]);

  // Small tables.
  await load(cases["grid-disabled-first"]);
  is("grid: the stop is the first enabled control", await tabStops(), ["df-c1", "after"]);
  await load(cases["grid-plain"]);
  is("grid without controls: the stop is the first cell", await tabStops(), ["cell 0,0", "after"]);
  await focus("#after");
  await walk([["Tab", SHIFT]]);
  is("grid without selection: moves and Space", await walk(["ArrowDown", "ArrowRight", "Space", "Enter", "Escape"]), ["cell 1,0", "cell 1,1", "cell 1,1", "cell 1,1", "cell 1,1"]);
  is("grid without selection: not multiselectable", await evaluate(`document.querySelector("table").getAttribute("aria-multiselectable")`), null);
  is("grid without selection: Space does not scroll the page", await evaluate("scrollY"), 0);
  await load(cases["grid-empty"]);
  is("empty grid: one stop", await tabStops(), ["cell 0,0", "after"]);
  await cell(0, 2);
  is("empty grid: down to the empty cell and back to the column", await walk(["ArrowDown", "ArrowRight", "ArrowUp"]), ["cell 1,0", "cell 1,0", "cell 0,2"]);
  await load(cases["grid-one"]);
  await cell(1, 0);
  is("grid with one row", await walk(["ArrowDown", "ArrowUp", "ArrowUp", "ArrowDown"]), ["cell 1,0", "cell 0,0", "cell 0,0", "cell 1,0"]);

  // Controls that use the arrows.
  await load(cases["grid-arrows"]);
  await cell(1, 0);
  is("grid: a select, a menu button and a radio are cells to enter", await walk(["ArrowRight", "ArrowRight"]), ["cell 1,1", "cell 1,2"]);
  is("grid: Enter and Escape on a radio", await walk(["Enter", "Escape"]), ["ar-r", "cell 1,2"]);
  is("grid: Enter and Escape on a menu button", await walk(["ArrowLeft", "Enter", "Escape"]), ["cell 1,1", "ar-m", "cell 1,1"]);

  // Widgets with a Tab stop of their own inside a cell.
  const inner = `<surface-segmented-button data-sm-selection="single"><div class="sm-segmented" role="radiogroup"><button type="button" id="s1" role="radio" aria-checked="true" class="sm-segmented__item">A</button><button type="button" id="s2" role="radio" aria-checked="false" class="sm-segmented__item">B</button></div></surface-segmented-button>`;
  await load(cases["grid-plain"].replace(">Report<", `>${inner}<`));
  is("grid: a group inside a cell adds no stop", await tabStops(), ["cell 1,0", "after"]);
  await cell(1, 0);
  is("grid: the group is entered and keeps its arrows", await walk(["Enter", "ArrowRight", "Escape"]), ["s1", "s2", "cell 1,0"]);

  // Review of item 11: what a widget writes inside a cell stays its own.
  const tabIndexes = (...ids) => evaluate(`${JSON.stringify(ids)}.map((id) => document.getElementById(id).getAttribute("tabindex"))`);
  await load(cases["grid-plain"].replace(">Report<", `>${inner}<`));
  await cell(1, 0);
  await walk(["Enter", "ArrowRight"]);
  is("grid: a group that is entered keeps one stop after its arrow", await tabIndexes("s1", "s2"), ["-1", "0"]);
  is("grid: so Shift+Tab leaves the table", await walk([["Tab", SHIFT]]), ["before"]);
  await load(cases["grid-plain"].replace(">Report<", `>${inner}<`));
  await clickOn("#s2");
  is("grid: a click in a group moves its one stop", await tabIndexes("s1", "s2"), ["-1", "0"]);
  await load(cases["grid-plain"].replace(">Report<", `>${inner}<`));
  await evaluate(`document.getElementById("s2").click(); true`);
  await sleep(30);
  await cell(1, 0);
  is("grid: Enter goes to the item that the application chose", await walk(["Enter"]), ["s2"]);
  is("grid: and it is the one stop of the group", await tabIndexes("s1", "s2"), ["-1", "0"]);

  // The table upgrades before the group, which finds its values already there.
  await load(cases["grid-plain"].replace(">Report<", `>${inner}<`));
  await cell(1, 0);
  is("grid: Tab in a group that is entered leaves the table", await walk(["Enter", "Tab"]), ["s1", "after"]);
  await load(cases["grid-plain"].replace(">Report<", `>${inner}<`));
  await evaluate(`document.getElementById("s1").disabled = true; true`);
  await sleep(30);
  await evaluate(`document.getElementById("s1").disabled = false; true`);
  await sleep(30);
  await cell(1, 0);
  is("grid: a group has one stop after its first item was disabled for a time", [await walk(["Enter"]), await tabIndexes("s1", "s2")], [["s2"], ["-1", "0"]]);

  // A grid inside a cell of a grid keeps its own values.
  await load(cases["grid-plain"].replace(">Report<", `>${cases.grid}<`));
  await evaluate(`document.getElementById("gr-x1").focus(); true`);
  is("grid in a grid: Tab moves inside a cell of the inner one", await walk(["Tab"]), ["gr-y1"]);
  await press("Escape");
  is("grid in a grid: Escape comes back to the inner cell", await evaluate(`document.activeElement === document.getElementById("gr-x1").closest("td")`), true);

  // The element starts again on the same table: its own values are not the application's.
  for (const [what, change] of [
    ["the select-all box is replaced", `const old = document.getElementById("gr-select-all"); const box = old.cloneNode(); box.removeAttribute("tabindex"); old.replaceWith(box)`],
    ["the element moves in the page", `document.getElementById("after").before(document.querySelector("surface-table"))`],
  ]) {
    await load(cases.grid);
    await evaluate(`${change}; true`);
    await sleep(30);
    await cell(1, 5);
    is(`grid: after ${what}, Tab still moves inside a cell`, await walk(["Enter", "Tab", "Tab"]), ["gr-x1", "gr-y1", "after"]);
  }

  // A native dialog or popover inside a cell takes its own Escape first.
  const layer = (tag) => `<button type="button" id="open">Open</button><${tag}><button type="button" id="in">In</button><button type="button" id="in2">In 2</button></${tag.split(" ")[0]}>`;
  for (const [what, tag, open] of [
    ["dialog", `dialog id="ly"`, "showModal"],
    ["popover", `div id="ly" popover`, "showPopover"],
  ]) {
    const shown = `document.getElementById("ly").matches(":modal, :popover-open")`;
    for (const from of what === "popover" ? ["in", "open"] : ["in"]) {
      await load(cases["grid-plain"].replace(">Report<", `>${layer(tag)}<`));
      await focus("#open");
      await evaluate(`document.getElementById("ly").${open}(); document.getElementById("${from}").focus(); true`);
      await press("Escape");
      await sleep(50);
      is(`grid: Escape closes a native ${what} in a cell, from #${from}`, [await evaluate(shown), await at()], [false, "open"]);
    }
  }

  // A menu in a cell.
  const menu = `<surface-menu><div class="sm-menu"><span data-sm-menu-trigger><button type="button" id="mt">Menu</button></span><ul role="menu" id="ml" hidden><li role="menuitem" id="m1" tabindex="-1">Copy</li><li role="menuitem" id="m2" tabindex="-1">Move</li></ul></div></surface-menu>`;
  await load(cases["grid-plain"].replace(">Report<", `>${menu}<`));
  await cell(1, 0);
  is("grid: a menu in a cell keeps its keys", await walk(["Enter", "ArrowDown", "ArrowDown", "Escape", "Escape", "ArrowDown"]), ["mt", "m1", "m2", "mt", "cell 1,0", "cell 2,0"]);

  // A region that scrolls sideways is not a stop of its own.
  await load(cases["grid-wide"], { style: ".sm-table { width: 300px }" });
  is("grid: a region that scrolls adds no stop", [await evaluate(`(() => { const e = document.querySelector(".sm-table"); return e.scrollWidth > e.clientWidth; })()`), await tabStops()], [true, ["cell 0,0", "after"]]);

  // A table that is shown later.
  await load(`<div id="panel" hidden>${cases.grid}</div>`);
  await evaluate(`document.getElementById("panel").hidden = false; true`);
  await sleep(50);
  is("grid: a table that is shown later has one stop", await tabStops(), ["gr-select-all", "after"]);

  // In a shadow tree, a change of the table does not end the stay in a cell.
  await load(`<div id="host"></div>`);
  await evaluate(`window.shadow = document.getElementById("host").attachShadow({ mode: "open" }); shadow.innerHTML = ${JSON.stringify(cases.grid)}; true`);
  await sleep(30);
  await evaluate(`shadow.getElementById("gr-x1").focus(); shadow.getElementById("gr-a3").disabled = true; true`);
  await sleep(30);
  await press("Tab");
  is("grid in a shadow tree: Tab moves inside a cell after a change", await evaluate("shadow.activeElement?.id"), "gr-y1");

  // Second review. A popover that its button opens is reached with Tab.
  await load(cases["grid-plain"].replace(">Report<", `><button type="button" id="open" popovertarget="ly">Open</button><div id="ly" popover><button type="button" id="in">In</button><button type="button" id="in2">In 2</button></div><`));
  await focus("#open");
  await press("Enter");
  await sleep(50);
  is("grid: Tab goes into a popover that a cell opened", await walk(["Tab", "Tab"]), ["in", "in2"]);
  await press("Escape");
  await sleep(50);
  is("grid: after it closed, the arrows move between the cells", [await at(), await walk(["ArrowDown"])], ["open", ["cell 2,0"]]);

  // More native dialogs that close with Escape.
  await load(cases["grid-plain"].replace(">Report<", `><div id="component"></div><`));
  await evaluate(`const tree = document.getElementById("component").attachShadow({ mode: "open" }); tree.innerHTML = '<dialog><button>In</button><button>In 2</button></dialog>'; window.inner = tree.querySelector("dialog"); inner.showModal(); true`);
  await press("Escape");
  await sleep(50);
  is("grid: Escape closes a native modal in the shadow tree of a component", await evaluate("inner.open"), false);
  await load(cases["grid-plain"].replace(">Report<", `>${layer(`dialog id="ly" closedby="closerequest"`)}<`));
  await evaluate(`document.getElementById("ly").show(); document.getElementById("in").focus(); true`);
  await press("Escape");
  await sleep(50);
  is("grid: Escape closes a dialog with closedby", await evaluate(`document.getElementById("ly").open`), false);
  await load(cases["grid-plain"].replace(">Report<", `><dialog id="ly"><button type="button" id="in">In</button></dialog><`));
  await evaluate(`document.getElementById("ly").showModal(); true`);
  await press("ArrowDown");
  await press("Escape");
  await sleep(50);
  is("grid: the arrows in a modal with one control do not move the stop", await tabStops(), ["cell 1,0", "after"]);

  // The option is read at the start only.
  await load(cases.grid);
  await evaluate(`document.querySelector(".sm-table").removeAttribute("data-sm-grid"); document.getElementById("gr-2").remove(); true`);
  await sleep(30);
  await focus("#gr-c1");
  is("grid: without its attribute later, it stays a grid", await walk(["ArrowDown", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight", "Enter"]), ["gr-c3", "cell 2,1", "cell 2,2", "gr-a3", "cell 2,4", "cell 2,5", "gr-x3"]);

  // The selection of a table in a cell is not that of the outer one.
  await load(cases["grid-plain"].replace(">Report<", `>${cases.grid}<`));
  is("grid in a grid: only the inner one is multiselectable", await evaluate(`[...document.querySelectorAll("table")].map((t) => t.getAttribute("aria-multiselectable"))`), [null, "true"]);

  // A carousel in a cell keeps its slide when one of its parts is new.
  const slides = [1, 2, 3].map((n) => `<li class="sm-carousel__item" id="cs${n}" ${n === 1 ? 'tabindex="0"' : 'tabindex="-1"'}>S${n}</li>`).join("");
  await load(cases["grid-plain"].replace(">Report<", `><surface-carousel><div class="sm-carousel"><button type="button" data-sm-carousel-prev id="cp">prev</button><ul class="sm-carousel__track">${slides}</ul><button type="button" data-sm-carousel-next id="cn">next</button></div></surface-carousel><`));
  await evaluate(`document.getElementById("cs1").focus(); true`);
  await press("ArrowRight");
  await focus("#after");
  await evaluate(`const prev = document.getElementById("cp"); const fresh = prev.cloneNode(true); fresh.disabled = false; prev.replaceWith(fresh); true`);
  await sleep(50);
  is("grid: a carousel in a cell keeps its slide when a button is new", await evaluate(`document.getElementById("cp").disabled`), false);

  // An arrow key inside a cell reads that cell, not the whole table.
  const reads = async (rows, group = inner) => {
    await load(cases["grid-plain"].replace(">Report<", `>${group}<`));
    await evaluate(`const row = document.getElementById("pl-3"); for (let i = 0; i < ${rows}; i += 1) { const more = row.cloneNode(true); more.id = "more" + i; row.after(more); } true`);
    await sleep(50);
    await cell(1, 0);
    await press("Enter");
    await evaluate(`window.reads = 0; const real = Element.prototype.getClientRects; Element.prototype.getClientRects = function () { window.reads += 1; return real.call(this); }; true`);
    await press("ArrowRight");
    return [await at(), await evaluate("reads")];
  };
  is("grid: an arrow in a cell costs the same in a long table", await reads(200), await reads(0));
  // As the builder writes it: each choice also shows and hides the check marks.
  const checked = inner.replace(/(<button[^>]*>)/g, `$1<span class="sm-segmented__check-wrap" hidden></span>`);
  is("grid: also for a group with check marks", await reads(200, checked), await reads(0, checked));

  // Two grids do not write against each other when the inner one loses its
  // attribute. The page removes the table when they do, so that it can answer.
  await load(cases["grid-plain"].replace(">Report<", `>${cases.grid}<`));
  await evaluate(`window.writes = 0; const outer = document.querySelector("surface-table");
    new MutationObserver((records) => { writes += records.length; if (writes > 2000) outer.remove(); }).observe(outer, { subtree: true, attributes: true, attributeFilter: ["tabindex"] });
    document.getElementById("gr").removeAttribute("data-sm-grid"); document.getElementById("gr-c1").setAttribute("tabindex", "0"); true`);
  await sleep(50);
  const writes = await evaluate("writes");
  check("509 table grid in a grid: no loop when the inner one loses its attribute", writes < 100, `writes=${writes}`);
  await evaluate(`document.getElementById("gr-x1")?.focus(); true`);
  is("grid in a grid: and the inner one keeps its keys", await walk(["Tab", "Escape", "ArrowUp"]), ["gr-y1", "cell 1,5", "cell 0,5"]);

  // A row that moves to an earlier grid: the grid it left does not answer for
  // it. `focusout` is held back, for a browser that sends none on a removal.
  const two = `<button type="button" id="x1">Move</button><button type="button" id="y1">Edit</button>`;
  const named = (id, content) => cases["grid-plain"].replaceAll('id="pl', `id="${id}`).replace(">Report<", `>${content}<`);
  await load(named("aa", "Report") + named("bb", two));
  await evaluate(`document.getElementById("x1").addEventListener("click", (e) => {
    const hold = (out) => out.stopImmediatePropagation();
    addEventListener("focusout", hold, true); document.querySelector("#aa tbody").append(e.target.closest("tr")); removeEventListener("focusout", hold, true);
  }); document.getElementById("x1").focus(); true`);
  await press("Enter");
  await sleep(50);
  await focus("#x1");
  is("grid: Tab moves inside a cell of a row from another grid", await walk(["Tab"]), ["y1"]);

  // Inside a dialog, the first Escape comes back to the cell.
  await load(`<surface-dialog data-sm-dialog-id="gd"><dialog class="sm-dialog" id="gd"><div class="sm-dialog__surface">${cases.grid}</div></dialog></surface-dialog>`);
  await evaluate(`document.getElementById("gd").showModal(); true`);
  await cell(1, 5);
  is("grid in a dialog: Escape comes back to the cell", await walk(["Enter", "Escape"]), ["gr-x1", "cell 1,5"]);
  is("grid in a dialog: the dialog stays open", await evaluate(`document.getElementById("gd").open`), true);
  await press("Escape");
  await sleep(100);
  is("grid in a dialog: the next Escape closes it", await evaluate(`document.getElementById("gd").open`), false);

  // Scroll by key: sideways, and under a sticky header.
  const inView = () =>
    evaluate(`(() => { const e = document.activeElement.getBoundingClientRect(), box = document.querySelector(".sm-table").getBoundingClientRect(), head = document.querySelector("thead").getBoundingClientRect(); const top = document.activeElement.closest("thead") ? box.top : Math.max(box.top, getComputedStyle(document.querySelector("thead th")).position === "sticky" ? head.bottom : box.top); return e.left >= box.left - 1 && e.right <= box.right + 1 && e.top >= top - 1 && e.bottom <= box.bottom + 1; })()`);
  const sticky = ".sm-table { max-height: 220px; overflow: auto; width: 400px } .sm-table thead th { position: sticky; top: 0; background: #fff }";
  for (const dir of ["ltr", "rtl"]) {
    await load(cases["grid-wide"], { dir, style: sticky });
    await focus("#before");
    await press("Tab");
    const seen = [];
    for (const key of ["End", ["End", CTRL], "Home", ...Array(12).fill("ArrowUp")]) {
      const [name, modifiers] = Array.isArray(key) ? key : [key, 0];
      await press(name, modifiers);
      if (!(await inView())) seen.push(`${name} at ${await at()}`);
    }
    is(`grid ${dir}: each focused cell is scrolled into view, below a sticky header`, seen, []);
    is(`grid ${dir}: back at the first row`, await at(), "cell 0,0");
    for (const key of Array(12).fill("ArrowDown")) await press(key);
    check(`509 table grid ${dir}: the last row is in view`, await inView(), await at());
  }

  // Forced colors: a ring on the focused cell, also on a selected row.
  await send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
  await load(cases.grid);
  await cell(1, 1);
  await press("Space");
  await press("ArrowRight");
  const ring = `(() => { const s = getComputedStyle(document.activeElement); const probe = document.body.appendChild(document.createElement("i")); probe.style.color = "CanvasText"; const system = getComputedStyle(probe).color; probe.remove(); return [s.outlineStyle, s.outlineWidth, s.outlineColor === system]; })()`;
  is("grid, forced colors: the focused cell of a selected row has a ring", await evaluate(ring), ["solid", "3px", true]);
  await send("Emulation.setEmulatedMedia", { features: [] });

  // A part that the server replaces (issue 549).
  for (const [what, swap] of [
    ["region", `host.querySelector(".sm-table").replaceWith(fresh(".sm-table"))`],
    ["table", `host.querySelector("table").replaceWith(fresh("table"))`],
    ["innerHTML of the host", `host.innerHTML = server.content.firstElementChild.innerHTML`],
  ]) {
    await load(cases.grid);
    await evaluate(`window.host = document.querySelector("surface-table"); window.server = document.createElement("template");
      server.innerHTML = ${JSON.stringify(cases.grid)}; window.fresh = (s) => server.content.firstElementChild.querySelector(s).cloneNode(true); ${swap}; true`);
    await sleep(30);
    is(`grid, new ${what}: a grid with one stop`, [await evaluate(`[document.querySelector("table").getAttribute("role"), document.querySelector(".sm-table").hasAttribute("tabindex")]`), await tabStops()], [["grid", false], ["gr-select-all", "after"]]);
    await focus("#gr-c1");
    is(`grid, new ${what}: the keys work`, await walk(["ArrowRight", "ArrowDown"]), ["cell 1,1", "cell 2,1"]);
    await press("ArrowUp");
    await press("Space");
    is(`grid, new ${what}: Space toggles once`, await evaluate("changes.join()"), "gr-c1");
  }
};
