// Page script of the docs site. Every page reads without it.
import { defineSurfaceElements } from "./surface-elements.js";

defineSurfaceElements();

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => [...document.querySelectorAll(selector)];

// The state cards are pictures: out of the Tab order. An element of the library
// sets its own Tab stop when it starts, so call this after it.
const unstop = (root) => {
  for (const node of root.querySelectorAll("button, input, a, select, textarea, [tabindex]")) node.tabIndex = -1;
};
for (const picture of $$(".stc .stp")) unstop(picture);

// Copy buttons: data-copy names the element with the text.
for (const button of $$("[data-copy]")) {
  const label = button.querySelector("span");
  const text = label.textContent;
  button.disabled = false;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText($(button.dataset.copy).textContent);
      label.textContent = "Copied";
    } catch {
      label.textContent = "Copy failed";
    }
    setTimeout(() => (label.textContent = text), 1600);
  });
}

// Component overview: search and status filter.
if ($("#q")) {
  let status = "all";
  const apply = () => {
    const query = $("#q").value.trim().toLowerCase();
    let shown = 0;
    for (const group of $$(".grp-sec")) {
      let inGroup = 0;
      for (const row of group.querySelectorAll("li.fam")) {
        const match =
          (!query || row.dataset.name.includes(query)) &&
          (status === "all" || row.dataset.status.split(" ").includes(status));
        row.hidden = !match;
        inGroup += match;
      }
      group.hidden = !inGroup;
      group.querySelector(".gn-shown").textContent = inGroup;
      shown += inGroup;
    }
    $("#no-match").hidden = shown > 0;
    $("#shown").textContent = `Showing ${shown} of ${$$("li.fam").length} families.`;
  };
  $("#q").disabled = false;
  $("#q").addEventListener("input", apply);
  for (const button of $$("[data-filter]")) {
    button.disabled = false;
    button.addEventListener("click", () => {
      status = button.dataset.filter;
      for (const other of $$("[data-filter]")) other.setAttribute("aria-pressed", other === button);
      apply();
    });
  }
}

// Mounts a canvas app in `pane`, or shows why there is none.
async function canvas(pane, mount, ...args) {
  // The message is for a browser without WebGPU only. With an adapter, the
  // start failed for another reason, which is in the console.
  const show = async (error) => {
    const adapter = await navigator.gpu?.requestAdapter().catch(() => null);
    if (error) console[adapter ? "error" : "warn"](error);
    pane.dataset.gpu = adapter ? "failed" : "unavailable";
    pane.querySelector(".nogpu").hidden = Boolean(adapter);
    return false;
  };
  if (!navigator.gpu) return show();
  try {
    const module = await import(new URL(pane.dataset.wasm, document.baseURI));
    await module.default();
    return await new Promise((done) => {
      module[mount](...args, pane.querySelector("canvas"), (error) => {
        if (error) {
          done(show(error));
        } else {
          pane.dataset.gpu = "ready";
          done(module);
        }
      });
    });
  } catch (error) {
    return show(error);
  }
}

if ($("#home-gpu")) canvas($("#home-gpu"), "mount_home");

// The demos menu: Escape and a press outside close it.
const menu = $(".demos");
addEventListener("click", (event) => {
  if (menu && !menu.contains(event.target)) menu.open = false;
});
addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || !menu?.open) return;
  menu.open = false;
  menu.querySelector("summary").focus();
});

