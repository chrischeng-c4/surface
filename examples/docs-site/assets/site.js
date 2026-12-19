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
  // The canvas is as high as its content, which depends on the controls and
  // on its width.
  const send = () => {
    if (!gpu) return;
    const canvas = $("#gpu-canvas");
    const height = gpu.set_button(
      index.variant, index.size, index.shape, index.density, value.theme === "dark", value.disabled,
      canvas.clientWidth,
    );
    $("#gpu-pane").style.setProperty("--h", `${height}px`);
  };
  addEventListener("resize", send);

  // The HTML button of one combination, with the chosen density.
  const sample = (disabled) => {
    const template = $(`template[data-preview="${value.variant}|${value.size}|${value.shape}|${disabled ? 1 : 0}"]`);
    const copy = template.content.cloneNode(true);
    // The attribute that `ButtonOptions::density` writes.
    if (value.density !== "0") copy.querySelector("button").setAttribute("data-sm-density", value.density);
    return copy;
  };

  // The state cards: pictures, so out of the Tab order.
  const states = () => {
    $(".statesrow").classList.toggle("dark", value.theme === "dark");
    for (const card of $$(".stc")) {
      const copy = sample(card.dataset.state === "disabled");
      const button = copy.querySelector("button");
      button.id = `save-${card.dataset.state}`;
      button.tabIndex = -1;
      if (card.dataset.class) button.classList.add(card.dataset.class);
      card.querySelector(".stp").replaceChildren(copy);
      card.style.setProperty("--cw", `${Math.ceil(button.getBoundingClientRect().width) + 40}px`);
    }
  };

  const update = async () => {
    const preview = $("#html-preview");
    preview.replaceChildren(sample(value.disabled));
    const button = preview.querySelector("button");
    preview.classList.toggle("dark", value.theme === "dark");
    $("#gpu-pane").parentElement.classList.toggle("dark", value.theme === "dark");
    send();
    states();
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
