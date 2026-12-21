// The value bubble of an HTML slider and its spoken value (issue 509), with
// real mouse, key and touch input. The tasks run with those of page-lock.mjs,
// on its pages with a strict content security policy.
import { sleep } from "./cdp.mjs";

const LONG = "{value} gigabytes of the shared disk are in use";
const SIZES = ["extra-small", "small", "medium", "large", "extra-large"];
/** The width of the handle. */
const HANDLE = 4;

/** The classes of the cases. A page with a strict CSP has no style attribute. */
export const SLIDER_PAGE_CSS = `
.sl-page { position: absolute; top: 0; left: 0; right: 0; padding: 8px 16px; display: grid; gap: 44px 16px; }
.sl-page > :first-child { margin-block-start: 40px; }
.sl-narrow { inline-size: 160px; }
.sl-row { display: flex; gap: 16px; }
.sl-shrink { display: inline-block; }
.sl-flex { display: flex; inline-size: 300px; }
.sl-200 { flex: none; inline-size: 200px; }
.sl-auto, .sl-minmax, .sl-min { display: grid; inline-size: 300px; }
.sl-auto { grid-template-columns: auto 200px; }
.sl-minmax { grid-template-columns: minmax(auto, 1fr) 200px; }
.sl-min { grid-template-columns: min-content 200px; }
`;

/** A slider, as the Rust builder writes it. */
const slider = (id, { min = 0, max = 100, value = 40, step, size = "small", text, format, icons = false, cls = "", extra = "", bare = false } = {}) => {
  const spoken = format ? format.replaceAll("{value}", String(value)) : text;
  const attr = (name, v) => (v === undefined ? "" : ` ${name}="${v}"`);
  const icon = (side) => (icons ? `<span class="sm-slider__icon sm-slider__icon--${side}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 4h16v16H4z"></path></svg></span>` : "");
  const host = `<surface-slider class="sm-slider-host"><div class="sm-slider sm-slider--${size}${step ? " sm-slider--discrete" : ""}"><label class="sm-slider__label" for="${id}">Volume</label><div class="sm-slider__control">${icon("leading")}<div class="sm-slider__track-wrap"><input id="${id}" class="sm-slider__input" type="range" name="${id}" min="${min}" max="${max}" value="${value}"${attr("step", step)}${attr("aria-valuetext", spoken)}${attr("data-sm-value-format", format)}${extra}><output class="sm-slider__bubble" for="${id}" aria-hidden="true">${spoken ?? value}</output></div>${icon("trailing")}</div></div></surface-slider>`;
  return bare ? host : `<div class="${cls}">${host}</div>`;
};
const page = (dir, body) => `<div class="sl-page" dir="${dir}">${body}</div>`;

