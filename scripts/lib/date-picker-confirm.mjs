// The HTML date picker with `confirm` (issue 509): OK, Cancel, the draft and
// the input mode. Part of date-picker.mjs, which sets the date and the zone.
import { readFileSync } from "node:fs";
import { until } from "./cdp.mjs";

const fixture = readFileSync(
  new URL("../../crates/surface-material-html/tests/fixtures/date_picker_509_confirm.html", import.meta.url),
  "utf8"
);
const cases = Object.fromEntries(
  [...fixture.matchAll(/<section data-case="([^"]+)">(.*?)<\/section>/g)].map((m) => [m[1], m[2]])
);
const form = (...names) => `<form id="form" action="about:blank">${names.map((n) => cases[n]).join("")}</form>`;

export const confirmChecks = async (tools) => {
  const { is, load, section, js, send, evaluate, press, center, clickAt, clickOn, q, all, title, focused, open, keys } = tools;

  /** What the page sees: the events that reach the document. */
  const watch = () =>
    evaluate(`(() => { window.__log = [];
      for (const type of ["input", "change", "submit"]) document.addEventListener(type, (e) => {
        window.__log.push(type + ":" + (e.target.getAttribute("name") || e.target.getAttribute("data-sm-date-field") || e.target.tagName));
        if (type === "submit") e.preventDefault();
      });
      return true; })()`);
  /** The events since the last call. */
  const log = () => evaluate("window.__log.splice(0)");
  const data = () => evaluate(`[...new FormData(document.getElementById("form"))].map(([k, v]) => k + "=" + v)`);
  const toggle = (id) => clickOn(`#${id} [data-sm-date-toggle]`);
  /** Scroll as a user does, then click: in a low window a month of six rows
      puts OK and Cancel under the edge of the dialog. */
  const reachAndClick = async (selector) => {
    await evaluate(`document.querySelector(${JSON.stringify(selector)})?.scrollIntoView({ block: "nearest" }); true`);
    await clickOn(selector);
  };
  const day = (id, iso) => reachAndClick(`#${id} [data-sm-date="${iso}"]`);
  const ok = (id) => reachAndClick(`#${id} [data-sm-date-confirm]`);
  const cancel = (id) => reachAndClick(`#${id} [data-sm-date-close]`);
  const mode = (id) => reachAndClick(`#${id} [data-sm-date-mode]`);
  const next = (id) => reachAndClick(`#${id} [data-sm-date-next]`);
  const okOff = (id) => evaluate(`${q(id, "[data-sm-date-confirm]")}.disabled`);
  const chosen = (id) => evaluate(`${all(id, ".sm-date-picker__day--selected")}.map((e) => e.dataset.smDate)`);
  const between = (id) => evaluate(`${all(id, ".sm-date-picker__day--in-range")}.length`);
  const values = (id) => evaluate(`${all(id, "input[name]")}.map((e) => e.value)`);
  const fieldValues = (id) => evaluate(`${all(id, "[data-sm-date-field]")}.map((e) => e.value)`);
  const field = (id, which) => q(id, `[data-sm-date-field="${which}"]`);
  /** The shown error, and the fields that carry it. */
  const error = (id) =>
    evaluate(`(() => { const p = ${q(id, ".sm-date-picker__field-error")};
      const bad = ${all(id, '[data-sm-date-field][aria-invalid="true"]')};
      return [p.textContent, bad.map((e) => e.dataset.smDateField), bad.every((e) => e.getAttribute("aria-describedby") === p.id)]; })()`);
  /** The segments of a date field in this browser: a spare field says. */
  let order;
  const segments = async () => {
    await evaluate(`(() => { const f = document.createElement("input"); f.type = "date"; f.id = "spare"; f.value = "2001-02-03"; document.body.append(f); f.focus(); return true; })()`);
    await press("7");
    const got = await evaluate(`(() => { const f = document.getElementById("spare"); const v = f.value; f.remove(); return v; })()`);
    if (got.startsWith("2001-07")) return ["month", "day", "year"];
    return got.endsWith("02-07") ? ["day", "month", "year"] : ["year", "month", "day"];
  };
  /** Type a date with the keys, in the order of the field. */
  const type = async (id, which, iso) => {
    // With `max` the year takes four digits and moves on by itself.
    const moves = await evaluate(`${field(id, which)}.focus(), ${field(id, which)}.max !== ""`);
    const [year, month, dayOfMonth] = iso.split("-");
    const text = { year, month, day: dayOfMonth };
    for (const [at, part] of order.entries()) {
      for (const digit of text[part]) await press(digit);
      if (part === "year" && !moves && at < order.length - 1) await press("ArrowRight");
    }
  };
  /** A value without the keys, as a paste or the native calendar gives it. */
  const fill = (id, which, value) =>
    evaluate(`(() => { const f = ${field(id, which)}; f.value = "${value}"; f.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`);
  /** Leave the fields. A date field has several Tab stops of its own. */
  const leave = (id) => evaluate(`${q(id, "[data-sm-date-close]")}.focus(); true`);
  const start = async (body, options) => {
    await load(body, options);
    await watch();
  };

  await section("confirm: without the option", async () => {
    await start(form("plain"));
    await toggle("plain");
    await day("plain", "2027-03-22");
    is("without confirm a day press commits with one change and closes", [await log(), await values("plain"), await open("plain")], [["change:plain"], ["2027-03-22"], false]);
  });

  await section("confirm: OK and Cancel", async () => {
    await start(form("ok", "none"));
    await toggle("ok");
    await day("ok", "2027-03-22");
    is("a day press marks a draft only", [await chosen("ok"), await values("ok"), await data(), await log(), await open("ok")], [["2027-03-22"], ["2027-03-20"], ["ok=2027-03-20", "none="], [], true]);
    await cancel("ok");
    is("Cancel closes and leaves the value", [await open("ok"), await values("ok"), await log(), await focused()], [false, ["2027-03-20"], [], "sm-date-picker__toggle"]);
    await toggle("ok");
    await next("ok");
    await day("ok", "2027-04-02");
    await cancel("ok");
    await toggle("ok");
    is("opening again shows the value and its month", [await chosen("ok"), await title("ok"), await focused()], [["2027-03-20"], "March 2027", "2027-03-20"]);
    await day("ok", "2027-03-23");
    await press("Escape");
    is("Escape leaves the value", [await open("ok"), await values("ok"), await log()], [false, ["2027-03-20"], []]);
    await toggle("ok");
    await day("ok", "2027-03-23");
    await clickOn("#ok .sm-date-picker__title");
    await press("Escape");
    is("Escape leaves the years first and keeps the draft", [await open("ok"), await chosen("ok")], [true, ["2027-03-23"]]);
    await clickAt(5, 5);
    is("the backdrop cancels", [await open("ok"), await values("ok"), await log()], [false, ["2027-03-20"], []]);
    await toggle("ok");
    await clickOn("#ok .sm-date-picker__surface .sm-date-picker__weekday");
    is("a press inside the dialog does not", await open("ok"), true);
    await evaluate(`(() => { const i = ${q("ok", "input[name]")}; window.__writes = 0;
      const own = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
      Object.defineProperty(i, "value", { configurable: true, get() { return own.get.call(this); }, set(v) { window.__writes += 1; own.set.call(this, v); } }); return true; })()`);
    await day("ok", "2027-03-25");
    await ok("ok");
    is("OK fires one input and one change and closes", [await log(), await values("ok"), await open("ok"), await focused()], [["input:ok", "change:ok"], ["2027-03-25"], false, "sm-date-picker__toggle"]);
    is("OK writes past a wrapped value setter, as React needs", await evaluate("window.__writes"), 0);
    await toggle("ok");
    await ok("ok");
    is("OK with no change fires nothing", [await log(), await open("ok")], [[], false]);

    await toggle("none");
    is("OK is off with nothing picked", await okOff("none"), true);
    await ok("none");
    is("a press on a disabled OK does nothing", [await open("none"), await log()], [true, []]);
    await day("none", "2027-03-09");
    is("a pick enables OK", await okOff("none"), false);
    is("the other picker keeps its value", await values("ok"), ["2027-03-25"]);
    await evaluate(`${q("none", "[data-sm-date-confirm]")}.focus(); ${q("none", "input[name]")}.value = ""; true`);
    is("a script write of the value that it has keeps the draft", [await okOff("none"), await focused()], [false, "sm-date-picker__action-btn"]);
  });

  await section("confirm: writes and reset while open", async () => {
    await start(form("ok"));
    await toggle("ok");
    await day("ok", "2027-03-22");
    await evaluate(`${q("ok", "input[name]")}.value = "2027-04-07"; true`);
    is("a value that a script writes replaces the draft, and shows its month", [await chosen("ok"), await title("ok"), await log()], [["2027-04-07"], "April 2027", []]);
    await evaluate(`document.getElementById("form").reset(); true`);
    await until("the reset", async () => (await chosen("ok"))[0] === "2027-03-20", 2000).catch(() => {});
    is("a form reset puts the draft back to the default value", [await chosen("ok"), await values("ok"), await open("ok")], [["2027-03-20"], ["2027-03-20"], true]);
    await day("ok", "2027-03-21");
    await evaluate(`${q("ok", "input[name]")}.value = ""; true`);
    await evaluate(`${q("ok", "[data-sm-date-confirm]")}.focus(); true`);
    is("an empty value turns OK off", await okOff("ok"), true);
    await evaluate(`${q("ok", "input[name]")}.value = "2027-03-20"; ${q("ok", "[data-sm-date-confirm]")}.focus(); ${q("ok", "input[name]")}.value = ""; true`);
    is("OK turned off under the focus: the focus goes to Cancel", await evaluate(`document.activeElement.hasAttribute("data-sm-date-close")`), true);
  });

  await section("confirm: range", async () => {
    await start(form("blank", "pair"));
    await toggle("blank");
    is("an empty range: OK is off", await okOff("blank"), true);
    await day("blank", "2026-12-30");
    is("one end: OK stays off, and nothing is written", [await okOff("blank"), await values("blank"), await log()], [true, ["", ""], []]);
    await day("blank", "2026-12-29");
    is("an earlier second day is the new start", [await chosen("blank"), await okOff("blank")], [["2026-12-29"], true]);
    await next("blank");
    await day("blank", "2027-01-05");
    is("a draft over two months: OK is on", [await chosen("blank"), await between("blank"), await okOff("blank")], [["2027-01-05"], 4, false]);
    await ok("blank");
    is("OK writes both ends: one input and one change for each", [await log(), await values("blank")], [["input:a", "change:a", "input:b", "change:b"], ["2026-12-29", "2027-01-05"]]);
    await toggle("pair");
    await day("pair", "2027-03-02");
    await press("Escape");
    is("first press then Escape leaves both inputs", [await values("pair"), await log()], [["2027-03-18", "2027-03-24"], []]);
    await toggle("pair");
    await next("pair");
    await next("pair");
    await cancel("pair");
    await toggle("pair");
    is("opening again shows the old range and its month", [await chosen("pair"), await title("pair")], [["2027-03-18", "2027-03-24"], "March 2027"]);
    await day("pair", "2027-03-18");
    await day("pair", "2027-03-26");
    await ok("pair");
    is("a range that changes its end only writes the end only", await log(), ["input:to", "change:to"]);
  });

  await section("confirm: input mode", async () => {
    await start(form("german", "ok"));
    order = await segments();
    await log();
    await toggle("german");
    const button = () => evaluate(`${q("german", "[data-sm-date-mode]")}.getAttribute("aria-label")`);
    is("the toggle names the text mode", await button(), "Tippen");
    await day("german", "2027-03-22");
    await mode("german");
    is("input mode: the field has the focus and the draft", [await focused(), await fieldValues("german"), await button()], ["sm-date-picker__field-input", ["2027-03-22"], "Kalender"]);
    is("input mode: the grid, the month title and the month buttons are gone; the input title shows", await evaluate(`[${q("german", ".sm-date-picker__grid")}.checkVisibility(), ${q("german", ".sm-date-picker__title")}.checkVisibility(), ${q("german", "[data-sm-date-next]")}.checkVisibility({ visibilityProperty: true }), ${q("german", ".sm-date-picker__input-title")}.textContent, ${q("german", ".sm-date-picker__input-title")}.checkVisibility()]`), [false, false, false, "Datum eingeben", true]);
    is("the fields are not sent and fire nothing outside", [await data(), await log()], [["german=2027-03-20", "ok=2027-03-20"], []]);
    await type("german", "date", "2027-04-08");
    is("no error while the user types the first time", [await fieldValues("german"), await error("german"), await okOff("german"), await log()], [["2027-04-08"], ["", [], true], true, []]);
    await press("Enter");
    is("Enter on a date after max shows the error, and submits nothing", [await error("german"), await open("german"), await log()], [["Bis March 25, 2027", ["date"], true], true, []]);
    await mode("german");
    is("back to the calendar: the grid shows the month of the draft, and OK stays off", [await title("german"), await okOff("german"), await button()], ["April 2027", true, "Tippen"]);
    await mode("german");
    is("the toggle keeps the draft", await fieldValues("german"), ["2027-04-08"]);
    await fill("german", "date", "2027-03-11");
    is("the error goes when the date is right", [await error("german"), await okOff("german")], [["", [], true], false]);
    await evaluate(`${field("german", "date")}.focus(); true`);
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r", autoRepeat: true });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
    is("a repeated Enter, from a held key, confirms nothing", [await open("german"), await log()], [true, []]);
    await press("Enter");
    is("Enter in a valid field confirms, and submits no form", [await log(), await values("german"), await open("german")], [["input:german", "change:german"], ["2027-03-11"], false]);
    await toggle("german");
    is("a new opening starts with the days", [await button(), await evaluate(`${q("german", ".sm-date-picker__grid")}.checkVisibility()`)], ["Tippen", true]);
    await cancel("german");

    await toggle("ok");
    await mode("ok");
    await evaluate(`${field("ok", "date")}.focus(); true`);
    await fill("ok", "date", "2027-03-01");
    await leave("ok");
    is("a date before min, after the field is left", [(await error("ok"))[0], await okOff("ok")], ["Choose a date from March 5, 2027.", true]);
    await fill("ok", "date", "");
    is("an empty field", (await error("ok"))[0], "Enter a date");
    await evaluate(`${field("ok", "date")}.focus(); true`);
    await press("1");
    await leave("ok");
    is("a partly typed date", [await evaluate(`${field("ok", "date")}.validity.badInput`), (await error("ok"))[0]], [true, "Enter a complete date"]);
    await press("Escape");
    is("Escape in input mode cancels", [await open("ok"), await values("ok"), await log()], [false, ["2027-03-20"], []]);
    await toggle("ok");
    await mode("ok");
    is("the fields start from the value again", [await fieldValues("ok"), (await error("ok"))[0]], [["2027-03-20"], ""]);
    is("the form is valid and can be sent with a closed picker", await evaluate(`document.getElementById("form").checkValidity()`), true);
  });

  await section("confirm: range input", async () => {
    await start(form("pair"));
    await toggle("pair");
    await mode("pair");
    is("two fields, the first one focused", [await fieldValues("pair"), await evaluate(`document.activeElement.dataset.smDateField`)], [["2027-03-18", "2027-03-24"], "start"]);
    await fill("pair", "end", "2027-03-10");
    await evaluate(`${field("pair", "end")}.focus(); true`);
    await press("Enter");
    is("end before start", [await error("pair"), await okOff("pair")], [["Choose an end date on or after the start date.", ["end"], true], true]);
    await fill("pair", "end", "2027-05-04");
    is("an end two months later", [await error("pair"), await okOff("pair")], [["", [], true], false]);
    await mode("pair");
    is("the grid shows the month of the start, with the draft", [await title("pair"), await chosen("pair"), await log()], ["March 2027", ["2027-03-18"], []]);
    await ok("pair");
    is("OK writes the typed end", [await log(), await values("pair")], [["input:to", "change:to"], ["2027-03-18", "2027-05-04"]]);
  });

  await section("confirm: server and element changes", async () => {
    await start(form("open", "ok", "none"));
    const modal = () => evaluate(`${q("served", "dialog")}.matches(":modal")`);
    is("a server-open picker is modal with OK on", [await modal(), await okOff("served"), await chosen("served")], [true, false, ["2027-03-20"]]);
    await day("served", "2027-03-22");
    await evaluate(`(() => { const rows = ${q("served", ".sm-date-picker__grid tbody")}; const copy = ${JSON.stringify(cases.open)};
      const fresh = document.createElement("div"); fresh.innerHTML = copy; rows.innerHTML = fresh.querySelector("tbody").innerHTML; return true; })()`);
    is("rows that the server writes again keep the draft", await chosen("served"), ["2027-03-22"]);
    await evaluate(`(() => { const i = ${q("served", "input[name]")}; i.replaceWith(i.cloneNode()); return true; })()`);
    is("an input that the server writes again, same value, keeps the draft", [await chosen("served"), await modal()], [["2027-03-22"], true]);
    const rerender = (value) => evaluate(`(() => { const host = document.getElementById("served").parentElement;
      const fresh = document.createElement("div"); fresh.innerHTML = ${JSON.stringify(cases.open)}; const root = fresh.querySelector(".sm-date-picker");
      root.querySelector("input[name]").setAttribute("value", "${value}"); host.replaceChildren(root); return true; })()`);
    await rerender("2027-03-20");
    is("a whole picker that the server writes again keeps the draft", [await chosen("served"), await modal(), await okOff("served")], [["2027-03-22"], true, false]);
    await rerender("2027-04-09");
    is("with a new value the server wins", [await chosen("served"), await title("served")], [["2027-04-09"], "April 2027"]);
    await mode("served");
    await fill("served", "date", "2027-04-12");
    await evaluate(`document.body.append(document.getElementById("served").parentElement); true`);
    is("a moved element keeps the draft and the input mode, and is modal", [await fieldValues("served"), await modal(), await evaluate(`${q("served", ".sm-date-picker__grid")}.checkVisibility()`)], [["2027-04-12"], true, false]);
    await evaluate(`window.__gone = document.getElementById("served").parentElement; __gone.remove(); document.body.append(__gone); true`);
    is("a removed and added element keeps it too", await fieldValues("served"), ["2027-04-12"]);
    await cancel("served");
    is("then Cancel writes nothing", [await values("served"), await log()], [["2027-04-09"], []]);
    await toggle("ok");
    await day("ok", "2027-03-22");
    await evaluate(`${q("ok", "input[name]")}.setAttribute("max", "2027-03-21"); true`);
    await until("the new max", () => okOff("ok"), 2000).catch(() => {});
    is("a server that lowers max keeps the draft and turns OK off", [await chosen("ok"), await okOff("ok")], [["2027-03-22"], true]);
    await evaluate(`${q("ok", "input[name]")}.setAttribute("max", "2027-04-25"); true`);
    await evaluate(`${q("ok", "dialog")}.removeAttribute("open"); true`);
    await until("closed", async () => !(await open("ok")), 2000).catch(() => {});
    await toggle("ok");
    is("a dialog that the server closes drops the draft", await chosen("ok"), ["2027-03-20"]);
    await day("ok", "2027-03-22");
    await evaluate(`${q("ok", "dialog")}.close(); true`);
    await toggle("ok");
    is("a close by a script drops the draft", [await chosen("ok"), await values("ok")], [["2027-03-20"], ["2027-03-20"]]);
  });

  await section("confirm: late and throwing script", async () => {
    await load(form("open"), { script: false });
    await evaluate(`${q("served", "input[name]")}.value = "2027-03-15";
      HTMLDialogElement.prototype.__show = HTMLDialogElement.prototype.showModal;
      HTMLDialogElement.prototype.showModal = () => { throw new Error("no"); };
      (() => { ${js}\n;defineSurfaceElements(); })(); true`);
    await watch();
    is("a late script takes the value that the field has", await chosen("served"), ["2027-03-15"]);
    await day("served", "2027-03-16");
    await ok("served");
    is("showModal throws: OK still writes", [await values("served"), await log()], [["2027-03-16"], ["input:served", "change:served"]]);
    await evaluate(`HTMLDialogElement.prototype.showModal = HTMLDialogElement.prototype.__show; true`);
  });

  await section("confirm: without the script", async () => {
    await load(form("open", "ok"), { script: false });
    const shown = (selector) => evaluate(`${q("served", selector)}.checkVisibility()`);
    is("without the script: no OK, Cancel, mode toggle or fields; the days stay", [await shown("[data-sm-date-confirm]"), await shown("[data-sm-date-close]"), await shown("[data-sm-date-mode]"), await shown("[data-sm-date-field]"), await shown(".sm-date-picker__grid")], [false, false, false, false, true]);
    is("without the script the fields do not stop the form", await evaluate(`[document.getElementById("form").checkValidity(), [...new FormData(document.getElementById("form"))].length]`), [true, 2]);
  });

  const native = (id) => q(id, "input[name]");

  await section("confirm: inputs of another kind", async () => {
    // A customized built-in element has a longer prototype chain.
    await start(form("ok").replace('<input id="ok-input"', '<input is="x-date" id="ok-input"'));
    await evaluate(`customElements.define("x-date", class extends HTMLInputElement {}, { extends: "input" }); true`);
    is("control: the input is the customized one", await evaluate(`${native("ok")}.constructor !== HTMLInputElement && ${native("ok")} instanceof HTMLInputElement`), true);
    await toggle("ok");
    await day("ok", "2027-03-22");
    await ok("ok");
    is("a customized input: OK writes it and closes", [await log(), await values("ok"), await open("ok")], [["input:ok", "change:ok"], ["2027-03-22"], false]);
    await start(form("ok"));
    await evaluate(`(() => { const frame = document.body.appendChild(document.createElement("iframe")); const old = ${native("ok")};
      const made = frame.contentDocument.importNode(old, true); old.replaceWith(document.adoptNode(made)); frame.remove(); return true; })()`);
    is("control: the input is from another window", await evaluate(`${native("ok")} instanceof HTMLInputElement`), false);
    await toggle("ok");
    await day("ok", "2027-03-22");
    await ok("ok");
    is("an input of another window: OK writes it and closes", [await log(), await values("ok"), await open("ok")], [["input:ok", "change:ok"], ["2027-03-22"], false]);
  });

  await section("confirm: order, silent writes and long years", async () => {
    await start(form("pair", "ok"));
    await toggle("pair");
    await mode("pair");
    await fill("pair", "start", "2027-04-10");
    await leave("pair");
    is("a start after the end, when only the start was left", [await error("pair"), await okOff("pair")], [["Choose an end date on or after the start date.", ["end"], true], true]);
    await cancel("pair");
    await toggle("ok");
    const shows = async (iso) => {
      await until(iso, async () => (await chosen("ok"))[0] === iso, 1000).catch(() => {});
      return chosen("ok");
    };
    await evaluate(`Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(${native("ok")}, "2027-04-07"); true`);
    is("a write past the setter, with no event, shows at once", [await shows("2027-04-07"), await title("ok")], [["2027-04-07"], "April 2027"]);
    await evaluate(`${native("ok")}.stepUp(); true`);
    is("stepUp shows at once", await shows("2027-04-08"), ["2027-04-08"]);
    await cancel("ok");
    await toggle("ok");
    await mode("ok");
    await fill("ok", "date", "12000-05-05");
    await leave("ok");
    is("a year over 9999 is an error", [await okOff("ok"), (await error("ok"))[0]], [true, "Choose a date up to April 25, 2027."]);
    await evaluate(`${native("ok")}.max = ""; true`);
    await fill("ok", "date", "12000-05-05");
    await leave("ok");
    is("without max, the last year is 9999", [await okOff("ok"), (await error("ok"))[0], await evaluate(`${field("ok", "date")}.max`)], [true, "Choose a date up to December 31, 9999.", "9999-12-31"]);
    await mode("ok");
    is("the calendar still has its days", await evaluate(`${all("ok", ".sm-date-picker__day")}.length >= 28`), true);
    await evaluate(`${native("ok")}.value = "12000-01-01"; true`);
    await until("OK off", () => okOff("ok"), 1000).catch(() => {});
    is("a written year over 9999: OK is off and the days show", [await okOff("ok"), await evaluate(`${all("ok", ".sm-date-picker__day")}.length >= 28`)], [true, true]);
  });

  await section("date pickers on a narrow screen", async () => {
    /** Sideways overflow of the dialog; a day; its touch target; the rows. */
    const sizes = (id) =>
      evaluate(`(() => { const dialog = ${q(id, "dialog")}; const days = ${all(id, ".sm-date-picker__day")};
        const box = days[10].getBoundingClientRect(); const below = days[17].getBoundingClientRect();
        return { over: dialog.scrollWidth - dialog.clientWidth, width: box.width, height: box.height,
          target: Number.parseFloat(getComputedStyle(days[10], "::after").height) || 0, pitch: below.top - box.top }; })()`);
    for (const width of [390, 320]) {
      await send("Emulation.setDeviceMetricsOverride", { width, height: 800, deviceScaleFactor: 1, mobile: false });
      for (const name of ["plain", "sept"]) {
        await start(form(name));
        await toggle(name);
        const got = await sizes(name);
        is(`${width} px, ${name}: no sideways scroll`, got.over, 0);
        is(`${width} px, ${name}: the day is a circle, target and rows 40 px or more`, [Math.abs(got.width - got.height) < 0.5, Math.max(got.target, got.height) >= 40, got.pitch >= 39.5], [true, true, true]);
        is(`${width} px, ${name}: the day is 40 px, narrower at 320`, width === 390 ? Math.round(got.width) === 40 : got.width >= 32 && got.width < 40, true);
        await clickOn(`#${name} .sm-date-picker__title`);
        is(`${width} px, ${name}: the years do not scroll sideways`, await evaluate(`(() => { const d = ${q(name, "dialog")}; const y = ${q(name, ".sm-date-picker__years")}; return [d.scrollWidth - d.clientWidth, y.scrollWidth - y.clientWidth]; })()`), [0, 0]);
      }
    }
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
    await start(form("sept"));
    await toggle("sept");
    is("320 px with a coarse pointer: no sideways scroll", (await sizes("sept")).over, 0);
    await send("Emulation.setTouchEmulationEnabled", { enabled: false });
    /** The labels, the inputs and the toggle of a range on the page. */
    const rows = (stacked) =>
      evaluate(`(() => { const box = (e) => e.getBoundingClientRect(); const [a, b] = ${all("plainpair", "input[name]")}.map(box);
        const [c, d] = ${all("plainpair", ".sm-date-picker__label")}.map(box); const t = box(${q("plainpair", "[data-sm-date-toggle]")});
        const inside = [a, b, c, d, t].every((r) => r.left >= 0 && r.right <= innerWidth);
        const centred = Math.abs(t.top + t.height / 2 - (a.top + a.height / 2)) < 1;
        const edge = ${all("plainpair", "input[name]")}.every((e) => getComputedStyle(e).borderTopWidth === "1px" && getComputedStyle(e).borderTopLeftRadius === "4px");
        const labels = c.bottom <= a.top && Math.abs(c.left - a.left) < 1 && d.bottom <= b.top && Math.abs(d.left - b.left) < 1;
        const row = ${stacked} ? b.top >= a.bottom && Math.abs(a.left - b.left) < 1 && a.width > 200 : Math.abs(a.top - b.top) < 1 && b.left >= a.right;
        return [inside, centred, edge, labels, row, document.documentElement.scrollWidth <= innerWidth]; })()`);
    for (const width of [320, 1280]) {
      await send("Emulation.setDeviceMetricsOverride", { width, height: 800, deviceScaleFactor: 1, mobile: false });
      await start(form("plainpair"));
      is(`${width} px: outlined inputs under their labels, the toggle on the first row of inputs, ${width === 320 ? "stacked" : "side by side"}, all inside the window`, await rows(width === 320), [true, true, true, true, true, true]);
    }
    await send("Emulation.clearDeviceMetricsOverride");
  });

  await section("confirm: opened by the application, years and a narrow error", async () => {
    for (const [how, act] of [["showModal()", "d.showModal()"], ["the open attribute", `d.setAttribute("open", "")`]]) {
      await start(form("ok", "blank"));
      const byApp = (id) => evaluate(`(() => { const d = ${q(id, "dialog")}; ${act}; return true; })()`);
      await byApp("ok");
      is(`${how}: OK is on for the value, and its month shows`, [await okOff("ok"), await title("ok")], [false, "March 2027"]);
      await day("ok", "2027-03-22");
      is(`${how}: a day press marks the draft and writes nothing`, [await chosen("ok"), await values("ok"), await log()], [["2027-03-22"], ["2027-03-20"], []]);
      await mode("ok");
      is(`${how}: the input mode shows the draft`, await fieldValues("ok"), ["2027-03-22"]);
      await ok("ok");
      is(`${how}: OK writes and closes`, [await values("ok"), await log(), await evaluate(`${q("ok", "dialog")}.open`)], [["2027-03-22"], ["input:ok", "change:ok"], false]);
      // After an earlier opening that was canceled, and with no value.
      await toggle("blank");
      await cancel("blank");
      await byApp("blank");
      is(`${how}: an empty range, OK is off`, await okOff("blank"), true);
      await day("blank", "2026-12-29");
      await day("blank", "2026-12-30");
      is(`${how}: an empty range, two days turn OK on`, await okOff("blank"), false);
      await cancel("blank");
    }

    await start(form("ok"));
    await toggle("ok");
    await clickOn("#ok .sm-date-picker__title");
    const months = () => evaluate(`${q("ok", "[data-sm-date-next]")}.checkVisibility({ visibilityProperty: true })`);
    is("the years hide the month buttons (control)", await months(), false);
    await evaluate(`(() => { const i = ${q("ok", "input[name]")}; i.value = i.value; return true; })()`);
    is("a write of the same value keeps them hidden", await months(), false);
    await evaluate(`${q("ok", "input[name]")}.min = "2027-01-01"; new Promise((r) => setTimeout(() => r(true), 30))`);
    is("a new min keeps them hidden", await months(), false);
    await press("Escape");
    is("they come back with the days", await months(), true);

    for (const width of [320, 360]) {
      await send("Emulation.setDeviceMetricsOverride", { width, height: 800, deviceScaleFactor: 1, mobile: false });
      await start(form("pair"));
      await toggle("pair");
      await mode("pair");
      await fill("pair", "start", "2027-04-10");
      await evaluate(`${field("pair", "start")}.focus(); true`);
      const top = () => evaluate(`${q("pair", "[data-sm-date-close]")}.getBoundingClientRect().top`);
      const before = await top();
      await leave("pair");
      is(`${width} px: the longest error does not move Cancel`, [(await error("pair"))[0], (await top()) - before], ["Choose an end date on or after the start date.", 0]);
    }
    await send("Emulation.clearDeviceMetricsOverride");
  });

  await section("confirm: phone, low window, touch and right-to-left", async () => {
    await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 420, deviceScaleFactor: 1, mobile: false });
    // A scrollbar that takes width, as on Windows and Linux, on every machine.
    await start(`<style>body { min-height: 2000px; } ::-webkit-scrollbar { width: 15px; height: 15px; }</style>` + form("pair"));
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
    const touch = (type, x, y) => send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y }] });
    const tap = async (selector) => {
      await evaluate(`document.querySelector(${JSON.stringify(selector)}).scrollIntoView({ block: "nearest" }); true`);
      const [x, y] = await center(selector);
      await touch("touchStart", x, y);
      await touch("touchEnd");
    };
    await tap("#pair [data-sm-date-toggle]");
    await until("the dialog", () => open("pair"), 2000).catch(() => {});
    is("a tap opens (control of the touch input)", await open("pair"), true);
    is("390 px: the dialog does not scroll sideways", await evaluate(`(() => { const d = ${q("pair", "dialog")}; return d.scrollWidth - d.clientWidth; })()`), 0);
    is("390 px: the scrollbar of the dialog takes width (control)", await evaluate(`(() => { const d = ${q("pair", "dialog")}; return d.offsetWidth - d.clientWidth; })()`), 15);
    const reach = (selector) =>
      evaluate(`(() => { const e = ${q("pair", selector)}; e.scrollIntoView({ block: "nearest" }); const r = e.getBoundingClientRect();
        return r.top >= 0 && r.bottom <= innerHeight && r.left >= 0 && r.right <= innerWidth; })()`);
    is("a low window: header, days and footer are reached by scrolling the dialog", [await reach("[data-sm-date-mode]"), await reach("[data-sm-date-confirm]"), await evaluate("scrollY")], [true, true, 0]);
    await tap("#pair [data-sm-date-mode]");
    await until("the fields", () => evaluate(`${field("pair", "start")}.checkVisibility()`), 2000).catch(() => {});
    await fill("pair", "end", "2027-03-01");
    await evaluate(`${field("pair", "end")}.focus(); true`);
    await press("Enter");
    is("a low window in input mode: fields, error and footer are reached", [await reach('[data-sm-date-field="start"]'), await reach(".sm-date-picker__field-error"), await reach("[data-sm-date-close]"), await evaluate("scrollY")], [true, true, true, 0]);
    await tap("#pair [data-sm-date-close]");
    await until("closed", async () => !(await open("pair")), 2000).catch(() => {});
    is("a tap on Cancel closes and writes nothing", [await open("pair"), await log()], [false, []]);
    await send("Emulation.setTouchEmulationEnabled", { enabled: false });
    await send("Emulation.clearDeviceMetricsOverride");
    await start(form("ok"), { attrs: 'dir="rtl"' });
    await toggle("ok");
    is("right-to-left: the mode toggle is on the left, OK left of Cancel", await evaluate(`(() => { const x = (s) => ${q("ok", "[data-sm-date-mode]")}.closest("#ok").querySelector(s).getBoundingClientRect().x;
      return [x("[data-sm-date-mode]") < x(".sm-date-picker__title"), x("[data-sm-date-confirm]") < x("[data-sm-date-close]")]; })()`), [true, true]);
  });
};
