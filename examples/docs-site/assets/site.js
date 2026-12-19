// Page script of the docs site. Every page reads without it.
import { defineSurfaceElements } from "./surface-elements.js";

defineSurfaceElements();

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => [...document.querySelectorAll(selector)];

// Copy buttons: data-copy names the element with the text.
for (const button of $$("[data-copy]")) {
  const label = button.querySelector("span");
  button.disabled = false;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText($(button.dataset.copy).textContent);
      label.textContent = "Copied";
    } catch {
      label.textContent = "Copy failed";
    }
    setTimeout(() => (label.textContent = "Copy"), 1600);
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
  const unavailable = () => (pane.dataset.gpu = "unavailable") && false;
  const show = () => {
    unavailable();
    pane.querySelector(".nogpu").hidden = false;
    return false;
  };
  if (!navigator.gpu) return show();
  try {
    const module = await import(new URL(pane.dataset.wasm, document.baseURI));
    await module.default();
    return await new Promise((done) => {
      module[mount](...args, pane.querySelector("canvas"), (error) => {
        if (error) {
          console.warn(error);
          done(show());
        } else {
          pane.dataset.gpu = "ready";
          done(module);
        }
      });
    });
  } catch (error) {
    console.warn(error);
    return show();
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
      const controls = copy.querySelectorAll("button, input, a, select, textarea, [tabindex]");
      for (const node of controls) node.tabIndex = -1;
      if (card.dataset.class) controls[0]?.classList.add(card.dataset.class);
      card.querySelector(".stp").replaceChildren(copy);
      const width = card.querySelector(".stp").firstElementChild.firstElementChild.getBoundingClientRect().width;
      card.style.setProperty("--cw", `${Math.max(190, Math.ceil(width) + 40)}px`);
    }
  };

  // A new preview keeps the text that the reader typed. A field that still
  // shows its first value takes the value of the new preview.
  const fields = "input:not([type=checkbox], [type=radio], [type=hidden], [type=button], [type=submit], [type=reset], [type=file]), textarea";
  const typed = new Map();
  const replace = () => {
    for (const field of preview.querySelectorAll(fields)) {
      if (field.value === field.defaultValue) typed.delete(field.id);
      else typed.set(field.id, field.value);
    }
    preview.replaceChildren(sample(values()));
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
    const entry = (await code)[wanted];
    if (wanted !== [...values(), index.density, value.theme === "dark" ? 1 : 0].join("|")) return;
    if (entry.html) $("#code-html").textContent = entry.html;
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
