// The column and the keys of an HTML scroll field (issue 509), with real wheel,
// touch, mouse and key input. The tasks run with those of page-lock.mjs, on its
// pages with a strict content security policy.
import { sleep } from "./cdp.mjs";

/** The classes of the cases. A page with a strict CSP has no style attribute. */
export const SCROLL_FIELD_CSS = `
.sf-page { position: fixed; inset: 0; overflow: auto; overscroll-behavior: contain; padding: 8px; display: flex; flex-wrap: wrap; align-content: flex-start; gap: 16px; }
.sf-flow { position: absolute; inset-block-start: 0; inset-inline: 0; padding: 8px; display: flex; flex-wrap: wrap; gap: 16px; }
.sf-field { inline-size: 160px; }
.sf-gone { display: none; }
.sf-zoom { zoom: 1.25; }
`;

const option = (value, label, active) =>
  `<li class="sm-scroll-field__option${active ? " sm-scroll-field__option--active" : ""}" data-sm-scroll-value="${value}">${label}</li>`;

/** A scroll field, as the Rust builder writes it. */
const field = (id, { control, rows, label, disabled, size, density, looping = false }) => {
  const off = disabled ? " disabled" : "";
  const step = (dir, name, to) =>
    `<button type="button" id="${id}-${name}" class="sm-scroll-field__step sm-scroll-field__step--${name}" aria-label="${to} ${label}" data-sm-scroll-step="true" data-sm-step-dir="${dir}"${off}>${name === "dec" ? "-" : "+"}</button>`;
  const column = rows === null ? "" : `<ul class="sm-scroll-field__wheel" aria-hidden="true" tabindex="-1">${rows}</ul>`;
  return `<div class="sf-field" id="${id}-box"><surface-scroll-field class="sm-scroll-field-host"><div class="sm-scroll-field sm-scroll-field--${size}${disabled ? " sm-scroll-field--disabled" : ""}" data-sm-looping="${looping}"${density === undefined ? "" : ` data-sm-density="${density}"`}><label class="sm-scroll-field__label" for="${id}">${label}</label><div class="sm-scroll-field__body">${step(-1, "dec", "Previous")}${control}${step(1, "inc", "Next")}</div>${column}</div></surface-scroll-field></div>`;
};

const number = (id, { min = 0, max = 100, step = 1, value = 50, disabled, readonly, size = "medium", density, looping, form } = {}) => {
  const values = [];
  if ((max - min) / step + 1 <= 201) for (let v = min; v <= max; v += step) values.push(v);
  return field(id, {
    label: "Minutes",
    size,
    density,
    disabled,
    looping,
    rows: values.length ? values.map((v) => option(v, v, v === value)).join("") : null,
    control: `<input id="${id}" class="sm-scroll-field__input" type="number" role="spinbutton" name="${id}" min="${min}" max="${max}" step="${step}" value="${value}" aria-valuemin="${min}" aria-valuemax="${max}" aria-valuenow="${value}"${disabled ? " disabled" : ""}${readonly ? " readonly" : ""}${form ? ` form="${form}"` : ""}>`,
  });
};

const names = (n) => Array.from({ length: n }, (_, i) => `c${i}`);
const choice = (id, { count = 30, selected = 12, disabled, size = "medium", density, looping } = {}) =>
  field(id, {
    label: "City",
    size,
    density,
    disabled,
    looping,
    rows: names(count).map((c, i) => option(c, `City ${i}`, i === selected)).join(""),
    control: `<select id="${id}" class="sm-scroll-field__select" name="${id}"${disabled ? " disabled" : ""}>${names(count)
      .map((c, i) => `<option value="${c}"${i === selected ? " selected" : ""}>City ${i}</option>`)
      .join("")}</select>`,
  });

const page = (dir, body, cls = "sf-page") => `<div class="${cls}" dir="${dir}">${body}</div>`;