export const sliderTasks = ({ task }) => {
  const size = (tab, width, height = 800) =>
    tab.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  const restore = (tab) => tab.send("Emulation.clearDeviceMetricsOverride");
  /** The bubble, its track and where the handle is for the value. */
  const at = (tab, id) =>
    tab.evaluate(`(() => { const input = document.getElementById("${id}"); const wrap = input.parentElement;
      const bubble = wrap.querySelector(".sm-slider__bubble"); const b = bubble.getBoundingClientRect();
      const i = input.getBoundingClientRect(); const t = wrap.getBoundingClientRect();
      const min = Number(input.min); const ratio = (Number(input.value) - min) / (Number(input.max) - min);
      const c = ratio * (i.width - ${HANDLE}) + ${HANDLE / 2};
      const handle = input.matches(":dir(rtl)") ? i.right - c : i.left + c;
      const wanted = Math.min(t.right - b.width / 2, Math.max(t.left + b.width / 2, handle));
      const de = document.documentElement; const n = (v) => Math.round(v * 100) / 100;
      return { value: input.value, text: bubble.textContent, spoken: input.getAttribute("aria-valuetext"),
        center: n(b.left + b.width / 2), wanted: n(wanted), left: n(b.left), right: n(b.right), height: n(b.height),
        trackLeft: n(t.left), trackRight: n(t.right), trackWidth: n(t.width), inputLeft: n(i.left), inputRight: n(i.right),
        display: getComputedStyle(bubble).display, sideways: de.scrollWidth - de.clientWidth }; })()`);
  const placed = (check, name, p) => {
    check(`${name}: over the handle`, p.display !== "none" && Math.abs(p.center - p.wanted) <= 1, `center ${p.center}, wanted ${p.wanted}, value ${p.value}`);
    check(`${name}: inside the track`, p.left >= p.trackLeft - 0.5 && p.right <= p.trackRight + 0.5, `${p.left}..${p.right} in ${p.trackLeft}..${p.trackRight}`);
    check(`${name}: no sideways scroll`, p.sideways <= 0, `${p.sideways}`);
  };
  const focus = (tab, id) => tab.evaluate(`document.getElementById("${id}").focus(); true`);
  /**
   * What a screen reader reads, by the rule of ARIA: `aria-valuetext`, else the
   * value in the accessibility tree. The tree of Chrome DevTools does not
   * report `aria-valuetext`, also not on a `role="slider"` element.
   */
  const heard = async (tab, id) => {
    const { result } = await tab.send("Runtime.evaluate", { expression: `document.getElementById("${id}")` });
    const tree = await tab.send("Accessibility.getPartialAXTree", { objectId: result.result.objectId, fetchRelatives: false });
    const node = tree.result.nodes[0];
    const text = await tab.evaluate(`document.getElementById("${id}").getAttribute("aria-valuetext")`);
    return text ?? String(node.value?.value);
  };
  /** The bubble and the spoken value, together. */
  const says = async (tab, check, name, id, bubble, spoken = bubble) => {
    await sleep(20);
    const p = await at(tab, id);
    const ax = await heard(tab, id);
    check(`${name}: the bubble`, p.text === bubble, `"${p.text}", expected "${bubble}"`);
    check(`${name}: spoken`, ax === spoken, `"${ax}", expected "${spoken}"`);
  };
  const press = async (tab, ...keys) => {
    for (const key of keys) await tab.press(key);
  };

  for (const width of [1280, 390]) {
    for (const dir of ["ltr", "rtl"]) {
      task(`slider bubble, ${width}, ${dir}`, async (tab, check) => {
        await size(tab, width, 1600);
        const sizes = SIZES.map((s) => slider(`z-${s}`, { size: s, value: 35 })).join("");
        const ranges =
          slider("neg", { min: -50, max: 50, value: -20 }) +
          slider("dec", { min: -1, max: 1, value: -0.3, step: 0.1 }) +
          slider("stp", { min: 10, max: 60, value: 35, step: 5 }) +
          slider("ico", { value: 0, icons: true }) +
          slider("nar", { value: 40, format: LONG, cls: "sl-narrow" });
        await tab.open("plain", page(dir, sizes + ranges));
        const name = `509 slider ${width} ${dir}`;
        // The value of the server, before any input.
        for (const id of [...SIZES.map((s) => `z-${s}`), "neg", "dec", "stp", "ico", "nar"]) placed(check, `${name}, ${id}, server value`, await at(tab, id));
        for (const id of ["z-extra-small", "z-extra-large", "neg", "dec", "stp", "ico", "nar"]) {
          await focus(tab, id);
          for (const key of ["Home", "End"]) {
            await tab.press(key);
            placed(check, `${name}, ${id}, ${key}`, await at(tab, id));
          }
          await press(tab, "Home", "PageUp", "PageUp", "PageUp", dir === "rtl" ? "ArrowLeft" : "ArrowRight");
          placed(check, `${name}, ${id}, a step`, await at(tab, id));
        }
        await restore(tab);
      });

      task(`slider bubble mouse, ${width}, ${dir}`, async (tab, check) => {
        await size(tab, width);
        await tab.open("plain", page(dir, slider("m")));
        const start = await at(tab, "m");
        const y = (await tab.center("#m"))[1];
        const points = [0.5, 0.02, 0.98, 0.2].map((f) => start.inputLeft + f * (start.inputRight - start.inputLeft));
        await tab.mouse("mousePressed", points[0], y, { button: "left", buttons: 1, clickCount: 1 });
        for (const [n, x] of points.entries()) {
          await tab.mouse("mouseMoved", x, y, { button: "left", buttons: 1 });
          await tab.frame();
          const p = await at(tab, "m");
          const name = `509 slider ${width} ${dir}, mouse drag ${n}`;
          placed(check, name, p);
          const step = (p.inputRight - p.inputLeft) / 100;
          const inner = Math.min(p.right - p.left, p.trackWidth) / 2;
          if (x - inner > p.trackLeft && x + inner < p.trackRight) {
            check(`${name}: under the pointer`, Math.abs(p.center - x) <= step / 2 + 3, `center ${p.center}, pointer ${x}`);
          }
          check(`${name}: the text is the value`, p.text === p.value, `${p.text} vs ${p.value}`);
        }
        await tab.mouse("mouseReleased", points.at(-1), y, { button: "left", clickCount: 1 });
        await restore(tab);
      });
    }
  }

  task("slider bubble, touch", async (tab, check) => {
    await size(tab, 390);
    await tab.open("plain", page("ltr", slider("t", { value: 10, format: "{value} %" })));
    const start = await at(tab, "t");
    const y = (await tab.center("#t"))[1];
    const x = (f) => Math.round(start.inputLeft + f * (start.inputRight - start.inputLeft));
    const touch = (type, f) => tab.send("Input.dispatchTouchEvent", { type, touchPoints: f === null ? [] : [{ x: x(f), y: Math.round(y) }] });
    await touch("touchStart", 0.1);
    for (const f of [0.3, 0.5, 0.8]) {
      await touch("touchMove", f);
      await tab.frame();
    }
    const p = await at(tab, "t");
    check("509 slider touch: the finger moves the handle (control)", Number(p.value) > 60, p.value);
    placed(check, "509 slider touch, dragging", p);
    await says(tab, check, "509 slider touch, dragging", "t", `${p.value} %`);
    await touch("touchEnd", null);
    await restore(tab);
  });

  task("slider bubble, resize and width", async (tab, check) => {
    await size(tab, 1280);
    await tab.open("plain", page("ltr", slider("a", { value: 100, format: LONG }) + slider("b", { value: 70 }) + `<div class="sl-row">${slider("row", { value: 100 })}</div><div><div class="sl-shrink">${slider("sh", { value: 0 })}</div></div>`));
    await focus(tab, "a");
    for (const width of [1280, 390, 320, 1280]) {
      await size(tab, width);
      await tab.frame();
      for (const id of ["a", "b"]) placed(check, `509 slider resize to ${width}, ${id}`, await at(tab, id));
    }
    // A parent that shrinks to its content keeps a track of the native width.
    for (const id of ["row", "sh"]) {
      const p = await at(tab, id);
      check(`509 slider in a shrink-to-fit parent, ${id}: the track keeps its width`, p.trackWidth >= 128, `${p.trackWidth}`);
      placed(check, `509 slider in a shrink-to-fit parent, ${id}`, p);
    }
    await restore(tab);
  });

  // A row narrower than the native width of a range: the slider takes what the
  // row leaves, as before the bubble. The row is 300 px, its other part 200 px.
  task("slider in a narrow row", async (tab, check) => {
    const beside = `<div class="sl-200">x</div>`;
    const row = (cls, id, bare = true) => `<div class="${cls}" id="${id}-box">${slider(id, { bare })}${beside}</div>`;
    const nested = `<div class="sl-flex" id="deep-box"><div><div>${slider("deep", {})}</div></div>${beside}</div>`;
    await tab.open("plain", page("ltr", row("sl-flex", "flex") + row("sl-auto", "auto") + row("sl-minmax", "minmax") + row("sl-flex", "wrap", false) + nested + row("sl-min", "min") + `<div><div class="sl-shrink">${slider("fit", { bare: true })}</div></div>` + slider("gap", { icons: true })));
    const width = (id) => tab.evaluate(`(() => { const e = document.getElementById("${id}").closest(".sm-slider"); const box = document.getElementById("${id}-box"); return { slider: Math.round(e.getBoundingClientRect().width * 100) / 100, over: box ? box.scrollWidth - box.clientWidth : 0 }; })()`);
    for (const id of ["flex", "auto", "minmax", "wrap", "deep"]) {
      const w = await width(id);
      check(`509 slider narrow row, ${id}: takes what is left`, Math.abs(w.slider - 100) <= 0.5, `${w.slider}`);
      check(`509 slider narrow row, ${id}: the row does not overflow`, w.over <= 0, `${w.over}`);
      placed(check, `509 slider narrow row, ${id}`, await at(tab, id));
    }
    // As wide as the label, as before.
    const min = await width("min");
    check("509 slider in a min-content column: as wide as its label", min.slider >= 40 && min.slider < 100, `${min.slider}`);
    const fit = await width("fit");
    check("509 slider in a parent that shrinks to it: the native width", Math.abs(fit.slider - 129) <= 0.5, `${fit.slider}`);
    const gaps = await tab.evaluate(`(() => { const c = document.getElementById("gap").closest(".sm-slider__control"); const [a, t, b] = [...c.children].map((e) => e.getBoundingClientRect()); const o = c.getBoundingClientRect(); return [a.left - o.left, t.left - a.right, b.left - t.right, o.right - b.right].map(Math.round).join(); })()`);
    check("509 slider with icons: 12 px between icon and track", gaps === "0,12,12,0", gaps);
  });

  // The server's text is of the value that the browser shows. The Rust test
  // slider_bubble_509 has the same table: [min, max, step, value, shown].
  const steps = [[0, 100, 5, 42, "40"], [0, 100, 5, 42.5, "45"], [10, 60, 20, 45, "50"], [0, 100, 30, 100, "90"], [-1, 1, 0.1, -0.35, "-0.3"], [0, 1, 0.1, 0.3, "0.3"], [-2, 2, undefined, -0.5, "0"], [0.5, 10, undefined, 3, "3.5"]];
  task("slider value at a step, as the browser", async (tab, check) => {
    await tab.open("plain", page("ltr", steps.map(([min, max, step, value], n) => slider(`st${n}`, { min, max, step, value })).join("")), { script: false });
    for (const [n, [min, max, step, value, shown]] of steps.entries()) {
      const got = await tab.evaluate(`document.getElementById("st${n}").value`);
      check(`509 slider step ${min}..${max} by ${step ?? 1} at ${value}`, got === shown, `browser ${got}, server ${shown}`);
    }
  });

  task("slider spoken value, value_text", async (tab, check) => {
    await tab.open("plain", page("ltr", slider("v", { value: 20, step: 20, text: "20 percent" }) + slider("s", { value: 42, step: 5, text: "42 percent" })));
    await says(tab, check, "509 slider value_text, at the start", "v", "20 percent");
    await focus(tab, "v");
    await tab.press("End");
    await says(tab, check, "509 slider value_text, at another value", "v", "100");
    check("509 slider value_text: the old text is removed", (await at(tab, "v")).spoken === null);
    await press(tab, "Home", "ArrowRight");
    await says(tab, check, "509 slider value_text, back at the server value", "v", "20 percent");
    // The browser moved 42 to a step, so the text of the server is not of this value.
    await says(tab, check, "509 slider value_text, a server value between steps", "s", "40");
  });

  task("slider spoken value, value_format", async (tab, check) => {
    await tab.open("plain", page("ltr", slider("f", { min: -1, max: 1, value: 0.5, step: 0.1, format: "{value} of {value} $&" }) + slider("bad", { value: 20, text: "twenty", extra: ` data-sm-value-format="percent"` })));
    await says(tab, check, "509 slider format, at the start", "f", "0.5 of 0.5 $&");
    await focus(tab, "f");
    await tab.press("Home");
    await says(tab, check, "509 slider format, lowest", "f", "-1 of -1 $&");
    await press(tab, "ArrowRight", "ArrowRight", "ArrowRight");
    await says(tab, check, "509 slider format, a decimal step", "f", "-0.7 of -0.7 $&");
    await focus(tab, "bad");
    await tab.press("End");
    await says(tab, check, "509 slider format without a placeholder is ignored", "bad", "100");
  });

  // The text of the application: a listener on the input, and one on the document.
  for (const where of [`document.getElementById("v")`, "document"]) {
    for (const format of [undefined, "{value} %"]) {
      const name = `509 slider application text, on ${where === "document" ? "the document" : "the input"}${format ? ", with a format" : ""}`;
      task(name.slice(4), async (tab, check) => {
        await tab.open("plain", page("ltr", slider("v", { value: 20, step: 20, format })));
        await tab.evaluate(`${where}.addEventListener("input", (e) => { if (e.target.value !== "60") e.target.setAttribute("aria-valuetext", "level " + e.target.value); }); true`);
        await focus(tab, "v");
        await tab.press("ArrowRight");
        const attribute = async (what, expected) => {
          const got = (await at(tab, "v")).spoken;
          check(`${name}, ${what}: aria-valuetext`, got === expected, `${got}, expected ${expected}`);
        };
        await says(tab, check, `${name}, kept`, "v", "level 40");
        await attribute("kept", "level 40");
        await tab.press("ArrowRight");
        await says(tab, check, `${name}, none for this value`, "v", format ? "60 %" : "60");
        await attribute("none for this value", format ? "60 %" : null);
        await tab.press("ArrowRight");
        await says(tab, check, `${name}, kept again`, "v", "level 80");
        await attribute("kept again", "level 80");
        await tab.evaluate(`document.getElementById("v").setAttribute("aria-valuetext", "loaded later"); true`);
        await says(tab, check, `${name}, written later`, "v", "loaded later");
        await attribute("written later", "loaded later");
      });
    }
  }

  task("slider spoken value, reset", async (tab, check) => {
    const reset = (id) => `<input type="reset" id="${id}" value="Reset">`;
    await tab.open("plain", page("ltr", `<form id="form">${slider("v", { value: 20, step: 20, text: "20 percent" })}${slider("f", { value: 30, format: "{value} %" })}${reset("r")}</form>${slider("o", { value: 50, extra: ` form="form"` })}`));
    for (const id of ["v", "f", "o"]) {
      await focus(tab, id);
      await tab.press("End");
    }
    await tab.clickOn("#r");
    await sleep(30);
    await says(tab, check, "509 slider reset, value_text", "v", "20 percent");
    await says(tab, check, "509 slider reset, format", "f", "30 %");
    await says(tab, check, "509 slider reset, a slider outside its form", "o", "50");
    for (const id of ["v", "f", "o"]) placed(check, `509 slider reset, ${id}`, await at(tab, id));
    // A reset that the application stops changes nothing.
    await focus(tab, "f");
    await tab.press("End");
    await tab.evaluate(`document.getElementById("form").addEventListener("reset", (e) => e.preventDefault()); document.getElementById("f").setAttribute("aria-valuetext", "full"); true`);
    await tab.clickOn("#r");
    await sleep(30);
    await says(tab, check, "509 slider reset that is stopped", "f", "full");
  });

  // A right-to-left page keeps the order of the text of the bubble.
  task("slider text order, rtl", async (tab, check) => {
    await tab.open("plain", page("rtl", slider("p", { value: 35, format: "{value} %" }) + slider("n", { min: -50, max: 50, value: -20 }) + slider("h", { value: 35, format: "\u05d0 {value} \u05d1" })));
    const x = (id, index) =>
      tab.evaluate(`(() => { const text = document.getElementById("${id}").nextElementSibling.firstChild; const range = document.createRange();
        const n = ${index} < 0 ? text.length + ${index} : ${index}; range.setStart(text, n); range.setEnd(text, n + 1); return range.getBoundingClientRect().left; })()`);
    check("509 slider rtl: a percent sign stays after the number", (await x("p", 0)) < (await x("p", -1)));
    check("509 slider rtl: a minus sign stays before the number", (await x("n", 0)) < (await x("n", -1)));
    check("509 slider rtl: a right-to-left text reads from the right", (await x("h", 0)) > (await x("h", -1)));
    for (const id of ["p", "n", "h"]) placed(check, `509 slider rtl text, ${id}`, await at(tab, id));
  });

  task("slider value set by script", async (tab, check) => {
    await tab.open("plain", page("ltr", slider("v", { value: 20, format: "{value} %" })));
    const before = await at(tab, "v");
    await tab.evaluate(`document.getElementById("v").value = "80"; true`);
    await sleep(30);
    const silent = await at(tab, "v");
    check("509 slider set by script: nothing changes without an event, as the fill", silent.text === before.text && silent.center === before.center, `${silent.text}, ${silent.center}`);
    await tab.evaluate(`document.getElementById("v").dispatchEvent(new Event("input", { bubbles: true })); true`);
    await says(tab, check, "509 slider set by script, then input", "v", "80 %");
    placed(check, "509 slider set by script, then input", await at(tab, "v"));
    // Moved in the page, the element mounts again and keeps the server's value.
    await tab.evaluate(`document.querySelector(".sl-page").append(document.querySelector("surface-slider").parentElement); true`);
    await says(tab, check, "509 slider moved in the page", "v", "80 %");
  });

  task("slider without the script, and a late one", async (tab, check) => {
    await tab.open("plain", page("ltr", slider("v", { value: 20, step: 20, text: "20 percent" })), { script: false });
    check("509 slider without the script: no bubble", (await at(tab, "v")).display === "none");
    await focus(tab, "v");
    await tab.press("End");
    check("509 slider without the script: the server's aria-valuetext stays", (await heard(tab, "v")) === "20 percent", await heard(tab, "v"));
    await tab.evaluate(`import("/elements.js").then(() => true)`);
    await tab.frame();
    await says(tab, check, "509 slider late script, moved before", "v", "100");
    placed(check, "509 slider late script", await at(tab, "v"));
    await press(tab, "Home", "ArrowRight");
    await says(tab, check, "509 slider late script, back", "v", "20 percent");
  });
};
