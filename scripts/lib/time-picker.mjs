// The HTML time picker (issue 547): the fields, the hidden native input and the
// page without the script. Part of elements-js-probe.mjs.
import { readFileSync } from "node:fs";
import { sleep, until } from "./cdp.mjs";

const fixture = readFileSync(
  new URL("../../crates/surface-material-html/tests/fixtures/time_picker_547.html", import.meta.url),
  "utf8"
);
const cases = Object.fromEntries(
  [...fixture.matchAll(/<section data-case="([^"]+)">(.*?)<\/section>/g)].map((m) => [m[1], m[2]])
);

export const timePickerChecks = async ({ check, js, css, send, evaluate, press, clickOn }) => {
  const is = (name, got, want) =>
    check(`547 time ${name}`, JSON.stringify(got) === JSON.stringify(want), `got ${JSON.stringify(got)}`);
  const by = (id) => `document.getElementById(${JSON.stringify(id)})`;
  const load = async (names, { script = true, before = "", after = "", attrs = "" } = {}) => {
    await send("Page.navigate", { url: "about:blank" });
    await until("an empty page", () => evaluate(`document.readyState === "complete" && !document.body?.firstChild`));
    const html = `<!doctype html><html lang="en" ${attrs}><head><style>${css}</style></head><body>
      <form id="form" action="about:blank">${before}${names.map((n) => cases[n]).join("")}${after}<button id="send">Send</button></form></body></html>`;
    await evaluate(`document.open(); document.write(${JSON.stringify(html)}); document.close();
      window.__log = [];
      for (const type of ["input", "change", "submit"]) document.addEventListener(type, (e) => {
        if (type === "submit") e.preventDefault();
        if (type === "submit" || e.target.name) window.__log.push(type + ":" + (e.target.name || "form"));
      }); true`);
    if (script) await evaluate(`(() => { ${js}\n;defineSurfaceElements(); })(); true`);
  };
  const log = () => evaluate("window.__log.splice(0)");
  const focused = () => evaluate(`(document.activeElement.dataset.smTimePeriod || document.activeElement.id || document.activeElement.tagName)`);
  const focus = (id) => evaluate(`${by(id)}.focus(); ${by(id)}.select?.(); true`);
  /** Hour, minute and form value. */
  const time = (id) => evaluate(`[${by(`${id}-hour`)}.value, ${by(`${id}-minute`)}.value, ${by(`${id}-native`)}.value]`);
  const period = (id) => evaluate(`document.querySelector('#${id} [aria-pressed="true"]').dataset.smTimePeriod`);
  const after = async (keys) => {
    for (const key of keys) await press(key);
  };
  const section = async (name, run) => {
    try {
      await run();
    } catch (error) {
      check(`547 time ${name}: the block ran to its end`, false, String(error.message).slice(0, 200));
    }
  };

  await section("keys", async () => {
    await load(["day", "half"]);
    await focus("day-hour");
    await press("End");
    is("End in the hour: 23", [await time("day"), await log()], [["23", "30", "23:30"], ["change:day"]]);
    await press("End");
    is("End again changes nothing and fires nothing", await log(), []);
    await press("Home");
    is("Home in the hour: 00", (await time("day"))[2], "00:30");
    await press("ArrowRight");
    await press("End");
    is("End in the minute: 59", [await focused(), (await time("day"))[2]], ["day-minute", "00:59"]);
    await press("Home");
    is("Home in the minute: 00", (await time("day"))[2], "00:00");
    await press("ArrowRight");
    is("24 hours: ArrowRight in the minute stays", await focused(), "day-minute");
    await log();

    await focus("half-hour");
    await press("Home");
    is("12 hours, Home: 1 AM", await time("half"), ["01", "30", "01:30"]);
    await press("End");
    is("12 hours, End: 12, still AM", [await time("half"), await period("half")], [["12", "30", "00:30"], "am"]);
    await after(["ArrowRight", "ArrowRight"]);
    is("ArrowRight goes from minute to the chosen period", await focused(), "am");
    await log();
    await press("ArrowDown");
    is("ArrowDown on AM: PM has the focus and the time", [await focused(), await period("half"), (await time("half"))[2], await log()], ["pm", "pm", "12:30", ["change:half"]]);
    is("the period is one Tab stop", await evaluate(`[...document.querySelectorAll("#half [data-sm-time-period]")].map((e) => e.tabIndex)`), [-1, 0]);
    await press("ArrowUp");
    is("ArrowUp on PM: AM", [await focused(), (await time("half"))[2]], ["am", "00:30"]);
    await press("ArrowLeft");
    is("ArrowLeft on the period goes to the minute", await focused(), "half-minute");
    await focus("day-hour");
    const order = [];
    for (let i = 0; i < 5; i += 1) {
      await press("Tab");
      order.push(await focused());
    }
    is("Tab: no stop on the native inputs", order, ["day-minute", "half-hour", "half-minute", "am", "send"]);
  });

  await section("typing", async () => {
    await load(["day"]);
    await focus("day-hour");
    await after(["0", "8", "1", "5"]);
    is("four digits in a row: hour, then minute", await time("day"), ["08", "15", "08:15"]);
  });

  await section("no value", async () => {
    await load(["empty", "need"]);
    is("no value: the fields are empty", await time("empty"), ["", "", ""]);
    is("no value: no aria-valuenow", await evaluate(`${by("empty-hour")}.hasAttribute("aria-valuenow")`), false);
    await focus("empty-hour");
    await press("7");
    is("the first digit is in the form at once, no change yet", [(await time("empty"))[2], await log()], ["07:00", []]);
    await press("Tab");
    is("leaving the hour: 07:00, one change", [await time("empty"), await log()], [["07", "00", "07:00"], ["change:empty"]]);
    await evaluate(`${by("empty-hour")}.focus(); ${by("empty-hour")}.value = ""; ${by("empty-hour")}.dispatchEvent(new Event("input", { bubbles: true })); true`);
    await press("Tab");
    is("an emptied hour clears the time, one change", [await time("empty"), await log()], [["", "", ""], ["change:empty"]]);
    await focus("empty-minute");
    await after(["4", "5"]);
    is("a minute first waits for the hour", [await time("empty"), await log()], [["", "45", ""], []]);
    await focus("empty-hour");
    await after(["0", "8"]);
    is("then the hour completes it", [await time("empty"), await log()], [["08", "45", "08:45"], ["change:empty"]]);
    await evaluate(`${by("empty-minute")}.focus(); ${by("empty-minute")}.value = ""; ${by("empty-minute")}.dispatchEvent(new Event("input", { bubbles: true })); true`);
    await focus("send");
    is("an emptied minute gets its value back", [await time("empty"), await log()], [["08", "45", "08:45"], []]);
    await evaluate(`${by("empty-native")}.value = ""; true`);
    await focus("empty-minute");
    await after(["4", "5"]);
    await focus("send");
    is("a minute with no hour goes when the picker is left", [await time("empty"), await log()], [["", "", ""], []]);
    await focus("empty-hour");
    await press("ArrowUp");
    is("ArrowUp from nothing: the lowest", (await time("empty"))[2], "00:00");
    await evaluate(`${by("empty-native")}.value = ""; true`);
    await press("ArrowDown");
    is("ArrowDown from nothing: the highest", (await time("empty"))[2], "23:00");
    await log();

    await clickOn('#need [data-sm-time-period="pm"]');
    is("PM with no time: only the period", [await period("need"), (await time("need"))[2], await log()], ["pm", "", []]);
    await focus("need-hour");
    await after(["0", "8"]);
    is("the hour takes the chosen period", (await time("need"))[2], "20:00");
  });

  await section("native input", async () => {
    await load(["need", "day"]);
    const native = await evaluate(`(() => { const n = ${by("need-native")}; const r = n.getBoundingClientRect(); const c = getComputedStyle(n);
      return [r.width <= 1 && r.height <= 1, c.display !== "none" && c.visibility === "visible" && !n.hidden, n.tabIndex, n.getAttribute("aria-hidden")]; })()`);
    is("hidden to the eye only, no Tab stop, not for a screen reader", native, [true, true, -1, "true"]);
    is("the form sends it", await evaluate(`[...new FormData(${by("form")})].map(String)`), ["need,", "day,09:30"]);
    const error = () => evaluate(`(() => { const h = ${by("need-hour")}; const p = document.querySelector("#need .sm-time-picker__support");
      return [p.textContent, h.getAttribute("aria-invalid"), h.getAttribute("aria-describedby") === p.id, ${by("need")}.classList.contains("sm-time-picker--error")]; })()`);
    const message = await evaluate(`${by("need-native")}.validationMessage`);
    for (const how of ["a click on Send", "Enter in a field"]) {
      if (how === "a click on Send") await clickOn("#send");
      else {
        await focus("day-minute");
        await press("Enter");
      }
      await sleep(30);
      is(`${how}: the hour has the focus and the message, nothing is sent`, [await focused(), await error(), await log()], ["need-hour", [message, "true", true, true], []]);
    }
    await after(["0", "8"]);
    is("a valid time takes the message away, the supporting text is back", await error(), ["Opening time", null, true, false]);
    await log();
    await clickOn("#send");
    is("then the form is sent", await log(), ["submit:form"]);

    // Another invalid control comes first, then last.
    for (const [place, options, want] of [
      ["before", { before: `<input id="other" required>` }, "other"],
      ["after", { after: `<input id="other" required>` }, "need-hour"],
    ]) {
      await load(["need"], options);
      await clickOn("#send");
      await sleep(30);
      is(`an invalid control ${place} the picker: the first one has the focus`, await focused(), want);
    }
    await load(["day"]);
    await clickOn(".sm-time-picker__label");
    is("a press on the label goes to the hour", await focused(), "day-hour");
    await evaluate(`document.activeElement.blur(); ${by("day-native")}.focus(); true`);
    is("focus() on the native input goes to the hour", await focused(), "day-hour");
    is("no message element was made for a valid picker", await evaluate(`document.querySelector("#day .sm-time-picker__support")`), null);
  });

  await section("application", async () => {
    await load(["day", "half"]);
    await evaluate(`${by("half-native")}.value = "15:05"; true`);
    is("a written value shows, no event", [await time("half"), await period("half"), await log()], [["03", "05", "15:05"], "pm", []]);
    await evaluate(`${by("half-native")}.stepUp(2); true`);
    is("stepUp shows", (await time("half")).slice(0, 2), ["03", "07"]);
    await evaluate(`${by("form")}.reset(); true`);
    await sleep(30);
    is("a form reset shows the first time, no event", [await time("half"), await period("half"), await log()], [["09", "30", "09:30"], "am", []]);
    await evaluate(`${by("day-native")}.setAttribute("value", "11:11"); true`);
    is("a new value attribute shows", await time("day"), ["11", "11", "11:11"]);
    await evaluate(`${by("half-native")}.disabled = true; true`);
    is("disabled is copied", await evaluate(`[...document.querySelectorAll("#half :is(.sm-time-picker__segment, [data-sm-time-period])")].map((e) => e.disabled)`), [true, true, true, true]);
    await evaluate(`${by("half-native")}.disabled = false; true`);
    is("enabled again", await evaluate(`[...document.querySelectorAll("#half :is(.sm-time-picker__segment, [data-sm-time-period])")].map((e) => e.disabled)`), [false, false, false, false]);

    // The user typed in the native input before a late script.
    await load(["day"], { script: false });
    await evaluate(`${by("day-native")}.value = "13:14"; true`);
    await evaluate(`(() => { ${js}\n;defineSurfaceElements(); })(); true`);
    is("a late script keeps the time in the native input", await time("day"), ["13", "14", "13:14"]);
  });

  await section("disabled look", async () => {
    await load(["off", "half"]);
    // on-surface at 38 %, as the other disabled fields; the chosen period has no fill of its own.
    const look = (id) => evaluate(`(() => { const probe = document.createElement("i"); document.body.append(probe);
      const of = (color) => { probe.style.color = color; return getComputedStyle(probe).color; };
      const faded = of("color-mix(in srgb, var(--md-sys-color-on-surface) 38%, transparent)");
      const all = [...document.querySelectorAll("#${id} :is(.sm-time-picker__segment, .sm-time-picker__colon, .sm-time-picker__unit, .sm-time-picker__label, .sm-time-picker__period-btn)")];
      const got = all.map((e) => getComputedStyle(e).color === faded);
      const chosen = getComputedStyle(document.querySelector("#${id} [aria-pressed=true]"));
      const fill = chosen.backgroundColor === of("var(--md-sys-color-tertiary-container)"); probe.remove();
      return [got.length, got.every(Boolean), got.some(Boolean), fill, chosen.cursor]; })()`);
    is("disabled: each text is faded", await look("off"), [8, true, true, false, "default"]);
    is("enabled: none is (control)", await look("half"), [8, false, false, true, "pointer"]);
    await evaluate(`${by("half-native")}.disabled = true; true`);
    is("disabled by the application: the same look", await look("half"), [8, true, true, false, "default"]);
    await send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
    is("disabled, forced colors: GrayText", await evaluate(`(() => { const probe = document.createElement("i"); document.body.append(probe); probe.style.color = "GrayText"; const gray = getComputedStyle(probe).color; probe.remove();
      return [...document.querySelectorAll("#off :is(.sm-time-picker__segment, .sm-time-picker__period-btn)")].map((e) => getComputedStyle(e).color === gray); })()`), [true, true, true, true]);
    await send("Emulation.setEmulatedMedia", { features: [] });
  });

  await section("review: typing", async () => {
    const type = (id, text) => evaluate(`(() => { const f = ${by(id)}; f.focus(); f.value = ${JSON.stringify(text)}; f.dispatchEvent(new InputEvent("input", { bubbles: true })); return true; })()`);
    await load(["day"]);
    await clickOn("#day-hour");
    await after(["1", "1"]);
    is("a click on a filled hour, then two digits", await time("day"), ["11", "30", "11:30"]);
    await clickOn("#day-minute");
    await after(["4", "5"]);
    is("a click on a filled minute, then two digits", await time("day"), ["11", "45", "11:45"]);
    await log();
    for (const [what, text, want, events] of [
      ["a letter", "x", ["11", "45", "11:45"], []],
      ["full-width digits", "\uff10\uff19", ["09", "45", "09:45"], ["change:day"]],
    ]) {
      await type("day-hour", text);
      await focus("send");
      is(`${what} in the hour`, [await time("day"), await log()], [want, events]);
    }
    await type("day-hour", "");
    await press("ArrowUp");
    is("ArrowUp in an emptied hour: the lowest", (await time("day"))[2], "00:45");
    await type("day-minute", "");
    await press("ArrowDown");
    is("ArrowDown in an emptied minute: the highest", (await time("day"))[2], "00:59");

    // The application writes between two digits, as a framework does at a render.
    await load(["day", "empty"]);
    for (const [id, old] of [["day", "09:30"], ["empty", ""]]) {
      await focus(`${id}-hour`);
      await press("0");
      await evaluate(`${by(`${id}-native`)}.value = "${old}"; true`);
      await press("7");
      is(`${id}: a write of the old value between two digits keeps them`, [(await time(id))[2], await log()], [old ? "07:30" : "07:00", [`change:${id}`]]);
    }
    await focus("day-hour");
    await press("1");
    await evaluate(`${by("day-native")}.value = "15:55"; true`);
    await focus("send");
    is("a new value between: the digit stays, the other field follows", (await time("day"))[2], "01:55");

    await load(["empty"]);
    await focus("empty-minute");
    await after(["4", "5", "Enter"]);
    is("Enter with a minute only: the field does not keep what is not sent", [await time("empty"), await log()], [["", "", ""], ["submit:form"]]);
    await load(["day"]);
    await evaluate(`${by("day-native")}.value = "09:30:15"; true`);
    await focus("day-hour");
    await press("Tab");
    await press("Tab");
    is("only passing through keeps the seconds", [(await time("day"))[2], await log()], ["09:30:15", []]);
  });

  await section("review: Enter, composition and a waiting minute", async () => {
    const empty = (id) => evaluate(`(() => { const f = ${by(id)}; f.focus(); f.select(); return document.execCommand("delete"); })()`);
    await load(["day"]);
    await empty("day-hour");
    await press("Enter");
    is("an emptied hour, then Enter: the time is cleared before the form is sent", [await time("day"), await log()], [["", "", ""], ["change:day", "submit:form"]]);
    await load(["need"]);
    await focus("need-hour");
    await after(["0", "8"]);
    await log();
    await empty("need-hour");
    await press("Enter");
    await sleep(30);
    is("a required one: the message shows and nothing is sent", [(await time("need"))[2], await evaluate(`${by("need")}.classList.contains("sm-time-picker--error")`), await focused(), await log()], ["", true, "need-hour", ["change:need"]]);
    await load(["day"]);
    await focus("day-hour");
    await press("7");
    await press("Enter");
    is("one digit, then Enter: one change, then the submit", [(await time("day"))[2], await log()], ["07:30", ["change:day", "submit:form"]]);

    await load(["day", "empty"]);
    await focus("day-hour");
    await send("Input.imeSetComposition", { text: "\uff11", selectionStart: 1, selectionEnd: 1 });
    await evaluate(`${by("day-native")}.value = "09:30"; true`);
    await send("Input.insertText", { text: "\uff11\uff11" });
    is("a write during a composition keeps the digits", (await time("day"))[2], "11:30");
    await focus("empty-minute");
    await after(["4", "5"]);
    await evaluate(`${by("empty-native")}.value = ""; true`);
    is("an empty write keeps a minute that waits", await time("empty"), ["", "45", ""]);
  });

  await section("review: message", async () => {
    const red = (id) => evaluate(`(() => { const r = ${by(id)}; return [r.classList.contains("sm-time-picker--error"), ${by(`${id}-hour`)}.getAttribute("aria-invalid"), r.querySelector(".sm-time-picker__support")?.textContent ?? null]; })()`);
    const calm = [false, null, "Opening time"];
    const fail = async () => {
      await clickOn("#send");
      await sleep(30);
      return (await red("need"))[0];
    };
    await load(["need"], { after: `<input id="text">` });
    is("the message shows (control)", await fail(), true);
    await evaluate(`${by("form")}.append(${by("need")}.closest("surface-time-picker")); true`);
    await focus("need-hour");
    await after(["0", "8"]);
    is("a moved picker: the message goes with a valid time", await red("need"), calm);

    await load(["need"]);
    await fail();
    await evaluate(`${by("need-native")}.required = false; new Promise((r) => setTimeout(() => r(true), 20))`);
    is("no longer required: the message goes", [await red("need"), await evaluate(`${by("need-hour")}.hasAttribute("aria-required")`)], [calm, false]);
    await load(["need"]);
    await fail();
    await evaluate(`${by("form")}.reset(); new Promise((r) => setTimeout(() => r(true), 20))`);
    is("a form reset takes the message away", await red("need"), calm);
    await load(["need"]);
    await fail();
    await evaluate(`document.querySelector("#need .sm-time-picker__support").textContent = "New help"; true`);
    await focus("need-hour");
    await after(["0", "8"]);
    is("a new text of the application stays", await red("need"), [false, null, "New help"]);

    // Live validation: no focus moves and no message shows.
    await load(["need"], { after: `<input id="text">` });
    await evaluate(`${by("form")}.addEventListener("input", (e) => { ${by("form")}.checkValidity(); ${by("need-native")}.checkValidity(); }); true`);
    await focus("text");
    await after(["1", "2", "3"]);
    await sleep(30);
    is("checkValidity() while the user types: focus and text stay, no message", [await focused(), await evaluate(`${by("text")}.value`), await red("need")], ["text", "123", calm]);
    await evaluate(`${by("form")}.reportValidity(); new Promise((r) => setTimeout(() => r(true), 30))`);
    is("reportValidity(): the hour has the focus, the message shows", [await focused(), (await red("need"))[0]], ["need-hour", true]);
  });

  await section("review: late and replaced parts", async () => {
    const shown = (id) => evaluate(`[${by(`${id}-native`)}.getBoundingClientRect().height > 30, ${by(`${id}-hour`)}.checkVisibility()]`);
    await load(["half"], { script: false });
    await evaluate(`${by("half-native")}.disabled = true; (() => { ${js}\n;defineSurfaceElements(); })(); true`);
    is("disabled before the script: copied", await evaluate(`[${by("half-hour")}.disabled, document.querySelector("#half [data-sm-time-period]").disabled]`), [true, true]);
    await load(["off"], { script: false });
    await evaluate(`${by("off-native")}.disabled = false; (() => { ${js}\n;defineSurfaceElements(); })(); true`);
    is("enabled before the script: copied", await evaluate(`[${by("off-hour")}.disabled, document.querySelector("#off [data-sm-time-period]").disabled]`), [false, false]);

    await load(["day"]);
    for (const how of ["replaced", "added to an empty element"]) {
      await evaluate(`(() => { const html = ${JSON.stringify(cases.half)}; const host = document.querySelector("surface-time-picker"); const inner = new DOMParser().parseFromString(html, "text/html").querySelector(".sm-time-picker");
        if (${JSON.stringify(how)} === "replaced") host.replaceChildren(inner);
        else { const next = document.createElement("surface-time-picker"); host.replaceWith(next); next.append(inner); } return true; })()`);
      await sleep(30);
      is(`content ${how}: the fields are the control`, await shown("half"), [false, true]);
      await focus("half-hour");
      await after(["1", "1"]);
      is(`content ${how}: they work`, (await time("half"))[2], "11:30");
    }
    // A picker that the script cannot take over keeps its native input.
    await load(["day"], { script: false });
    await evaluate(`${by("day-minute")}.remove(); (() => { ${js}\n;defineSurfaceElements(); })(); true`);
    is("a picker with a missing field keeps the native input", await shown("day"), [true, false]);
  });

  await section("without the script", async () => {
    await load(["dial", "half"], { script: false });
    is("only the native input shows", await evaluate(`["dial", "half"].map((id) => [${`document.getElementById(id + "-native")`}.getBoundingClientRect().height > 30,
      [...document.querySelectorAll("#" + id + " :is(.sm-time-picker__segments, .sm-time-picker__dial)")].some((e) => e.checkVisibility())])`), [[true, false], [true, false]]);
    await load(["dial"]);
    is("with the script the fields and the dial show (control)", await evaluate(`[...document.querySelectorAll("#dial :is(.sm-time-picker__segments, .sm-time-picker__dial)")].map((e) => e.checkVisibility())`), [true, true]);
  });
};