export const scrollFieldTasks = ({ task, js }) => {
  /** The value, the row in the middle and where the selected row stands. */
  const at = (tab, id) =>
    tab.evaluate(`(() => { const control = document.getElementById("${id}"); const root = control.closest(".sm-scroll-field");
      const column = root.querySelector(".sm-scroll-field__wheel");
      const out = { value: control.value, now: control.getAttribute("aria-valuenow") };
      if (!column) return { ...out, column: false };
      const rows = [...column.children]; const box = column.getBoundingClientRect(); const mid = box.top + box.height / 2;
      const off = (row) => { const r = row.getBoundingClientRect(); return r.top + r.height / 2 - mid; };
      const near = rows.reduce((a, b) => (Math.abs(off(b)) < Math.abs(off(a)) ? b : a), rows[0]);
      const active = rows.filter((r) => r.classList.contains("sm-scroll-field__option--active"));
      return { ...out, column: getComputedStyle(column).display !== "none", rows: rows.length,
        first: rows[0]?.dataset.smScrollValue, last: rows.at(-1)?.dataset.smScrollValue,
        middle: near?.dataset.smScrollValue, off: near ? Math.abs(off(near)) : null,
        active: active.map((r) => r.dataset.smScrollValue).join(), top: column.scrollTop, height: box.height }; })()`);
  /** The value is the active row, and it stands in the middle. */
  const shows = async (tab, check, name, id, value) => {
    await tab.frame();
    const p = await at(tab, id);
    check(`${name}: value`, p.value === String(value), `${p.value}, expected ${value}`);
    check(`${name}: in the middle`, p.middle === String(value) && p.off <= 1.5, `${p.middle}, ${p.off} px off`);
    check(`${name}: active`, p.active === String(value), p.active);
  };
  /**
   * Wait until no element has scrolled for a while. It is longer than the
   * script waits, and its timer starts after the one of the script.
   */
  const rest = (tab) =>
    tab.evaluate(`new Promise((resolve) => { let timer; const done = () => { document.removeEventListener("scroll", wait, true); resolve(true); };
      const wait = () => { clearTimeout(timer); timer = setTimeout(done, 200); };
      document.addEventListener("scroll", wait, true); wait(); })`);
  /**
   * Wait for what a press, a key or a write of a script does. These tabs have
   * no smooth scrolling, so the column is at its place after two frames.
   */
  const next = async (tab) => {
    await tab.frame();
    await tab.frame();
  };
  const record = (tab) =>
    tab.evaluate(`window.log = []; for (const type of ["input", "change"]) document.addEventListener(type, (e) => window.log.push(type + " " + e.target.id + " " + e.target.value), true); true`);
  const log = (tab) => tab.evaluate(`window.log.splice(0).join(", ")`);
  const events = async (tab, check, name, id, value) => {
    const got = await log(tab);
    const wanted = value === null ? "" : `input ${id} ${value}, change ${id} ${value}`;
    check(`${name}: events`, got === wanted, `"${got}", expected "${wanted}"`);
  };
  const open = async (tab, body, options) => {
    await tab.open("plain", body, options);
    await tab.frame();
    await record(tab);
  };
  const middleOf = async (tab, id) => tab.center(`#${id}-box .sm-scroll-field__wheel`);
  const wheel = async (tab, id, deltaY) => {
    const [x, y] = await middleOf(tab, id);
    await tab.mouse("mouseMoved", x, y);
    await tab.mouse("mouseWheel", x, y, { deltaX: 0, deltaY });
    await tab.frame();
  };
  const touches = (tab, type, points) =>
    tab.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ x: Math.round(x), y: Math.round(y) })) });
  /** A finger that moves by `dy`, rests, and lifts. `during` runs while it rests. */
  const swipe = async (tab, from, dy, during) => {
    const [x, y] = from;
    await touches(tab, "touchStart", [[x, y]]);
    for (let n = 1; n <= 4; n += 1) {
      await touches(tab, "touchMove", [[x, y + (dy * n) / 4]]);
      await tab.frame();
    }
    if (during) await during();
    await touches(tab, "touchEnd", []);
    await tab.frame();
  };
  const drag = async (tab, from, dy, during) => {
    const [x, y] = from;
    const held = { button: "left", buttons: 1, clickCount: 1 };
    await tab.mouse("mousePressed", x, y, held);
    for (let n = 1; n <= 4; n += 1) await tab.mouse("mouseMoved", x, y + (dy * n) / 4, held);
    await tab.frame();
    if (during) await during();
    await tab.mouse("mouseReleased", x, y + dy, { button: "left", clickCount: 1 });
    await tab.frame();
  };
  const size = (tab, width, height = 800, deviceScaleFactor = 1) =>
    tab.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor, mobile: false });
  const restore = (tab) => tab.send("Emulation.clearDeviceMetricsOverride");
  const clickRow = async (tab, id, value) => {
    await tab.clickOn(`#${id}-box [data-sm-scroll-value="${value}"]`);
    await next(tab);
  };
  const focus = (tab, id) => tab.evaluate(`document.getElementById("${id}").focus(); true`);
  const focused = (tab) => tab.evaluate(`document.activeElement?.id || document.activeElement?.tagName`);

  for (const width of [1280, 390]) {
    for (const dir of ["ltr", "rtl"]) {
      const name = `509 scroll field ${width} ${dir}`;
      task(`scroll field, shown value, ${width}, ${dir}`, async (tab, check) => {
        await size(tab, width, 2000);
        await open(tab, page(dir, number("first", { value: 0 }) + number("mid") + number("last", { value: 100 }) + choice("c0", { selected: 0 }) + choice("c") + choice("cl", { selected: 29 })));
        for (const [id, value] of [["first", 0], ["mid", 50], ["last", 100], ["c0", "c0"], ["c", "c12"], ["cl", "c29"]]) await shows(tab, check, `${name}, upgrade, ${id}`, id, value);
        check(`${name}: every value of 0 to 100 has a row`, (await at(tab, "mid")).rows === 101 && (await at(tab, "mid")).last === "100", `${(await at(tab, "mid")).rows}`);
        check(`${name}: the upgrade fires nothing`, (await log(tab)) === "");
        await restore(tab);
      });

      task(`scroll field, wheel and touch, ${width}, ${dir}`, async (tab, check) => {
        await size(tab, width);
        await open(tab, page(dir, number("n") + choice("c")));
        for (const [id, start, up, down] of [["n", "50", (v) => Number(v) > 50, (v) => Number(v) < 50], ["c", "c12", (v) => Number(v.slice(1)) > 12, (v) => Number(v.slice(1)) < 12]]) {
          for (const [input, move] of [
            ["wheel", (sign) => wheel(tab, id, sign * 112)],
            ["touch", async (sign) => swipe(tab, await middleOf(tab, id), -sign * 80)],
          ]) {
            // Each case moves one way; the four cases of the two widths and
            // directions move each form with each input both ways.
            const turn = (width === 390) !== (dir === "rtl") ? 1 : 0;
            const ways = [["on", 1, up], ["back", -1, down]];
            for (const [way, sign, moved] of [ways[input === "wheel" ? turn : 1 - turn]]) {
              await tab.evaluate(`(() => { const c = document.getElementById("${id}"); c.value = "${start}"; c.dispatchEvent(new Event("change")); })(); true`);
              await next(tab);
              await log(tab);
              await move(sign);
              await rest(tab);
              const p = await at(tab, id);
              const label = `${name}, ${id}, ${input} ${way}`;
              check(`${label}: a new value`, moved(p.value), p.value);
              await shows(tab, check, label, id, p.value);
              await events(tab, check, label, id, p.value);
              if (id === "n") check(`${label}: aria-valuenow`, p.now === p.value, p.now);
            }
          }
        }
        await restore(tab);
      });

      task(`scroll field, keys, ${width}, ${dir}`, async (tab, check) => {
        await size(tab, width);
        await open(tab, page(dir, number("n", { max: 64 }) + choice("c")));
        const key = async (id, k, value) => {
          await tab.press(k);
          await next(tab);
          await events(tab, check, `${name}, ${id}, ${k} to ${value}`, id, value);
          await shows(tab, check, `${name}, ${id}, ${k} to ${value}`, id, value);
        };
        await focus(tab, "n");
        await key("n", "PageDown", 40);
        for (const value of [50, 60, 64]) await key("n", "PageUp", value);
        await tab.press("PageUp");
        await next(tab);
        await events(tab, check, `${name}, n, PageUp at the end`, "n", null);
        await key("n", "PageDown", 54);
        for (const k of ["Home", "End"]) await tab.press(k);
        await events(tab, check, `${name}, n, Home and End move the caret only`, "n", null);
        await focus(tab, "c");
        await key("c", "Home", "c0");
        await key("c", "End", "c29");
        await key("c", "PageUp", "c19");
        await key("c", "PageDown", "c29");
        await key("c", "Home", "c0");
        await key("c", "PageDown", "c10");
        await tab.press("PageUp");
        await tab.press("PageUp");
        await next(tab);
        check(`${name}, c, PageUp stops at the first`, (await at(tab, "c")).value === "c0");
        await log(tab);
        await restore(tab);
      });
    }
  }

  task("scroll field, one scroll, one change", async (tab, check) => {
    await open(tab, page("ltr", number("n")));
    await wheel(tab, "n", 56);
    await wheel(tab, "n", 56);
    await wheel(tab, "n", 56);
    await rest(tab);
    const p = await at(tab, "n");
    check("509 scroll field: three notches move on", Number(p.value) > 51, p.value);
    await events(tab, check, "509 scroll field, a second scroll before the first settled", "n", p.value);
    // A finger that rests does not settle the column.
    await swipe(tab, await middleOf(tab, "n"), -80, async () => {
      await rest(tab);
      check("509 scroll field: no value while the finger rests", (await log(tab)) === "");
    });
    await rest(tab);
    await events(tab, check, "509 scroll field, the finger lifts", "n", (await at(tab, "n")).value);
    // Away and back again is no change.
    const [x, y] = await middleOf(tab, "n");
    const before = (await at(tab, "n")).value;
    await touches(tab, "touchStart", [[x, y]]);
    for (const dy of [-60, -120, -60, 0]) {
      await touches(tab, "touchMove", [[x, y + dy]]);
      await tab.frame();
    }
    await touches(tab, "touchEnd", []);
    await rest(tab);
    await shows(tab, check, "509 scroll field, away and back", "n", before);
    await events(tab, check, "509 scroll field, away and back", "n", null);
  });

  task("scroll field, the column and the page", async (tab, check) => {
    await open(tab, `<div class="sf-flow">${number("top", { value: 0 })}${number("end", { value: 100 })}${choice("c0", { selected: 0 })}${choice("c1", { selected: 29 })}</div>`);
    // Control: the wheel beside the fields moves the page.
    await tab.mouse("mouseMoved", 700, 500);
    await tab.mouse("mouseWheel", 700, 500, { deltaX: 0, deltaY: 300 });
    await rest(tab);
    check("509 scroll field: the wheel moves the page (control)", (await tab.evaluate("scrollY")) > 0);
    await tab.evaluate("scrollTo(0, 100); true");
    await rest(tab);
    for (const [id, delta] of [["top", -300], ["end", 300], ["c0", -300], ["c1", 300]]) {
      const finger = async () => swipe(tab, await middleOf(tab, id), delta < 0 ? 100 : -100);
      // A finger at one end of each form; the wheel at each end of both.
      const inputs = [["wheel", () => wheel(tab, id, delta)]];
      if (id === "top" || id === "c1") inputs.push(["touch", finger]);
      for (const [input, move] of inputs) {
        // Chrome keeps wheel events that follow each other on the first box
        // that they moved, also when the pointer is somewhere else by then.
        if (input === "wheel") await sleep(600);
        await move();
        await rest(tab);
        const y = await tab.evaluate("scrollY");
        check(`509 scroll field, ${id}, ${input} at the end: the page does not move`, y === 100, `${y}`);
      }
    }
    await events(tab, check, "509 scroll field, at the ends", "", null);
  });

  task("scroll field, mouse drag and click", async (tab, check) => {
    await open(tab, page("ltr", number("n", { looping: true }) + choice("c")));
    await focus(tab, "n");
    await drag(tab, await middleOf(tab, "n"), -120, async () => {
      await rest(tab);
      check("509 scroll field: no value while the mouse is down", (await log(tab)) === "");
    });
    await rest(tab);
    await shows(tab, check, "509 scroll field, mouse drag", "n", 52);
    await events(tab, check, "509 scroll field, mouse drag", "n", 52);
    check("509 scroll field: the focus stays in the field", (await focused(tab)) === "n", await focused(tab));
    // Less than 6 px is a press.
    await drag(tab, await middleOf(tab, "n"), -4);
    await rest(tab);
    await events(tab, check, "509 scroll field, a press on the selected row", "n", null);
    await clickRow(tab, "n", 53);
    await shows(tab, check, "509 scroll field, click on a row", "n", 53);
    await events(tab, check, "509 scroll field, click on a row", "n", 53);
    await clickRow(tab, "c", "c11");
    await shows(tab, check, "509 scroll field, click on a choice", "c", "c11");
    await events(tab, check, "509 scroll field, click on a choice", "c", "c11");
    check("509 scroll field: a click on the column does not focus it", (await focused(tab)) === "n", await focused(tab));
    // The column does not loop: it stops at its ends.
    await clickRow(tab, "n", 54);
    await log(tab);
    await tab.evaluate(`(() => { const c = document.getElementById("n"); c.value = "100"; })(); true`);
    await wheel(tab, "n", 300);
    await rest(tab);
    await shows(tab, check, "509 scroll field, a looping field stops at the end of the column", "n", 100);
    await tab.clickOn("#n-inc");
    await rest(tab);
    await shows(tab, check, "509 scroll field, a looping step button wraps", "n", 0);
    await events(tab, check, "509 scroll field, step button", "n", 0);
  });

  task("scroll field, step buttons", async (tab, check) => {
    await open(tab, page("ltr", number("n", { value: 99 }) + choice("c", { selected: 28 })));
    for (const [id, value] of [["n", 100], ["c", "c29"]]) {
      await tab.clickOn(`#${id}-inc`);
      await next(tab);
      await shows(tab, check, `509 scroll field, ${id}, next`, id, value);
      await events(tab, check, `509 scroll field, ${id}, next`, id, value);
      await tab.clickOn(`#${id}-inc`);
      await next(tab);
      await events(tab, check, `509 scroll field, ${id}, next at the end`, id, null);
    }
  });

  task("scroll field, keys that stay native", async (tab, check) => {
    await open(tab, `<div class="sf-flow">${number("n")}${choice("c")}${number("ro", { readonly: true })}</div>`);
    await tab.evaluate("scrollTo(0, 100); true");
    const sent = (id, init) =>
      tab.evaluate(`(() => { const e = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...${JSON.stringify(init)} }); document.getElementById("${id}").dispatchEvent(e); return e.defaultPrevented; })()`);
    for (const [id, keys] of [["n", ["PageUp", "PageDown"]], ["c", ["PageUp", "PageDown", "Home", "End"]]]) {
      for (const key of keys) {
        for (const [what, init] of [["Ctrl", { ctrlKey: true }], ["Alt", { altKey: true }], ["Cmd", { metaKey: true }], ["composing", { isComposing: true }]]) {
          check(`509 scroll field, ${id}, ${what} ${key}: not taken`, !(await sent(id, { key, ...init })));
        }
        check(`509 scroll field, ${id}, ${key}: taken (control)`, await sent(id, { key }));
        await next(tab);
      }
    }
    check("509 scroll field, n, Home: not taken", !(await sent("n", { key: "Home" })));
    await rest(tab);
    await log(tab);
    await focus(tab, "ro");
    await tab.evaluate("scrollTo(0, 100); true");
    for (const key of ["PageUp", "PageDown"]) await tab.press(key);
    await rest(tab);
    await tab.clickOn("#ro-inc");
    await wheel(tab, "ro", 112);
    await rest(tab);
    await shows(tab, check, "509 scroll field, read-only", "ro", 50);
    await events(tab, check, "509 scroll field, read-only", "ro", null);
    await focus(tab, "n");
    await tab.evaluate("scrollTo(0, 100); true");
    for (const key of ["PageUp", "PageDown"]) await tab.press(key);
    await rest(tab);
    check("509 scroll field: PageUp and PageDown do not move the page", (await tab.evaluate("scrollY")) === 100, `${await tab.evaluate("scrollY")}`);
  });

  task("scroll field, disabled", async (tab, check) => {
    await open(tab, page("ltr", number("d", { disabled: true }) + choice("dc", { disabled: true }) + number("later") + `<fieldset id="set">${number("in")}</fieldset>`));
    for (const [id, value] of [["d", 50], ["dc", "c12"]]) {
      await shows(tab, check, `509 scroll field, ${id}, disabled shows its value`, id, value);
      await wheel(tab, id, 112);
      await swipe(tab, await middleOf(tab, id), -80);
      await drag(tab, await middleOf(tab, id), -80);
      await rest(tab);
      await shows(tab, check, `509 scroll field, ${id}, disabled`, id, value);
    }
    // Disabled by the application, without the class of the field.
    await tab.evaluate(`document.getElementById("later").disabled = true; document.getElementById("set").disabled = true; true`);
    for (const id of ["later", "in"]) {
      await wheel(tab, id, 112);
      await rest(tab);
      await shows(tab, check, `509 scroll field, ${id}, disabled by the application`, id, 50);
      const scrolls = await tab.evaluate(`getComputedStyle(document.querySelector("#${id}-box .sm-scroll-field__wheel")).overflowY`);
      check(`509 scroll field, ${id}, disabled by the application: the column does not scroll`, scrolls === "hidden", scrolls);
    }
    await events(tab, check, "509 scroll field, disabled", "", null);
  });

  task("scroll field, typing", async (tab, check) => {
    await open(tab, page("ltr", number("n", { step: 5 })));
    const type = async (text) => {
      await tab.evaluate(`document.getElementById("n").focus(); document.getElementById("n").select(); true`);
      if (text) await tab.send("Input.insertText", { text });
      else await tab.evaluate(`document.execCommand("delete")`);
      await tab.frame();
    };
    await type("75");
    await shows(tab, check, "509 scroll field, typed", "n", 75);
    let p;
    for (const [text, row] of [["500", "100"], ["-20", "0"], ["42", "40"]]) {
      await type(text);
      p = await at(tab, "n");
      check(`509 scroll field, typed ${text}: the column shows ${row}, none active`, p.value === text && p.middle === row && p.active === "", `value ${p.value}, middle ${p.middle}, active "${p.active}"`);
    }
    await type("");
    const empty = await at(tab, "n");
    check("509 scroll field, empty: no active row, the column stays", empty.value === "" && empty.active === "" && empty.top === p.top, `active "${empty.active}", ${empty.top} vs ${p.top}`);
    await type("20");
    await log(tab);
    // Typing while a finger moves the column: the field keeps what was typed.
    await swipe(tab, await middleOf(tab, "n"), -80, async () => type("35"));
    await rest(tab);
    await shows(tab, check, "509 scroll field, typed while the column moves", "n", 35);
  });

  task("scroll field, set by the application", async (tab, check) => {
    const reset = `<input type="reset" id="reset" value="Reset">`;
    await open(tab, page("ltr", `<form id="form">${reset}${number("n")}${choice("c")}</form>${number("o", { form: "form" })}`));
    for (const [how, code, n, c] of [
      ["value", `n.value = "80"; c.value = "c20"`, 80, "c20"],
      ["valueAsNumber and selectedIndex", `n.valueAsNumber = 7; c.selectedIndex = 3`, 7, "c3"],
      ["stepUp", `n.stepUp(3); c.value = "c4"`, 10, "c4"],
      ["value with change", `n.value = "90"; c.value = "c25"; n.dispatchEvent(new Event("change", { bubbles: true })); c.dispatchEvent(new Event("change", { bubbles: true }))`, 90, "c25"],
    ]) {
      await tab.evaluate(`(() => { const n = document.getElementById("n"); const c = document.getElementById("c"); ${code}; })(); true`);
      await next(tab);
      await shows(tab, check, `509 scroll field, set by ${how}`, "n", n);
      await shows(tab, check, `509 scroll field, set by ${how}`, "c", c);
    }
    await log(tab);
    await focus(tab, "o");
    await tab.press("PageUp");
    await tab.clickOn("#reset");
    await next(tab);
    await shows(tab, check, "509 scroll field, form reset", "n", 50);
    await shows(tab, check, "509 scroll field, form reset", "c", "c12");
    await shows(tab, check, "509 scroll field, reset of a field outside its form", "o", 50);
    await log(tab);
    await tab.evaluate(`document.getElementById("form").addEventListener("reset", (e) => e.preventDefault()); document.getElementById("n").value = "3"; true`);
    await tab.clickOn("#reset");
    await next(tab);
    await shows(tab, check, "509 scroll field, a stopped reset", "n", 3);
    // The server writes the value in place.
    await tab.evaluate(`document.getElementById("o").setAttribute("value", "22"); true`);
    await next(tab);
    await shows(tab, check, "509 scroll field, the value attribute", "o", 22);
    await tab.evaluate(`document.querySelectorAll("#c option")[6].setAttribute("selected", ""); document.querySelectorAll("#c option")[12].removeAttribute("selected"); document.getElementById("form").reset; true`);
    await tab.evaluate(`document.getElementById("n").max = "20"; true`);
    await next(tab);
    const small = await at(tab, "n");
    check("509 scroll field, max changed: the rows follow", small.rows === 21 && small.last === "20", `${small.rows}, ${small.last}`);
    await tab.evaluate(`document.getElementById("n").setAttribute("min", "-5"); document.getElementById("n").step = "5"; document.getElementById("n").value = "15"; true`);
    await next(tab);
    const fives = await at(tab, "n");
    check("509 scroll field, min and step changed", fives.rows === 6 && fives.first === "-5" && fives.last === "20", `${fives.rows}, ${fives.first}..${fives.last}`);
    await shows(tab, check, "509 scroll field, min and step changed", "n", 15);
    await tab.evaluate(`document.getElementById("n").max = "5000"; true`);
    await next(tab);
    check("509 scroll field, more than 201 values: no column", !(await at(tab, "n")).column);
    await tab.evaluate(`document.getElementById("n").max = "20"; true`);
    await next(tab);
    await shows(tab, check, "509 scroll field, the column is back", "n", 15);
    await tab.evaluate(`(() => { const c = document.getElementById("c"); c.replaceChildren(...["x", "y", "z"].map((v) => new Option("Town " + v, v))); c.value = "y"; })(); true`);
    await next(tab);
    const towns = await at(tab, "c");
    check("509 scroll field, choices replaced: the rows follow", towns.rows === 3 && towns.last === "z", `${towns.rows}, ${towns.last}`);
    await shows(tab, check, "509 scroll field, choices replaced", "c", "y");
  });

  task("scroll field, customized built-in elements", async (tab, check) => {
    await open(tab, page("ltr", number("n").replace("<input ", '<input is="x-number" ') + choice("c").replace("<select ", '<select is="x-select" ')));
    await tab.evaluate(`customElements.define("x-number", class extends HTMLInputElement {}, { extends: "input" });
      customElements.define("x-select", class extends HTMLSelectElement {}, { extends: "select" }); true`);
    check("509 scroll field, customized: the controls are upgraded (control)", await tab.evaluate(`document.getElementById("n").constructor !== HTMLInputElement && document.getElementById("c").constructor !== HTMLSelectElement`));
    await log(tab);
    await tab.clickOn("#n-inc");
    await next(tab);
    await events(tab, check, "509 scroll field, customized input", "n", 51);
    await tab.clickOn("#c-inc");
    await next(tab);
    await events(tab, check, "509 scroll field, customized select", "c", "c13");
  });

  task("scroll field, replaced by the server", async (tab, check) => {
    await open(tab, page("ltr", number("n") + number("m")));
    // A new element.
    await tab.evaluate(`document.getElementById("n-box").replaceWith(document.createRange().createContextualFragment(${JSON.stringify(number("n", { value: 33 }))})); true`);
    await next(tab);
    await shows(tab, check, "509 scroll field, a new element", "n", 33);
    // The same element with new content.
    await tab.evaluate(`(() => { const t = document.createElement("template"); t.innerHTML = ${JSON.stringify(number("m", { value: 66 }))}; document.querySelector("#m-box surface-scroll-field").replaceChildren(...t.content.querySelector("surface-scroll-field").childNodes); })(); true`);
    await next(tab);
    await shows(tab, check, "509 scroll field, new content", "m", 66);
    await log(tab);
    await tab.clickOn("#m-inc");
    await next(tab);
    await events(tab, check, "509 scroll field, new content works", "m", 67);
    // Moved in the page.
    await tab.evaluate(`document.querySelector(".sf-page").append(document.getElementById("n-box")); true`);
    await next(tab);
    await shows(tab, check, "509 scroll field, moved", "n", 33);
    await tab.clickOn("#n-inc");
    await next(tab);
    await events(tab, check, "509 scroll field, moved: listeners once", "n", 34);
  });

  task("scroll field, shown later", async (tab, check) => {
    const dialog = `<surface-dialog data-sm-dialog-id="sfd"><dialog class="sm-dialog" id="sfd"><div class="sm-dialog__surface"><div class="sm-dialog__content">${number("in")}${"<p>Text</p>".repeat(40)}${number("low", { value: 80 })}</div></div></dialog></surface-dialog>`;
    await open(tab, `<div class="sf-flow">${dialog}<div class="sf-gone" id="gone">${number("g")}${choice("gc")}</div><div hidden id="panel">${number("h", { value: 20 })}</div>${"<p>Line</p>".repeat(60)}${number("far", { value: 70 })}</div>`);
    check("509 scroll field: the upgrade does not scroll the page", (await tab.evaluate("scrollY")) === 0, `${await tab.evaluate("scrollY")}`);
    await tab.evaluate(`document.getElementById("gone").classList.remove("sf-gone"); document.getElementById("panel").hidden = false; true`);
    await rest(tab);
    await shows(tab, check, "509 scroll field, shown later", "g", 50);
    await shows(tab, check, "509 scroll field, shown later", "gc", "c12");
    await shows(tab, check, "509 scroll field, shown later", "h", 20);
    await tab.evaluate(`document.getElementById("g").value = "9"; document.getElementById("gone").classList.add("sf-gone"); true`);
    await tab.frame();
    await tab.evaluate(`document.getElementById("g").value = "64"; document.getElementById("gone").classList.remove("sf-gone"); true`);
    await rest(tab);
    await shows(tab, check, "509 scroll field, set while hidden", "g", 64);
    await tab.evaluate(`document.getElementById("sfd").showModal(); true`);
    await rest(tab);
    await shows(tab, check, "509 scroll field, in a dialog", "in", 50);
    await shows(tab, check, "509 scroll field, in a dialog", "low", 80);
    check("509 scroll field: the dialog is not scrolled to a field", (await tab.evaluate(`document.querySelector(".sm-dialog__content").scrollTop`)) === 0);
    check("509 scroll field: nothing was fired", (await log(tab)) === "");
    // The end of a column in a modal does not move the page or the dialog.
    await tab.evaluate(`document.getElementById("in").value = "100"; true`);
    await rest(tab);
    await wheel(tab, "in", 300);
    await swipe(tab, await middleOf(tab, "in"), -100);
    await rest(tab);
    const moved = await tab.evaluate(`[scrollY, document.querySelector(".sm-dialog__content").scrollTop].join()`);
    check("509 scroll field, the end of a column in a modal: nothing moves", moved === "0,0", moved);
  });

  task("scroll field, sizes and density", async (tab, check) => {
    await size(tab, 1280, 1600);
    const cases = [];
    for (const s of ["small", "medium", "large"]) for (const d of [undefined, -1, -2, -3]) cases.push(`${s}${d ?? 0}`);
    await open(tab, page("ltr", ["small", "medium", "large"].flatMap((s) => [undefined, -1, -2, -3].map((d) => number(`${s}${d ?? 0}`, { size: s, density: d }))).join("")));
    for (const id of cases) await shows(tab, check, `509 scroll field, ${id}`, id, 50);
    const rows = await tab.evaluate(`(() => { const c = document.querySelector(".sm-scroll-field__wheel"); return c.clientHeight / c.children[0].getBoundingClientRect().height; })()`);
    check("509 scroll field: the column is three rows high", Math.abs(rows - 3) < 0.05, `${rows}`);
    await restore(tab);
  });

  for (const [what, scale, cls] of [["device pixel ratio 2", 2, "sf-page"], ["zoom 1.25", 1, "sf-page sf-zoom"]]) {
    task(`scroll field, ${what}`, async (tab, check) => {
      await size(tab, 390, 800, scale);
      await open(tab, page("ltr", number("n") + choice("c"), cls));
      for (const [id, value] of [["n", 50], ["c", "c12"]]) await shows(tab, check, `509 scroll field, ${what}, ${id}`, id, value);
      await wheel(tab, "n", 112);
      await rest(tab);
      const p = await at(tab, "n");
      check(`509 scroll field, ${what}: the wheel selects`, Number(p.value) > 50, p.value);
      await shows(tab, check, `509 scroll field, ${what}, wheel`, "n", p.value);
      await events(tab, check, `509 scroll field, ${what}, wheel`, "n", p.value);
      await restore(tab);
    });
  }

  task("scroll field, reduced motion", async (tab, check) => {
    await open(tab, page("ltr", number("n")));
    await tab.evaluate(`window.ways = []; const real = Element.prototype.scrollTo; Element.prototype.scrollTo = function (o) { window.ways.push(o.behavior); return real.call(this, o); }; true`);
    const ways = () => tab.evaluate(`[...new Set(window.ways.splice(0))].join()`);
    await clickRow(tab, "n", 51);
    const moving = await ways();
    check("509 scroll field: a click moves smoothly (control)", moving.includes("smooth"), moving);
    await tab.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
    await clickRow(tab, "n", 52);
    await tab.clickOn("#n-inc");
    await rest(tab);
    await focus(tab, "n");
    await tab.press("PageUp");
    await drag(tab, await middleOf(tab, "n"), -70);
    await rest(tab);
    const still = await ways();
    check("509 scroll field, reduced motion: each move is at once", still !== "" && !still.includes("smooth"), still);
    await tab.send("Emulation.setEmulatedMedia", { features: [] });
  });

  task("scroll field, without the script and a late one", async (tab, check) => {
    await open(tab, `<div class="sf-flow">${number("n")}${choice("c")}</div>`, { script: false });
    const shown = () =>
      tab.evaluate(`[...document.querySelectorAll(".sm-scroll-field__wheel, .sm-scroll-field__step")].filter((e) => getComputedStyle(e).display !== "none").length`);
    check("509 scroll field without the script: no column and no step buttons", (await shown()) === 0, `${await shown()}`);
    await focus(tab, "n");
    await tab.press("ArrowUp");
    check("509 scroll field without the script: the input works", (await at(tab, "n")).value === "51");
    await tab.evaluate(`import("/elements.js").then(() => true)`);
    await rest(tab);
    check("509 scroll field, late script: column and buttons", (await shown()) === 6, `${await shown()}`);
    await shows(tab, check, "509 scroll field, late script", "n", 51);
    await shows(tab, check, "509 scroll field, late script", "c", "c12");
  });

  // React defines `value` on the node, and its `onChange` runs for an `input`
  // or a `change` only when the value differs from what that setter last saw.
  const TRACKER = `(() => { window.heard = []; const node = document.getElementById("n");
    const real = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value"); let seen = node.value;
    Object.defineProperty(node, "value", { configurable: true,
      get() { return real.get.call(this); }, set(v) { seen = String(v); real.set.call(this, v); } });
    for (const type of ["input", "change"]) document.addEventListener(type, () => {
      if (node.value !== seen) { seen = node.value; window.heard.push(seen); } }, true);
  })(); true`;
  for (const when of ["before", "after"]) {
    task(`scroll field, a value tracker mounted ${when} the element`, async (tab, check) => {
      await tab.open("plain", page("ltr", number("n")), { script: false });
      if (when === "before") await tab.evaluate(TRACKER);
      await tab.evaluate(`import("/elements.js").then(() => true)`);
      await next(tab);
      if (when === "after") await tab.evaluate(TRACKER);
      const heard = async (how) => {
        const value = (await at(tab, "n")).value;
        const got = await tab.evaluate(`window.heard.splice(0).join()`);
        check(`509 scroll field, tracker ${when}: ${how} is heard once`, got === value, `"${got}", value ${value}`);
      };
      await tab.clickOn("#n-inc");
      await next(tab);
      await heard("a step button");
      await clickRow(tab, "n", 52);
      await heard("a row");
      await focus(tab, "n");
      await tab.press("PageUp");
      await next(tab);
      await heard("PageUp");
      await wheel(tab, "n", 112);
      await rest(tab);
      await heard("the wheel");
    });
  }

  task("scroll field, a control that cannot be wrapped", async (tab, check) => {
    await tab.open("plain", page("ltr", number("frozen") + number("own")), { script: false });
    await tab.evaluate(`window.errors = []; window.onerror = (m) => { window.errors.push(String(m)); };
      Object.freeze(document.getElementById("frozen"));
      const own = document.getElementById("own"); const real = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
      Object.defineProperty(own, "value", { configurable: false, get() { return real.get.call(this); }, set(v) { real.set.call(this, v); } }); true`);
    await tab.evaluate(`import("/elements.js").then(() => true)`);
    await next(tab);
    await record(tab);
    for (const id of ["frozen", "own"]) {
      await shows(tab, check, `509 scroll field, ${id} control`, id, 50);
      await clickRow(tab, id, 51);
      await shows(tab, check, `509 scroll field, ${id} control, a row`, id, 51);
      await events(tab, check, `509 scroll field, ${id} control, a row`, id, 51);
    }
    const errors = await tab.evaluate(`window.errors.concat(window.problems || []).join("; ")`);
    check("509 scroll field, a control that cannot be wrapped: no error", errors === "", errors);
  });

  task("scroll field, many writes of a script", async (tab, check) => {
    await open(tab, page("ltr", number("n")));
    // Each sync toggles the class of each row, so the calls count the syncs.
    const rows = 101;
    await tab.evaluate(`window.toggles = 0; const real = DOMTokenList.prototype.toggle;
      DOMTokenList.prototype.toggle = function (...a) { window.toggles += 1; return real.apply(this, a); }; true`);
    const toggles = await tab.evaluate(`(async () => { const n = document.getElementById("n");
      for (let i = 0; i < 2000; i += 1) n.value = String(i % 101);
      await null; await null; return window.toggles; })()`);
    check("509 scroll field, 2000 writes in one task: the column follows once", toggles <= rows, `${toggles} rows marked`);
    await next(tab);
    await shows(tab, check, "509 scroll field, the last write", "n", 1999 % 101);
    // Gone before the microtask: nothing runs.
    const after = await tab.evaluate(`(async () => { const n = document.getElementById("n"); window.toggles = 0;
      n.value = "7"; n.closest("surface-scroll-field").remove(); await null; await null; return window.toggles; })()`);
    check("509 scroll field, removed after a write: nothing runs", after === 0, `${after}`);
  });

  task("scroll field, choices with the same value", async (tab, check) => {
    await open(tab, page("ltr", choice("c", { selected: 2, count: 6 })));
    await tab.evaluate(`document.querySelectorAll("#c option")[3].value = "c1"; true`);
    const index = () => tab.evaluate(`document.getElementById("c").selectedIndex`);
    const row = async (n) => {
      await tab.clickOn(`#c-box li:nth-child(${n + 1})`);
      await next(tab);
    };
    await row(3);
    check("509 scroll field, same value: a click picks its own row", (await index()) === 3, `${await index()}`);
    check("509 scroll field, same value: events", (await log(tab)) === "input c c1, change c c1");
    await row(2);
    await log(tab);
    await row(1);
    check("509 scroll field, same value: the other row is a change", (await index()) === 1 && (await log(tab)) === "input c c1, change c c1", `${await index()}`);
    await tab.clickOn("#c-inc");
    await next(tab);
    await tab.clickOn("#c-inc");
    await next(tab);
    check("509 scroll field, same value: the step button moves by rows", (await index()) === 3, `${await index()}`);
  });

  task("scroll field, hidden while it scrolls", async (tab, check) => {
    await open(tab, page("ltr", number("n")));
    await wheel(tab, "n", 112);
    // Hidden before the scroll settled, and shown again before that time.
    await tab.evaluate(`new Promise((r) => { const box = document.getElementById("n-box"); box.classList.add("sf-gone");
      requestAnimationFrame(() => requestAnimationFrame(() => { box.classList.remove("sf-gone"); r(true); })); })`);
    await rest(tab);
    const p = await at(tab, "n");
    await shows(tab, check, "509 scroll field, hidden while it scrolls", "n", p.value);
    await events(tab, check, "509 scroll field, hidden while it scrolls: no pick", "n", null);
  });

  task("scroll field, a press at the edge dragged out", async (tab, check) => {
    await open(tab, page("ltr", number("n")));
    const box = await tab.evaluate(`(() => { const r = document.querySelector("#n-box .sm-scroll-field__wheel").getBoundingClientRect(); return [r.x + r.width / 2, r.y]; })()`);
    // 3 px inside the upper edge, then up and out.
    await drag(tab, [box[0], box[1] + 3], -120);
    await rest(tab);
    const p = await at(tab, "n");
    check("509 scroll field, dragged out from the edge: a new value", Number(p.value) > 50, p.value);
    await shows(tab, check, "509 scroll field, dragged out from the edge", "n", p.value);
    await events(tab, check, "509 scroll field, dragged out from the edge", "n", p.value);
    // A press at the edge without a drag still clicks its row.
    await tab.clickAt(box[0], box[1] + 3);
    await next(tab);
    const row = Number(p.value) - 1;
    await events(tab, check, "509 scroll field, a click at the edge", "n", row);
  });

  task("scroll field, 20 fields of 201 values", async (tab, check) => {
    const many = Array.from({ length: 20 }, (_, i) => number(`f${i}`, { max: 200, value: 10 * i })).join("");
    await tab.open("plain", page("ltr", many), { script: false });
    const upgrade = await tab.evaluate(`(async () => { const frame = () => new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
      await frame(); const from = performance.now(); (() => { ${js}\n })(); const sync = performance.now() - from;
      await frame(); await frame(); return [sync, performance.now() - from]; })()`);
    await record(tab);
    for (const i of [0, 7, 19]) await shows(tab, check, `509 scroll field, 20 fields, f${i}`, `f${i}`, 10 * i);
    // Layout and script time of one scroll, from Chrome.
    await tab.send("Performance.enable");
    const busy = async () => {
      const { result } = await tab.send("Performance.getMetrics");
      const of = (name) => result.metrics.find((m) => m.name === name).value * 1000;
      return { script: of("ScriptDuration"), layout: of("LayoutDuration") + of("RecalcStyleDuration") };
    };
    const before = await busy();
    await wheel(tab, "f1", 56);
    await rest(tab);
    const after = await busy();
    const cost = `upgrade ${upgrade[0].toFixed(0)} ms in the script, ${upgrade[1].toFixed(0)} ms to paint; one scroll ${(after.script - before.script).toFixed(1)} ms script, ${(after.layout - before.layout).toFixed(1)} ms layout and style`;
    check("509 scroll field, 20 fields of 201 values: the cost is small", upgrade[1] < 1500 && after.script - before.script < 100, cost);
    console.log(`scroll field cost: ${cost}`);
    await events(tab, check, "509 scroll field, 20 fields, one scroll", "f1", (await at(tab, "f1")).value);
  });
};
