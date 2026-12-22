// The value that an element writes for the user reaches a framework that tracks
// it (issue 561). Part of elements-js-probe.mjs. The scroll field and the date
// picker with `confirm` have their cases in scroll-field.mjs and
// date-picker-confirm.mjs.
import { readFileSync } from "node:fs";

const fixture = readFileSync(
  new URL("../../crates/surface-material-html/tests/fixtures/date_picker_509.html", import.meta.url),
  "utf8"
);
const dates = Object.fromEntries(
  [...fixture.matchAll(/<section data-case="([^"]+)">(.*?)<\/section>/g)].map((m) => [m[1], m[2]])
);

const PAGE = `<surface-search id="search"><div class="sm-search"><input class="sm-search__input" name="q" value="ap">
<button type="button" class="sm-search__clear" data-sm-search-clear>clear</button>
<ul role="listbox" id="lb" hidden><li role="option" id="o1" data-sm-search-value="apple">Apple</li><li role="option" id="o2">Apricot</li></ul></div></surface-search>
<surface-time-picker id="time"><div class="sm-time-picker" data-sm-time-format="12h" data-sm-hour="9" data-sm-minute="30">
<input type="time" data-sm-time-native name="t" value="09:30"><input data-sm-time-hour id="hh" value="09"><input data-sm-time-minute id="mm" value="30">
<button type="button" data-sm-time-period="am">AM</button><button type="button" data-sm-time-period="pm">PM</button>
<div class="sm-time-picker__dial" role="slider" tabindex="0" id="face"></div></div></surface-time-picker>
${dates.value}${dates.range}`;

// As React does: `value` on the node remembers what was written through it, and
// an `input` or `change` is heard only when the value differs from that.
const TRACK = `(() => { window.heard = [];
  const real = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
  const seen = new Map();
  for (const node of document.querySelectorAll("input[name]")) {
    seen.set(node, node.value);
    Object.defineProperty(node, "value", { configurable: true, enumerable: true,
      get() { return real.get.call(this); }, set(v) { seen.set(this, String(v)); real.set.call(this, v); } });
  }
  for (const type of ["input", "change"]) document.addEventListener(type, (e) => {
    if (!seen.has(e.target) || seen.get(e.target) === e.target.value) return;
    seen.set(e.target, e.target.value); window.heard.push(e.target.name + "=" + e.target.value);
  }, true);
})(); true`;

export const valueWriteChecks = async ({ check, js, css, send, evaluate, press, clickOn, clickAt }) => {
  for (const when of ["before", "after"]) {
    const is = (name, got, want) =>
      check(`561 tracker ${when} the element: ${name}`, JSON.stringify(got) === JSON.stringify(want), `got ${JSON.stringify(got)}`);
    const heard = () => evaluate("window.heard.splice(0)");
    const field = `document.querySelector('[name="q"]')`;

    await send("Page.navigate", { url: "about:blank" });
    const html = `<!doctype html><html lang="en"><head><style>${css}</style></head><body>${PAGE}</body></html>`;
    await evaluate(`document.open(); document.write(${JSON.stringify(html)}); document.close(); true`);
    if (when === "before") await evaluate(TRACK);
    await evaluate(`(() => { ${js}\n;defineSurfaceElements(); })(); true`);
    if (when === "after") await evaluate(TRACK);
    const names = await evaluate(`[...document.querySelectorAll("input[name]")].map((e) => e.name)`);
    check(`561 tracker ${when} the element: the page has its five inputs (control)`, names.length === 5, names.join());
    const [single, , end] = names.slice(2);

    await clickOn('[name="q"]');
    await clickOn("#o1");
    is("a suggestion is heard once", await heard(), ["q=apple"]);
    await evaluate(`document.activeElement.blur(); ${field}.focus(); true`);
    await press("ArrowDown");
    await press("Enter");
    is("the same suggestion again is not heard", await heard(), []);
    await press("Escape");
    is("Escape is heard once", await heard(), ["q="]);
    await evaluate(`${field}.blur(); ${field}.focus(); true`);
    await press("ArrowDown");
    await press("ArrowDown");
    await press("Enter");
    is("a suggestion by keys is heard once", await heard(), ["q=Apricot"]);
    await clickOn("[data-sm-search-clear]");
    is("the clear button is heard once", await heard(), ["q="]);
    // The focus went back to the field, so the list is open over the time picker.
    await evaluate(`document.activeElement.blur(); document.getElementById("lb").hidden = true; true`);
    const top = await evaluate(`(() => { const b = document.querySelector('[data-sm-time-period="pm"]'); const r = b.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) === b; })()`);
    check(`561 tracker ${when} the element: PM is not covered (control)`, top);

    await clickOn('[data-sm-time-period="pm"]');
    is("PM is heard once", await heard(), ["t=21:30"]);
    const four = await evaluate(`(() => { const r = document.getElementById("face").getBoundingClientRect(); return [r.x + r.width / 2 + 86.6, r.y + r.height / 2 + 50]; })()`);
    await clickAt(...four);
    is("the dial is heard once", await heard(), ["t=16:30"]);
    await evaluate(`document.getElementById("hh").focus(); true`);
    await press("ArrowUp");
    is("ArrowUp in the hour is heard once", await heard(), ["t=17:30"]);
    await evaluate(`document.getElementById("mm").select(); true`);
    await press("7");
    await evaluate(`document.getElementById("mm").blur(); true`);
    is("one digit in the minute is heard once, as the field is left", await heard(), ["t=17:07"]);

    // The clock face is tall: without it the days are in the window.
    await evaluate(`document.getElementById("face").hidden = true; true`);
    await clickOn(`#${single} [data-sm-date-toggle]`);
    await clickOn(`#${single} [data-sm-date="2027-03-22"]`);
    is("a day is heard once", await heard(), [`${single}=2027-03-22`]);
    const host = await evaluate(`document.querySelector('[name="${end}"]').closest("surface-date-picker").querySelector(".sm-date-picker").id`);
    await clickOn(`#${host} [data-sm-date-toggle]`);
    const days = await evaluate(`[...document.querySelectorAll("#${host} .sm-date-picker__day:not(:disabled)")].slice(4, 8).map((e) => e.dataset.smDate)`);
    await clickOn(`#${host} [data-sm-date="${days[0]}"]`);
    is("the first day of a range is not heard", await heard(), []);
    await clickOn(`#${host} [data-sm-date="${days[3]}"]`);
    is("the last day of a range is heard once", await heard(), [`${end}=${days[3]}`]);
    await clickOn(`#${host} [data-sm-date-toggle]`);
    await clickOn(`#${host} [data-sm-date="${days[1]}"]`);
    is("a new first day is not heard", await heard(), []);
    await clickOn(`#${host} [data-sm-date="${days[3]}"]`);
    is("a new range with the same last day is heard once", await heard(), [`${end}=${days[3]}`]);

    await evaluate(`for (const [name, value] of ${JSON.stringify([["q", "x"], ["t", "08:15"], [single, "2027-03-02"], [end, "2027-05-05"]])}) document.querySelector('[name="' + name + '"]').value = value;
      new Promise((r) => setTimeout(() => r(true), 150))`);
    is("a write of the application is not heard", await heard(), []);
  }
};