// A component page: one set of controls drives both versions.
const demo = $(".pg[data-family]");
if (demo) {
  const buttons = $$("[data-control]");
  // In the order of the page: the controls of the story, density and theme.
  const ids = [...new Set(buttons.map((button) => button.dataset.control))];
  const own = ids.filter((id) => id !== "density" && id !== "theme");
  const value = {};
  const index = {};
  const press = (button) => {
    const { control } = button.dataset;
    value[control] = button.dataset.value;
    index[control] = Number(button.dataset.index);
    for (const other of $$(`[data-control="${control}"]`)) other.setAttribute("aria-pressed", other === button);
  };
  const toggle = (button) => {
    const on = button.getAttribute("aria-pressed") !== "true";
    button.setAttribute("aria-pressed", on);
    index[button.dataset.control] = Number(on);
  };
  for (const button of buttons) {
    if ("toggle" in button.dataset) {
      index[button.dataset.control] = Number(button.getAttribute("aria-pressed") === "true");
    } else if (button.getAttribute("aria-pressed") === "true") {
      press(button);
    }
  }
  const values = () => own.map((id) => index[id]);

  let gpu = false;
  let code;
  // The canvas is as high as its content, which depends on the controls and
  // on its width.
  const send = () => {
    if (!gpu) return;
    const height = gpu.set_story(
      demo.dataset.family, Uint32Array.from(values()), index.density, value.theme === "dark",
      $("#gpu-canvas").clientWidth,
    );
    $("#gpu-pane").style.setProperty("--h", `${height}px`);
    // The panes of an overlay are as high as the scene asks.
    if (height) $(".pbody.ov")?.closest(".panes")?.style.setProperty("--ov", `${height}px`);
  };
  addEventListener("resize", send);

  const preview = $("#html-preview");
  // The HTML component of one set of values, with the chosen density.
  const sample = (set) => {
    const copy = $(`template[data-preview="${set.join("|")}"]`).content.cloneNode(true);
    const target = preview.dataset.density;
    // The attribute that the builder writes for a density.
    if (target && value.density !== "0") {
      copy.querySelector(target).setAttribute("data-sm-density", value.density);
      // The trigger of an overlay is outside the component.
      copy.querySelector(".ovtrig")?.setAttribute("data-sm-density", value.density);
    }
    return copy;
  };

  // The state cards: pictures, with their own IDs and out of the Tab order.
  const states = () => {
    $(".statesrow")?.classList.toggle("dark", value.theme === "dark");
    for (const card of $$(".stc")) {
      const set = values();
      for (const pair of card.dataset.set.split(" ").filter(Boolean)) {
        const [at, fixed] = pair.split(":").map(Number);
        set[at] = fixed;
      }
      const copy = sample(set);
      for (const name of ["id", "for", "aria-controls", "aria-labelledby", "aria-describedby"]) {
        for (const node of copy.querySelectorAll(`[${name}]`)) {
          node.setAttribute(name, node.getAttribute(name).split(" ").map((id) => `${id}-${card.dataset.state}`).join(" "));
        }
      }
      // Radio inputs with one name outside a form are one group.
      for (const node of copy.querySelectorAll('input[type="radio"][name]')) node.name += `-${card.dataset.state}`;
      const controls = copy.querySelectorAll("button, input, a, select, textarea, [tabindex]");
      if (card.dataset.class) controls[0]?.classList.add(card.dataset.class);
      if (card.dataset.value) {
        for (const node of copy.querySelectorAll("input")) {
          if (node.matches(fields)) node.setAttribute("value", card.dataset.value);
        }
      }
      card.querySelector(".stp").replaceChildren(copy);
      unstop(card.querySelector(".stp"));
      const width = card.querySelector(".stp").firstElementChild.firstElementChild.getBoundingClientRect().width;
      card.style.setProperty("--cw", `${Math.max(190, Math.ceil(width) + 40)}px`);
    }
  };

  // A new preview keeps the text that the reader typed. A field that still
  // shows its first value takes the value of the new preview.
  const fields = "input:not([type=checkbox], [type=radio], [type=hidden], [type=button], [type=submit], [type=reset], [type=file]), textarea";
  const typed = new Map();
  // It also keeps an item that the reader selected, such as a tab, when the
  // new preview has it and it is not off. Where more than one item can be
  // selected, it keeps an item that the reader deselected too.
  const selectedIds = () => [...preview.querySelectorAll('[aria-selected="true"][id]')].map((item) => item.id);
  const chosen = new Set();
  const cleared = new Set();
  const many = (item) => !!item.closest('[aria-multiselectable="true"]');
  let rendered = preview ? selectedIds() : [];
  const replace = () => {
    for (const item of preview.querySelectorAll("[aria-selected][id]")) {
      const on = item.getAttribute("aria-selected") === "true";
      if (on === rendered.includes(item.id)) {
        chosen.delete(item.id);
        cleared.delete(item.id);
      } else if (on) chosen.add(item.id);
      else if (many(item)) cleared.add(item.id);
    }
    for (const field of preview.querySelectorAll(fields)) {
      if (field.value === field.defaultValue) typed.delete(field.id);
      else typed.set(field.id, field.value);
    }
    preview.replaceChildren(sample(values()));
    rendered = selectedIds();
    for (const id of chosen) {
      const item = preview.querySelector(`#${CSS.escape(id)}`);
      // The component selects it itself, as for a click of the reader.
      if (item?.getAttribute("aria-selected") === "false" && !item.matches(':disabled, [aria-disabled="true"]')) item.click();
    }
    for (const id of cleared) {
      const item = preview.querySelector(`#${CSS.escape(id)}`);
      if (item?.getAttribute("aria-selected") === "true" && many(item) && !item.matches(':disabled, [aria-disabled="true"]')) item.click();
    }
    for (const field of preview.querySelectorAll(fields)) {
      if (!typed.has(field.id)) continue;
      field.value = typed.get(field.id);
      // For what the component shows about its text, such as a counter.
      field.dispatchEvent(new Event("input", { bubbles: true }));
    }
  };

  // The current row of the size table.
  const sizes = () => {
    const table = $("table[data-sizes]");
    if (!table) return;
    for (const row of table.querySelectorAll("tr[data-row]")) {
      const current = Number(row.dataset.row) === index[table.dataset.sizes];
      row.classList.toggle("cur", current);
      row.querySelector(".mark").textContent = current ? " (current)" : "";
    }
  };

  const update = async () => {
    const dark = value.theme === "dark";
    let measured;
    if (preview) {
      replace();
      preview.classList.toggle("dark", dark);
      measured = preview.firstElementChild?.firstElementChild ?? preview.firstElementChild;
    }
    $("#gpu-pane")?.parentElement.classList.toggle("dark", dark);
    const hint = $(`[data-control="density"][data-value="${value.density}"]`);
    $("#density-hint").textContent = hint.dataset.hint;
    send();
    states();
    sizes();
    const height = Math.round(measured?.getBoundingClientRect().height ?? 0);
    const wanted = [...values(), index.density, value.theme === "dark" ? 1 : 0].join("|");
    code ??= fetch(demo.dataset.code).then((response) => response.json());
    const data = await code;
    const entry = data[wanted];
    if (wanted !== [...values(), index.density, value.theme === "dark" ? 1 : 0].join("|")) return;
    if (entry.html) $("#code-html").textContent = entry.html;
    // The HTML output view: the markup of these values and this density. It
    // stays open or closed.
    if ($("#code-markup")) $("#code-markup").textContent = data.html[`${values().join("|")}|${index.density}`];
    if (entry.canvas) $("#code-canvas").textContent = entry.canvas;
    if (entry.facts) $("#facts").textContent = entry.facts.replace("{h}", height);
  };

  for (const button of buttons) {
    button.disabled = false;
    button.addEventListener("click", () => {
      if ("toggle" in button.dataset) toggle(button);
      else press(button);
      update();
    });
  }

  if ($("#gpu-pane")) {
    canvas($("#gpu-pane"), "mount_story", demo.dataset.family).then((module) => {
      gpu = module;
      send();
    });
  }
}
