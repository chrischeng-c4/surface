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

export const timePickerChecks = async ({ check, js, css, send, evaluate, press, clickOn, mouse }) => {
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

  // The clock face.
  /** Role values of the face, its unit and the center of the handle, in px. */
  const face = (id) => evaluate(`(() => {
    const d = document.querySelector("#${id} .sm-time-picker__dial");
    const k = d.querySelector(".sm-time-picker__dial-handle");
    const shown = getComputedStyle(k).display !== "none";
    const o = d.getBoundingClientRect(), r = k.getBoundingClientRect();
    return [d.getAttribute("aria-label"), d.getAttribute("aria-valuemin"), d.getAttribute("aria-valuemax"), d.getAttribute("aria-valuenow"), d.getAttribute("aria-valuetext"),
      shown ? [Math.round(r.x + r.width / 2 - o.x), Math.round(r.y + r.height / 2 - o.y)] : null];
  })()`);
  /** The point of a value: `turn` is a part of the circle, `radius` of 128. */
  const point = (id, turn, radius) => evaluate(`(() => {
    const d = document.querySelector("#${id} .sm-time-picker__dial");
    d.scrollIntoView({ block: "center" });
    const r = d.getBoundingClientRect(), a = ${turn} * 2 * Math.PI, s = r.width / 256;
    return [r.x + r.width / 2 + Math.sin(a) * ${radius} * s, r.y + r.height / 2 - Math.cos(a) * ${radius} * s];
  })()`);
  const down = (at) => mouse("mousePressed", ...at, { button: "left", buttons: 1, clickCount: 1 });
  const drag = (at) => mouse("mouseMoved", ...at, { button: "left", buttons: 1 });
  const up = (at) => mouse("mouseReleased", ...at, { button: "left", clickCount: 1 });
  const tap = async (id, turn, radius) => {
    const at = await point(id, turn, radius);
    await down(at);
    await up(at);
    await sleep(20);
  };
  const focusDial = (id) => evaluate(`document.querySelector("#${id} .sm-time-picker__dial").focus(); true`);
  const onDial = () => evaluate(`document.activeElement.classList.contains("sm-time-picker__dial")`);

  await section("dial: values", async () => {
    await load(["face", "dial", "bare"]);
    is("12 hours: the face reads and points at 7", await face("face"), ["Hour", "1", "12", "7", "Hour 7 of 12", [78, 215]]);
    await focus("face-minute");
    is("the minute field shows the minutes", await face("face"), ["Minute", "0", "59", "24", "Minute 24 of 60", [187, 209]]);
    await focus("face-hour");
    is("the hour field shows the hours again", (await face("face"))[4], "Hour 7 of 12");
    is("24 hours: 9 is on the outer ring", await face("dial"), ["Hour", "0", "23", "9", "Hour 9", [28, 128]]);
    await evaluate(`${by("dial-native")}.value = "21:05"; true`);
    is("24 hours: 21 is on the inner ring", (await face("dial")).slice(3), ["21", "Hour 21", [64, 128]]);
    is("no value: no hand", await face("bare"), ["Hour", "0", "23", "0", "No time", null]);
    is("only one group of numbers shows", await evaluate(`[...document.querySelectorAll("#face svg g")].map((g) => getComputedStyle(g).display !== "none")`), [true, false]);
  });

  await section("dial: each value by pointer", async () => {
    await load(["face", "dial"]);
    const wrong = [];
    for (let h = 1; h <= 12; h += 1) {
      await focus("face-hour");
      await tap("face", h / 12, 100);
      const got = await time("face");
      if (got[0] !== String(h).padStart(2, "0")) wrong.push([h, got]);
    }
    is("each of 12 hours, still PM", [wrong, await period("face")], [[], "pm"]);
    for (let h = 0; h < 24; h += 1) {
      await focus("dial-hour");
      await tap("dial", (h % 12) / 12, h < 12 ? 100 : 64);
      const got = await time("dial");
      if (got[2] !== `${String(h).padStart(2, "0")}:30`) wrong.push([h, got]);
    }
    is("each of 24 hours, on two rings", wrong, []);
    for (let m = 0; m < 60; m += 1) {
      await focus("dial-minute");
      await tap("dial", m / 60, 100);
      const got = await time("dial");
      if (got[1] !== String(m).padStart(2, "0")) wrong.push([m, got]);
    }
    is("each minute", wrong, []);
  });

  await section("dial: press, drag and release", async () => {
    await load(["dial"]);
    await focus("dial-hour");
    await log();
    await down(await point("dial", 3 / 12, 100));
    is("a press sets the hour, with input only", [(await time("dial"))[2], await log()], ["03:30", ["input:dial"]]);
    await drag(await point("dial", 3.1 / 12, 100));
    is("a move within one hour fires nothing", await log(), []);
    await drag(await point("dial", 5 / 12, 100));
    await drag(await point("dial", 6 / 12, 150));
    is("a drag follows, also outside the circle", [(await time("dial"))[2], await log(), (await face("dial"))[0]], ["06:30", ["input:dial", "input:dial"], "Hour"]);
    await up(await point("dial", 6 / 12, 150));
    await sleep(20);
    is("the release: one change, then the minutes", [await log(), (await face("dial"))[0], await onDial()], [["change:dial"], "Minute", true]);
    await tap("dial", 6 / 12, 100);
    is("the same minute again fires nothing", await log(), []);
    await tap("dial", 0.2, 10);
    await tap("dial", 1 / 8, 160);
    is("the center and the corner do nothing", [(await time("dial"))[2], await log()], ["06:30", []]);
    await down(await point("dial", 10 / 60, 100));
    await evaluate(`document.querySelector("#dial .sm-time-picker__dial").dispatchEvent(new PointerEvent("pointercancel", { bubbles: true, pointerId: 1, isPrimary: true })); true`);
    is("a canceled gesture puts the value back", [(await time("dial"))[2], await log()], ["06:30", ["input:dial", "input:dial"]]);
    await up(await point("dial", 10 / 60, 100));
    is("the late release changes nothing", [(await time("dial"))[2], await log()], ["06:30", []]);
    const at = await point("dial", 20 / 60, 100);
    await mouse("mousePressed", ...at, { button: "right", buttons: 2, clickCount: 1 });
    await mouse("mouseReleased", ...at, { button: "right", clickCount: 1 });
    is("the second button does nothing", [(await time("dial"))[2], await log()], ["06:30", []]);
  });

  await section("dial: keys", async () => {
    await load(["face", "dial", "bare"]);
    await focusDial("dial");
    const hour = async (key) => (await press(key), (await time("dial"))[2]);
    is("24 hours: arrows, Home and End", [await hour("ArrowRight"), await hour("ArrowDown"), await hour("ArrowLeft"), await hour("ArrowUp"), await hour("End"), await hour("ArrowRight"), await hour("ArrowLeft"), await hour("Home")], ["10:30", "11:30", "10:30", "09:30", "23:30", "00:30", "23:30", "00:30"]);
    is("PageUp does nothing for hours", [await hour("PageUp"), (await face("dial"))[0], await onDial()], ["00:30", "Hour", true]);
    is("one change for each key that changes", (await log()).length, 8);
    await focus("dial-minute");
    await focusDial("dial");
    is("minutes: arrows, Home, End and the pages", [await hour("ArrowRight"), await hour("PageUp"), await hour("PageDown"), await hour("ArrowUp"), await hour("End"), await hour("ArrowDown"), await hour("PageDown"), await hour("Home")], ["00:31", "00:36", "00:31", "00:30", "00:59", "00:00", "00:55", "00:00"]);
    await focusDial("face");
    const half = async (key) => (await press(key), [(await time("face"))[0], await period("face")].join(" "));
    is("12 hours: 12 comes first and 11 last, and PM stays", [await half("End"), await half("ArrowRight"), await half("ArrowLeft"), await half("Home"), await half("ArrowRight")], ["11 pm", "12 pm", "11 pm", "12 pm", "01 pm"]);
    await focusDial("bare");
    await press("ArrowRight");
    is("no value: Right gives the first hour", (await time("bare"))[2], "00:00");
    await evaluate(`${by("bare-native")}.value = ""; true`);
    await press("ArrowLeft");
    is("no value: Left gives the last hour", (await time("bare"))[2], "23:00");
  });

  await section("dial: Tab, disabled, right-to-left and size", async () => {
    await load(["dial", "still"]);
    await focus("dial-minute");
    await press("Tab");
    const stop = await onDial();
    await press("Tab");
    is("the face is one Tab stop, a disabled picker none", [stop, await focused()], [true, "send"]);
    await tap("still", 3 / 12, 100);
    is("a disabled face keeps its value", (await time("still"))[2], "09:30");
    const dial = `document.querySelector("#dial .sm-time-picker__dial")`;
    await evaluate(`${by("dial-native")}.disabled = true; true`);
    await sleep(20);
    is("disabled later", await evaluate(`[${dial}.getAttribute("aria-disabled"), ${dial}.hasAttribute("tabindex")]`), ["true", false]);
    await evaluate(`${by("dial-native")}.disabled = false; true`);
    await sleep(20);
    is("and enabled again", await evaluate(`[${dial}.hasAttribute("aria-disabled"), ${dial}.getAttribute("tabindex")]`), [false, "0"]);
    is("a round face of 256 px with a 48 px handle", await evaluate(`(() => { const r = ${dial}.getBoundingClientRect(), k = ${dial}.querySelector(".sm-time-picker__dial-handle").getBoundingClientRect(); return [r.width, r.height, Math.round(k.width), getComputedStyle(${dial}).borderRadius]; })()`), [256, 256, 48, "50%"]);
    await load(["dense"]);
    is("dense: 224 px, and 7 keeps its 28 px to the edge", [await evaluate(`document.querySelector("#dense .sm-time-picker__dial").offsetWidth`), (await face("dense"))[5]], [224, [70, 185]]);
    await tap("dense", 2 / 12, 100);
    is("dense: a press picks", (await time("dense"))[2], "14:24");
    await load(["face"], { before: "<fieldset disabled id='set'>", after: "</fieldset>" });
    const offs = () => evaluate(`document.querySelector("#face .sm-time-picker__dial").getAttribute("aria-disabled")`);
    const inSet = await offs();
    await evaluate(`${by("set")}.disabled = false; true`);
    await sleep(20);
    is("a disabled fieldset counts too", [inSet, await offs()], ["true", null]);
    await load(["face"], { attrs: 'dir="rtl"' });
    await tap("face", 3 / 12, 100);
    is("right-to-left: 3 stays on the right", (await time("face"))[0], "03");
    await focus("face-hour");
    is("and the hand points there", (await face("face"))[5], [228, 128]);
  });

  await section("dial: the application and an input method", async () => {
    await load(["dial", "empty"]);
    await focus("dial-minute");
    await log();
    await down(await point("dial", 10 / 60, 100));
    await evaluate(`${by("dial-native")}.value = "09:30"; true`);
    await up(await point("dial", 10 / 60, 100));
    is("an old value written during a press does not win", [(await time("dial"))[2], await log()], ["09:10", ["input:dial", "change:dial"]]);
    await focus("empty-hour");
    await evaluate(`for (const type of ["compositionstart", "compositionend"]) ${by("empty-hour")}.dispatchEvent(new CompositionEvent(type, { bubbles: true })); ${by("empty-native")}.value = "08:15"; true`);
    is("a write after a canceled composition shows the hour too", await time("empty"), ["08", "15", "08:15"]);
    await evaluate(`${by("empty-hour")}.blur(); true`);
    is("and leaving keeps it", await time("empty"), ["08", "15", "08:15"]);
  });

  await section("dial: new markup, the ring and a canceled press", async () => {
    const dial = `document.querySelector("#dial .sm-time-picker__dial")`;
    const cancel = () => evaluate(`${dial}.dispatchEvent(new PointerEvent("pointercancel", { bubbles: true, pointerId: 1, isPrimary: true })); true`);
    const hour = () => time("dial").then((t) => t[2]);
    await load(["dial"]);
    await evaluate(`${dial}.replaceWith(${dial}.cloneNode(true)); true`);
    await sleep(20);
    await tap("dial", 3 / 12, 100);
    is("a replaced face works", await hour(), "03:30");
    await evaluate(`window.__dial = ${dial}; __dial.remove(); true`);
    await sleep(20);
    await evaluate(`document.querySelector("#dial").append(__dial); true`);
    await sleep(20);
    await focus("dial-hour");
    await tap("dial", 5 / 12, 100);
    is("a face that is added later works", await hour(), "05:30");

    await load(["dial"]);
    await evaluate(`window.__old = ${dial}.cloneNode(true); true`);
    await tap("dial", 3 / 12, 100);
    // As a morph library: the attributes of the server on the same nodes.
    await evaluate(`(() => { const copy = (to, from) => {
      for (const { name } of [...to.attributes]) if (!from.hasAttribute(name)) to.removeAttribute(name);
      for (const { name, value } of from.attributes) if (to.getAttribute(name) !== value) to.setAttribute(name, value);
      [...to.children].forEach((c, i) => copy(c, from.children[i])); };
      copy(${dial}, __old); return true; })()`);
    await sleep(20);
    is("old attributes from a server: the face still shows the minutes", await face("dial"), ["Minute", "0", "59", "30", "Minute 30 of 60", [128, 228]]);
    await tap("dial", 6 / 12, 100);
    is("and a press sets what it shows", await hour(), "03:30");

    await load(["dial"]);
    const ring = () => evaluate(`getComputedStyle(${dial}).outlineStyle`);
    await focus("dial-hour");
    await tap("dial", 3 / 12, 100);
    const pressed = await ring();
    await press("ArrowRight");
    is("no ring after a press, a ring after the first key", [pressed, await ring()], ["none", "solid"]);
    await tap("dial", 3 / 12, 100);
    is("the next press takes the ring away", await ring(), "none");

    await load(["dial"]);
    await evaluate(`${by("dial-native")}.value = "09:30:45"; true`);
    await down(await point("dial", 3 / 12, 100));
    await cancel();
    is("a canceled press keeps the seconds", [await hour(), await log()], ["09:30:45", ["input:dial", "input:dial"]]);
    await up(await point("dial", 3 / 12, 100));
    await down(await point("dial", 3 / 12, 100));
    await evaluate(`${by("dial-native")}.value = "12:00"; true`);
    await cancel();
    is("a canceled press keeps what the application wrote", await time("dial"), ["12", "00", "12:00"]);
    await up(await point("dial", 3 / 12, 100));
    await down(await point("dial", 3 / 12, 100));
    await evaluate(`${by("dial-native")}.addEventListener("input", (e) => { e.target.value = "10:00"; }, { once: true }); true`);
    await cancel();
    is("a write as the cancel is told shows in the fields", await time("dial"), ["10", "00", "10:00"]);
    await up(await point("dial", 3 / 12, 100));
    await focus("dial-hour");
    await down(await point("dial", 3 / 12, 100));
    await evaluate(`${by("dial-minute")}.focus(); true`);
    await drag(await point("dial", 6 / 12, 100));
    await up(await point("dial", 6 / 12, 100));
    is("a focus elsewhere does not change the unit of a press", await hour(), "06:00");

    is("touch: the face takes the drag, a disabled one lets the page scroll", [await evaluate(`getComputedStyle(${dial}).touchAction`), await evaluate(`${by("dial-native")}.disabled = true; new Promise((r) => setTimeout(() => r(getComputedStyle(${dial}).touchAction), 20))`)], ["none", "auto"]);

    await load(["dial"], { before: "<button type='button' id='first'>First</button>" });
    await evaluate(`${by("first")}.focus(); true`);
    await after(["Tab", "Tab", "Tab"]);
    is("Tab through the fields comes to the minutes of the face", [await onDial(), (await face("dial"))[0]], [true, "Minute"]);
  });

  // The columns of the scroll mode. How a column scrolls is tested with the
  // scroll field; here is what the time picker does with it.
  const col = (id, name) => `#${id} [data-sm-time-column="${name}"]`;
  /** For each column: the row in the middle, and the selected rows. */
  const middles = (id) => evaluate(`[...document.querySelectorAll("#${id} [data-sm-time-column]")].map((c) => {
    const box = c.getBoundingClientRect(), y = box.y + box.height / 2;
    const row = [...c.children].find((r) => { const b = r.getBoundingClientRect(); return b.y <= y && b.bottom > y; });
    return [row?.textContent, [...c.querySelectorAll(".sm-scroll-field__option--active")].map((r) => r.textContent).join()].join("/"); })`);
  const settled = () => evaluate(`new Promise((resolve) => { let timer; const done = () => { document.removeEventListener("scroll", wait, true); resolve(true); };
    const wait = () => { clearTimeout(timer); timer = setTimeout(done, 260); }; document.addEventListener("scroll", wait, true); wait(); })`);
  const inView = (selector) => evaluate(`document.querySelector(${JSON.stringify(selector)}).scrollIntoView({ block: "center" }); true`);
  const middleOf = async (id, name) => {
    await inView(`#${id} .sm-time-picker__columns`);
    return evaluate(`(() => { const r = document.querySelector(${JSON.stringify(col(id, name))}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  };
  const wheel = async (id, name, deltaY) => mouse("mouseWheel", ...(await middleOf(id, name)), { deltaX: 0, deltaY });

  await section("columns: shown value and picks", async () => {
    await load(["cols", "colday", "colnone"]);
    await settled();
    is("the middle rows are the time", [await middles("cols"), await middles("colday")], [["7/7", "24/24", "PM/PM"], ["9/9", "05/05"]]);
    is("no value: no row is selected", (await middles("colnone")).map((m) => m.split("/")[1]), ["", ""]);
    await focus("cols-minute");
    await log();
    await wheel("cols", "minute", 56);
    await settled();
    is("a scroll by one row picks the minute, with one change", [await time("cols"), await middles("cols"), await log()], [["07", "25", "19:25"], ["7/7", "25/25", "PM/PM"], ["change:cols"]]);
    const [x, y] = await middleOf("cols", "hour");
    await down([x, y + 56]);
    await up([x, y + 56]);
    await settled();
    is("a press on the next hour picks it, the focus stays", [(await time("cols"))[2], await middles("cols"), await log(), await focused()], ["20:25", ["8/8", "25/25", "PM/PM"], ["change:cols"], "cols-minute"]);
    await down([x, y]);
    for (const dy of [20, 60, 112]) await drag([x, y + dy]);
    await up([x, y + 112]);
    await settled();
    is("a mouse drag picks", [(await time("cols"))[2], await log()], ["18:25", ["change:cols"]]);
    const [px, py] = await middleOf("cols", "period");
    await down([px, py - 56]);
    await up([px, py - 56]);
    await settled();
    is("the period column goes with AM and PM", [(await time("cols"))[2], await period("cols"), await middles("cols"), await log()], ["06:25", "am", ["6/6", "25/25", "AM/AM"], ["change:cols"]]);
  });

  await section("columns: they follow", async () => {
    await load(["cols", "colday", "colnone"]);
    await settled();
    await focus("cols-hour");
    await press("ArrowUp");
    await clickOn('#cols [data-sm-time-period="am"]');
    await settled();
    is("keys and buttons move the columns", await middles("cols"), ["8/8", "24/24", "AM/AM"]);
    await log();
    await evaluate(`${by("cols-native")}.value = "13:59"; true`);
    await settled();
    is("a write of the application moves them, with no event", [await middles("cols"), await log()], [["1/1", "59/59", "PM/PM"], []]);
    await evaluate(`${by("form")}.reset(); true`);
    await settled();
    is("a reset too", await middles("cols"), ["7/7", "24/24", "PM/PM"]);
    await focus("colday-minute");
    await wheel("colday", "hour", 112);
    await press("ArrowUp");
    await settled();
    is("a key in the minutes does not stop a scroll of the hours", [(await time("colday"))[2], await middles("colday")], ["11:06", ["11/11", "06/06"]]);
    await log();
    await wheel("colnone", "minute", 56);
    await settled();
    is("no value: a minute waits for its hour", [await time("colnone"), await log()], [["", "01", ""], []]);
    await wheel("colnone", "hour", 56);
    await settled();
    is("and the hour makes a time", [await time("colnone"), await log()], [["01", "01", "01:01"], ["change:colnone"]]);
    await evaluate(`(() => { const c = document.querySelector('${col("colday", "hour")}'); c.replaceWith(c.cloneNode(true)); return true; })()`);
    await settled();
    const from = await middles("colday");
    await wheel("colday", "hour", 56);
    await settled();
    is("a replaced column works", [from, (await time("colday"))[2]], [["11/11", "06/06"], "12:06"]);
  });

  await section("columns: disabled, Tab, right-to-left and no script", async () => {
    await load(["coloff", "colday"]);
    await settled();
    is("a disabled picker shows its time", await middles("coloff"), ["9/9", "30/30"]);
    await wheel("coloff", "hour", 56);
    const [x, y] = await middleOf("coloff", "minute");
    await down([x, y + 56]);
    await up([x, y + 56]);
    await settled();
    is("and takes no scroll and no press", [(await time("coloff"))[2], await middles("coloff")], ["09:30", ["9/9", "30/30"]]);
    await focus("colday-minute");
    await press("Tab");
    is("the columns are no Tab stop", await focused(), "send");
    const order = (id) => evaluate(`[...document.querySelectorAll("#${id} [data-sm-time-column]")].map((c) => [c.dataset.smTimeColumn, c.getBoundingClientRect().x]).sort((a, b) => a[1] - b[1]).map((c) => c[0])`);
    await load(["cols"]);
    is("left-to-right: hour, minute, period", await order("cols"), ["hour", "minute", "period"]);
    is("a column is 88 px wide with three rows of 56", await evaluate(`(() => { const c = document.querySelector('${col("cols", "hour")}'); return [c.offsetWidth, c.clientHeight]; })()`), [88, 168]);
    await load(["cols"], { attrs: 'dir="rtl"' });
    is("right-to-left: the period sits left", await order("cols"), ["period", "hour", "minute"]);
    await load(["cols"], { script: false });
    is("without the script no column shows", await evaluate(`document.querySelector("#cols .sm-time-picker__columns").getClientRects().length`), 0);
  });

  await section("dial: leftovers of its review", async () => {
    await load(["dial"]);
    const dial = `document.querySelector("#dial .sm-time-picker__dial")`;
    await focusDial("dial");
    await press("ArrowRight");
    await focus("dial-hour");
    await tap("dial", 0, 0);
    is("a press on the center shows no ring", await evaluate(`getComputedStyle(${dial}).outlineStyle`), "none");
    await evaluate(`(() => { const box = document.createElement("div"), d = ${dial}; d.replaceWith(box); box.append(d); return true; })()`);
    await sleep(20);
    await focus("dial-hour");
    await tap("dial", 3 / 12, 100);
    is("a dial in a box of the application works", (await time("dial"))[2], "03:30");
  });

  await section("columns: findings of the review", async () => {
    await load(["colnone", "colday"]);
    await settled();
    await wheel("colnone", "hour", 112);
    await sleep(60);
    await wheel("colnone", "minute", 168);
    await settled();
    is("no value: the hour and then quickly the minute", [await time("colnone"), await middles("colnone")], [["02", "03", "02:03"], ["2/2", "03/03"]]);
    await load(["colnone"]);
    await settled();
    await focus("colnone-hour");
    await wheel("colnone", "minute", 168);
    await sleep(60);
    await press("ArrowUp");
    await settled();
    is("no value: a key in the hour while the minutes scroll", await time("colnone"), ["00", "03", "00:03"]);

    await load(["colnone"]);
    await settled();
    await wheel("colnone", "minute", 56);
    await settled();
    await evaluate(`${by("form")}.requestSubmit(); true`);
    is("a minute without an hour goes when the form is sent", [await time("colnone"), await middles("colnone")].map((v) => v.slice(0, 2)), [["", ""], ["00/", "01/"]]);

    await load(["colday"]);
    await settled();
    await evaluate(`(() => { const c = document.querySelector('${col("colday", "hour")}'); c.replaceChildren(...[...c.children].map((r) => r.cloneNode(true))); return true; })()`);
    await wheel("colday", "hour", 56);
    await settled();
    is("new rows in the same column are marked", await middles("colday"), ["10/10", "05/05"]);
    await focus("colday-hour");
    await press("1");
    await wheel("colday", "minute", 56);
    await settled();
    is("a digit that is not committed goes in with a pick", (await time("colday"))[2], "01:06");
    await press("5");
    await evaluate(`document.activeElement.blur(); true`);
    is("and the next digit starts again", (await time("colday"))[2], "05:06");

    const [x, y] = await middleOf("colday", "minute");
    const touch = (type, dy) => send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y: y + dy }] });
    await log();
    await touch("touchStart", 40);
    for (const dy of [20, -20, -60]) await touch("touchMove", dy);
    await touch("touchEnd");
    await settled();
    const [, minute] = await time("colday");
    is("a finger picks, with one change", [Number(minute) > 6, (await middles("colday"))[1], await log()], [true, `${minute}/${minute}`, ["change:colday"]]);

    await load(["colday"], { before: "<div id='box' hidden>", after: "</div>" });
    await evaluate(`${by("colday-native")}.value = "17:45"; ${by("box")}.hidden = false; true`);
    await settled();
    is("a picker that shows later has its time in the middle", await middles("colday"), ["17/17", "45/45"]);
  });
};
