// The HTML date picker (issue 509): today, the month with no value and the year
// selection. Part of elements-js-probe.mjs. The clock and the time zone are
// set, so no case depends on the day of the machine.
import { readFileSync } from "node:fs";
import { sleep, until } from "./cdp.mjs";
import { confirmChecks } from "./date-picker-confirm.mjs";

const fixture = readFileSync(
  new URL("../../crates/surface-material-html/tests/fixtures/date_picker_509.html", import.meta.url),
  "utf8"
);
const cases = Object.fromEntries(
  [...fixture.matchAll(/<section data-case="([^"]+)">(.*?)<\/section>/g)].map((m) => [m[1], m[2]])
);

// 2027-01-01 01:30 at +14, 2026-12-30 23:30 at -12, 2026-12-31 in UTC.
const NOW = "2026-12-31T11:30:00Z";
const EAST = "Pacific/Kiritimati";
const WEST = "Etc/GMT+12";
const DAY = 86_400_000;

export const datePickerChecks = async ({ check, js, css, send, evaluate, press, mouse, center, clickAt, clickOn }) => {
  const is = (name, got, want) =>
    check(`509 date ${name}`, JSON.stringify(got) === JSON.stringify(want), `got ${JSON.stringify(got)}`);

  const load = async (body, { zone = EAST, script = true, attrs = "" } = {}) => {
    await send("Emulation.setTimezoneOverride", { timezoneId: "" });
    await send("Emulation.setTimezoneOverride", { timezoneId: zone });
    await send("Page.navigate", { url: "about:blank" });
    await until("an empty page", () => evaluate(`document.readyState === "complete" && !document.body?.firstChild`));
    const html = `<!doctype html><html lang="en" ${attrs}><head><style>${css}</style></head><body><button id="before">before</button>${body}</body></html>`;
    await evaluate(`document.open(); document.write(${JSON.stringify(html)}); document.close(); true`);
    if (!script) return;
    await evaluate(`(() => { const Real = Date; window.__now = Real.parse("${NOW}");
      window.Date = class extends Real { constructor(...a) { super(...(a.length ? a : [window.__now])); } static now() { return window.__now; } }; })();
      (() => { ${js}\n;defineSurfaceElements(); })(); true`);
  };
  const later = (ms) => evaluate(`window.__now += ${ms}; true`);

  const q = (id, inner) => `document.querySelector(${JSON.stringify(`#${id} ${inner}`)})`;
  const all = (id, inner) => `[...document.querySelectorAll(${JSON.stringify(`#${id} ${inner}`)})]`;
  const title = (id) => evaluate(`${q(id, ".sm-date-picker__month-label")}.textContent`);
  const marked = (id) => evaluate(`${all(id, '[aria-current="date"].sm-date-picker__day--today')}.map((e) => e.dataset.smDate)`);
  const stop = (id) => evaluate(`${all(id, '.sm-date-picker__day[tabindex="0"]')}.map((e) => e.dataset.smDate)`);
  /** The focus: the date of a day, the text of a year, else the class. */
  const focused = () =>
    evaluate(`(() => { const a = document.activeElement; if (!a) return null;
      return a.dataset.smDate || (a.matches(".sm-date-picker__year") ? a.textContent : a.className || a.id || a.tagName); })()`);
  const years = (id) => evaluate(`${all(id, ".sm-date-picker__year")}.map((e) => e.textContent)`);
  const open = (id) => evaluate(`document.getElementById("${id}").classList.contains("sm-date-picker--open")`);
  const expanded = (id) => evaluate(`${q(id, ".sm-date-picker__title")}.getAttribute("aria-expanded")`);
  const toggle = (id) => clickOn(`#${id} [data-sm-date-toggle]`);
  const titleClick = (id) => clickOn(`#${id} .sm-date-picker__title`);
  const keys = async (list) => {
    const seen = [];
    for (const key of list) {
      await press(key);
      seen.push(await focused());
    }
    return seen;
  };

  const section = async (name, run) => {
    const started = Date.now();
    try {
      await run();
    } catch (error) {
      check(`509 date ${name}: the block ran to its end`, false, String(error.message).slice(0, 200));
    }
    if (process.env.PROBE_TIMES) console.log(`date ${name}: ${Date.now() - started} ms`);
  };

  // Today and the month are the browser's, at +14 and at -12.
  await section("today", async () => {
    await load(cases.follow);
    is("+14: the browser's date replaces the server's", [await marked("follow"), await title("follow")], [["2027-01-01"], "January 2027"]);
    is("+14: today is the one tab stop", await stop("follow"), ["2027-01-01"]);
    await toggle("follow");
    is("opening focuses today", await focused(), "2027-01-01");
    await press("Escape");
    await later(DAY);
    await toggle("follow");
    is("open past midnight: the next opening marks the new day", [await marked("follow"), await focused()], [["2027-01-02"], "2027-01-02"]);
    await press("Escape");
    await later(40 * DAY);
    await toggle("follow");
    is("a new month: a picker that follows today moves", [await title("follow"), await focused()], ["February 2027", "2027-02-11"]);
    await clickOn("#follow [data-sm-date-next]");
    await press("Escape");
    await toggle("follow");
    is("a month that the user chose stays", await title("follow"), "March 2027");
    await load(cases.follow, { zone: WEST });
    is("-12: today and its month", [await marked("follow"), await title("follow")], [["2026-12-30"], "December 2026"]);
  });

  // A value keeps its month; the selected day comes first.
  await section("value and bounds", async () => {
    await load(cases.value + cases.bounded + cases.empty + cases.past);
    is("a value keeps its month", await title("value"), "March 2027");
    await toggle("value");
    is("opening focuses the selected day", await focused(), "2027-03-20");
    await clickOn("#value [data-sm-date-prev]");
    await clickOn("#value [data-sm-date-prev]");
    is("today is marked after a month change, and is the stop", [await marked("value"), await stop("value")], [["2027-01-01"], ["2027-01-01"]]);
    await press("Escape");
    await toggle("bounded");
    is("a disabled today is marked; the first enabled day is focused", [await marked("bounded"), await focused()], [["2027-01-01"], "2027-01-10"]);
    await press("Escape");
    await toggle("empty");
    is("today before min: the month of min, and its first enabled day", [await title("empty"), await focused()], ["June 2030", "2030-06-01"]);
    await clickOn("#empty [data-sm-date-prev]");
    await clickOn("#empty .sm-date-picker__title");
    await press("Escape");
    await press("Escape");
    await toggle("empty");
    is("a month that the user chose stays, also with no enabled day", [await title("empty"), await evaluate(`document.getElementById("empty-panel").contains(document.activeElement) && document.activeElement !== document.getElementById("empty-panel")`)], ["May 2030", true]);
    await titleClick("empty");
    is("min far away: one year, focused", [await years("empty"), await focused()], [["2030"], "2030"]);
    await press("Enter");
    is("the year pick moves the month inside the bounds", [await title("empty"), await focused()], ["June 2030", "2030-06-01"]);
    await press("Escape");
    await toggle("past");
    is("today after max: the month of max, and its first day", [await title("past"), await focused()], ["March 2020", "2020-03-01"]);
    await press("Escape");
    await later(60 * DAY);
    await toggle("bounded");
    is("a new day past max: the month of max stays", [await title("bounded"), await focused()], ["January 2027", "2027-01-10"]);
    await load(cases.bounded, { zone: WEST });
    is("a browser's today before min: the month of min", await title("bounded"), "January 2027");
  });

  // The year grid.
  await section("years", async () => {
    await load(`<style>body { min-height: 3000px; padding-top: 40px; }</style>` + cases.follow + cases.value);
    await toggle("follow");
    const box = (id, what) => evaluate(`(() => { const s = ${q(id, ".sm-date-picker__surface")}.getBoundingClientRect(); return ${what}; })()`);
    const size = await box("follow", "[s.width, s.height]");
    await titleClick("follow");
    is("the title says that the years are open", await expanded("follow"), "true");
    is("the year grid is named for what it holds", await evaluate(`(() => { const g = ${q("follow", ".sm-date-picker__year-grid")}; return [g.getAttribute("aria-label"), g.hasAttribute("aria-labelledby")]; })()`), ["year", false]);
    const list = await years("follow");
    is("years without min and max: 1900 to 2100", [list.length, list[0], list.at(-1)], [201, "1900", "2100"]);
    is("the shown year has the focus and is selected", await evaluate(`[document.activeElement.textContent, document.activeElement.closest("[role=gridcell]")?.getAttribute("aria-selected")]`), ["2027", "true"]);
    is("one tab stop in the years", await evaluate(`${all("follow", '.sm-date-picker__year[tabindex="0"]')}.length`), 1);
    is("three years in a row", await evaluate(`${all("follow", ".sm-date-picker__years tr")}[0].children.length`), 3);
    is("the focused year is in view, and no page or dialog scrolled", await evaluate(`(() => { const b = ${q("follow", ".sm-date-picker__years")}.getBoundingClientRect(); const r = document.activeElement.getBoundingClientRect();
      return [r.top >= b.top - 1 && r.bottom <= b.bottom + 1, window.scrollY, ${q("follow", "dialog")}.scrollTop]; })()`), [true, 0, 0]);
    is("the panel keeps its size", await box("follow", "[s.width, s.height]"), size);
    is("the days and the month buttons are not shown", await evaluate(`[getComputedStyle(${q("follow", ".sm-date-picker__grid")}).visibility, ${q("follow", "[data-sm-date-next]")}.checkVisibility({ visibilityProperty: true })]`), ["hidden", false]);
    is("arrows move by 1 and 3", await keys(["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"]), ["2028", "2031", "2030", "2027"]);
    is("Home, End and the ends", await keys(["Home", "ArrowUp", "ArrowLeft", "End", "ArrowDown", "ArrowRight"]), ["1900", "1900", "1900", "2100", "2100", "2100"]);
    is("PageDown and PageUp move the focus by five rows", await keys(["Home", "PageDown", "PageDown", "PageUp"]), ["1900", "1915", "1930", "1915"]);
    is("the year that a page reaches is in view", await evaluate(`(() => { const b = ${q("follow", ".sm-date-picker__years")}.getBoundingClientRect(); const r = document.activeElement.getBoundingClientRect(); return r.top >= b.top - 1 && r.bottom <= b.bottom + 1; })()`), true);
    is("PageUp and PageDown stop at the ends", await keys(["PageUp", "PageUp", "End", "PageDown", "ArrowLeft", "PageDown", "PageUp"]), ["1900", "1900", "2100", "2100", "2099", "2100", "2085"]);
    is("the pages scroll the years only", await evaluate(`[window.scrollY, ${q("follow", "dialog")}.scrollTop, ${all("follow", '.sm-date-picker__year[tabindex="0"]')}.map((e) => e.textContent)]`), [0, 0, ["2085"]]);
    await press("End");
    await press("Enter");
    is("Enter picks and returns to the days", [await title("follow"), await focused(), await expanded("follow"), (await years("follow")).length], ["January 2100", "2100-01-01", "false", 0]);
    await titleClick("follow");
    await press("Escape");
    is("Escape goes back to the days first", [await open("follow"), await expanded("follow"), await focused(), await title("follow")], [true, "false", "sm-date-picker__title", "January 2100"]);
    await press("Escape");
    is("a second Escape closes the picker", [await open("follow"), await focused()], [false, "sm-date-picker__toggle"]);
    await toggle("follow");
    await press("Tab");
    await titleClick("follow");
    await titleClick("follow");
    is("the title closes the years too", [await expanded("follow"), (await years("follow")).length], ["false", 0]);
    await titleClick("follow");
    await press("Tab");
    is("Tab leaves the years at once", await focused(), "sm-date-picker__action-btn");
    await clickOn("#follow [data-sm-date-close]");
    await toggle("follow");
    is("a new opening shows the days", [await expanded("follow"), (await years("follow")).length], ["false", 0]);
    await titleClick("follow");
    is("the other picker has no years", [(await years("value")).length, await expanded("value")], [0, "false"]);
  });

  // Right-to-left mirrors the arrows.
  await section("right-to-left", async () => {
    await load(cases.follow, { attrs: 'dir="rtl"' });
    await toggle("follow");
    await titleClick("follow");
    is("right-to-left: the arrows follow the page", await keys(["ArrowRight", "ArrowLeft", "ArrowDown"]), ["2026", "2027", "2030"]);
  });

  // The years of min to max, and the month inside them.
  await section("min to max", async () => {
    await load(cases["one-year"] + cases.range);
    await toggle("oneyear");
    await titleClick("oneyear");
    is("one year only", [await years("oneyear"), ...(await keys(["ArrowRight", "ArrowDown", "End", "Home"]))], [["2027"], "2027", "2027", "2027", "2027"]);
    await press("Enter");
    is("the only year keeps the month and the day", [await title("oneyear"), await focused()], ["May 2027", "2027-05-05"]);
    await press("Escape");
    await toggle("range");
    await titleClick("range");
    is("the years of min to max", await years("range"), ["2026", "2027"]);
    await keys(["ArrowRight", "Enter"]);
    is("December of the last year is after max: the month of max", await title("range"), "January 2027");
    await titleClick("range");
    await keys(["ArrowLeft", "Enter"]);
    is("January of the first year is before min: the month of min", await title("range"), "December 2026");
    // One bound outside 1900 to 2100: a hundred years from it.
    for (const [name, value, ends] of [["min", "2150-01-01", ["2150", "2250"]], ["max", "1850-12-31", ["1750", "1850"]]]) {
      await evaluate(`(() => { for (const i of ${all("range", "input")}) { i.min = ""; i.max = ""; i.${name} = "${value}"; } return true; })()`);
      await titleClick("range");
      const list = await years("range");
      is(`only a ${name} far away: its years`, [list[0], list.at(-1)], ends);
      await press("Escape");
    }
  });

  // A docked picker, 29 February, the mouse and touch.
  await section("docked", async () => {
    await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 700, deviceScaleFactor: 1, mobile: false });
    await load(`<style>body { min-height: 2000px; }</style>` + cases.leap);
    await toggle("leap");
    await titleClick("leap");
    await keys(["ArrowLeft", "Enter"]);
    is("29 February is 28 in another year", [await title("leap"), await focused(), await open("leap")], ["February 2023", "2023-02-28", true]);
    await titleClick("leap");
    const yearAt = (id, year) => evaluate(`(() => { const r = ${all(id, ".sm-date-picker__year")}.find((e) => e.textContent === "${year}").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    await clickAt(...(await yearAt("leap", 2024)));
    is("a mouse press picks a year and the docked picker stays open", [await title("leap"), await open("leap")], ["February 2024", true]);
    await titleClick("leap");
    is("the docked years stay inside the window", await evaluate(`(() => { const r = ${q("leap", ".sm-date-picker__surface")}.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight; })()`), true);
    await press("Escape");
    is("Escape on the docked years keeps the picker", [await open("leap"), (await years("leap")).length], [true, 0]);
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
    const touch = (type, x, y) => send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y }] });
    const tap = async (at) => {
      await touch("touchStart", ...at);
      await touch("touchEnd");
    };
    await tap(await center("#leap .sm-date-picker__title"));
    await until("the years", async () => (await years("leap")).length > 0, 2000).catch(() => {});
    is("a tap opens the years", await expanded("leap"), "true");
    const top = () => evaluate(`${q("leap", ".sm-date-picker__years")}?.scrollTop ?? -1`);
    const chosen = await title("leap");
    const before = await top();
    const at = await center("#leap .sm-date-picker__years");
    const page = await evaluate("scrollY");
    await touch("touchStart", at[0], at[1] + 60);
    for (let dy = 40; dy >= -60; dy -= 20) await touch("touchMove", at[0], at[1] + dy);
    await touch("touchEnd");
    await until("the years to scroll", async () => (await top()) !== before, 2000).catch(() => {});
    is("a finger scrolls the years, not the page (control of the touch input)", [(await top()) > before, await evaluate("scrollY")], [true, page]);
    is("the drag picks nothing", [await title("leap"), await expanded("leap"), await open("leap")], [chosen, "true", true]);
    // The fling of that drag ends before the next tap.
    let last = -1;
    await until("the scroll to end", async () => {
      const now = await top();
      const still = now === last;
      last = now;
      await sleep(60);
      return still;
    }, 2000).catch(() => {});
    await tap(await evaluate(`(() => { const b = ${q("leap", ".sm-date-picker__years")}.getBoundingClientRect(); const e = ${all("leap", ".sm-date-picker__year")}.find((y) => { const r = y.getBoundingClientRect(); return r.top >= b.top + 4 && r.bottom <= b.bottom - 4; }); const r = e.getBoundingClientRect(); window.__tapped = e.textContent; return [r.x + r.width / 2, r.y + r.height / 2]; })()`));
    await until("the days", async () => (await years("leap")).length === 0, 2000).catch(() => {});
    is("a tap picks a year", [await title("leap"), await open("leap")], [await evaluate(`"February " + window.__tapped`), true]);
    is("the page did not move", await evaluate("scrollY"), page);
    await send("Emulation.setTouchEmulationEnabled", { enabled: false });
    await clickOn("#before");
    is("a press outside closes the docked picker", await open("leap"), false);
    await send("Emulation.clearDeviceMetricsOverride");
  });

  // A server-open picker, a re-render and a move.
  await section("server", async () => {
    await load(cases.open);
    is("a server-open picker is modal on the browser's today", [await evaluate(`${q("open", "dialog")}.matches(":modal")`), await title("open"), await focused()], [true, "January 2027", "2027-01-01"]);
    await evaluate(`(() => { const host = document.getElementById("open").parentElement; host.innerHTML = ${JSON.stringify(cases.open)}.replace(/^<surface-date-picker[^>]*>|<\\/surface-date-picker>$/g, ""); return true; })()`);
    await until("the new grid", async () => (await title("open")) === "January 2027", 2000).catch(() => {});
    is("a re-render while open: modal, today and its month again", [await evaluate(`${q("open", "dialog")}.matches(":modal")`), await title("open"), await marked("open")], [true, "January 2027", ["2027-01-01"]]);
    await titleClick("open");
    is("the new title opens the years", [await expanded("open"), (await years("open")).length], ["true", 201]);
    await evaluate(`document.body.append(document.getElementById("open").parentElement); true`);
    is("a moved element shows the days", [await expanded("open"), (await years("open")).length, await evaluate(`${q("open", "[data-sm-date-next]")}.checkVisibility()`)], ["false", 0, true]);
    await titleClick("open");
    is("a moved element listens once", (await years("open")).length, 201);
    await press("Escape");
    await evaluate(`(() => { const body = ${q("open", ".sm-date-picker__grid tbody")}; for (const day of body.querySelectorAll(".sm-date-picker__day")) { day.classList.remove("sm-date-picker__day--today"); day.removeAttribute("aria-current"); } body.append(body.lastElementChild); return true; })()`);
    is("rows that the server writes again get the mark", await marked("open"), ["2027-01-01"]);
  });

  // The language of the page.
  await section("language", async () => {
    await load(`<div lang="fr">${cases.follow}</div>`);
    await toggle("follow");
    await titleClick("follow");
    await press("Enter");
    is("lang=fr: the title button says the month", await evaluate(`${q("follow", ".sm-date-picker__title")}.textContent.toLowerCase()`), "janvier 2027");
    await titleClick("follow");
    is("lang=fr: the year grid is named in French", await evaluate(`${q("follow", ".sm-date-picker__year-grid")}.getAttribute("aria-label")`), "année");
    await press("Escape");
    await evaluate(`Intl.DisplayNames = undefined; true`);
    await titleClick("follow");
    is("without Intl.DisplayNames the month title names the grid", await evaluate(`${q("follow", ".sm-date-picker__year-grid")}.getAttribute("aria-labelledby") === ${q("follow", ".sm-date-picker__title")}.id`), true);
  });

  // Without the script.
  await section("without the script", async () => {
    await load(cases.follow + cases.open, { script: false });
    is("without the script: no arrow on the title", await evaluate(`getComputedStyle(${q("open", ".sm-date-picker__title-icon")}).display`), "none");
    is("without the script: no calendar toggle", await evaluate(`getComputedStyle(${q("follow", "[data-sm-date-toggle]")}).display`), "none");
    is("without the script: an open calendar shows the server's mark", await evaluate(`[${q("open", ".sm-date-picker__grid")}.checkVisibility(), ${q("open", '[aria-current="date"]')}.dataset.smDate, ${q("open", ".sm-date-picker__month-label")}.textContent]`), [true, "2026-03-10", "March 2026"]);
  });

  // Issue 509, item 10: OK, Cancel and the input mode.
  await confirmChecks({ is, load, section, js, send, evaluate, press, center, clickAt, clickOn, q, all, title, focused, open, keys });

  await send("Emulation.setTouchEmulationEnabled", { enabled: false });
  await send("Emulation.clearDeviceMetricsOverride");
  await send("Emulation.setTimezoneOverride", { timezoneId: "" });
};
