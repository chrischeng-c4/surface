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
async function canvas(pane, mount) {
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
      module[mount](pane.querySelector("canvas"), (error) => {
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

// Button page: one set of controls drives both versions.
if ($("#html-preview")) {
  const buttons = $$("[data-control]");
  const value = {};
  const index = {};
  const remember = (button) => {
    const { control } = button.dataset;
    value[control] = button.dataset.value;
    index[control] = Number(button.dataset.index);
    for (const other of $$(`[data-control="${control}"]`)) other.setAttribute("aria-pressed", other === button);
  };
  for (const button of $$('[data-control][aria-pressed="true"]')) remember(button);
  value.disabled = false;

  let gpu = false;
  let samples;
  const key = () => `${value.variant}|${value.size}|${value.shape}|${value.disabled ? 1 : 0}`;
  const send = () =>
    gpu &&
    gpu.set_button(index.variant, index.size, index.shape, index.density, value.theme === "dark", value.disabled);

  const update = async () => {
    const preview = $("#html-preview");
    const template = $(`template[data-preview="${key()}"]`);
    preview.replaceChildren(template.content.cloneNode(true));
    const button = preview.querySelector("button");
    // The attribute that `ButtonOptions::density` writes.
    if (value.density !== "0") button.setAttribute("data-sm-density", value.density);
    preview.classList.toggle("dark", value.theme === "dark");
    $("#gpu-pane").parentElement.classList.toggle("dark", value.theme === "dark");
    send();
    facts(button);
    const wanted = `${key()}|${value.density}|${value.theme}`;
    samples ??= fetch("../assets/button-code.json").then((response) => response.json());
    const code = (await samples)[wanted];
    if (wanted !== `${key()}|${value.density}|${value.theme}`) return;
    $("#code-html").textContent = code.html;
    $("#code-canvas").textContent = code.canvas;
  };

  const facts = (button) => {
    for (const row of $$(".gr[data-size]")) {
      const current = row.dataset.size === value.size;
      row.classList.toggle("cur", current);
      row.querySelector(".mark").textContent = current ? " (current)" : "";
    }
    const cells = [...$(`.gr[data-size="${value.size}"]`).children].map((cell) => cell.textContent);
    const name = cells[0].replace(" (current)", "");
    const height = Math.round(button.getBoundingClientRect().height);
    const [, base, floor, side, icon, gap, square, pressed, border, type] = cells;
    $("#facts").textContent =
      `${name}: ${height} dp tall in HTML (base ${base}, floor ${floor}), side padding ${side}, ` +
      `icon ${icon}, gap ${gap}, square corner ${square}, pressed corner ${pressed}, border ${border}, ${type}.`;
  };

  for (const button of buttons) {
    button.disabled = false;
    button.addEventListener("click", () => {
      if (button.dataset.control === "disabled") {
        value.disabled = !value.disabled;
        button.setAttribute("aria-pressed", value.disabled);
      } else {
        remember(button);
      }
      update();
    });
  }

  canvas($("#gpu-pane"), "mount_button").then((module) => {
    gpu = module;
    send();
  });
}
