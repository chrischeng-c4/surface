// An HTML tooltip stays inside the window (issue 509), with real hover, focus
// and mouse input. The tasks run with those of page-lock.mjs, on its pages with
// a strict content security policy.
import { sleep } from "./cdp.mjs";

const LONG = "Copy the link to this page to the clipboard and share it with the team";

/** The classes of the cases. A page with a strict CSP has no style attribute. */
export const TOOLTIP_CSS = `
.tt { position: absolute; }
.tt-left { left: 0; }
.tt-mid { left: calc(50% - 20px); }
.tt-right { right: 0; }
.tt-340 { left: 340px; }
.tt-y0 { top: 100px; }
.tt-y1 { top: 250px; }
.tt-y2 { top: 400px; }
.tt-y3 { top: 550px; }
.tt-top { top: 0; }
.tt-moved { position: absolute; top: 300px; left: 0; right: 0; block-size: 200px; transform: translateX(24px) scale(1.25); transform-origin: left top; }
.tt-scroller { position: absolute; top: 300px; left: 0; inline-size: 100%; block-size: 200px; overflow: auto; }
.tt-wide { position: relative; inline-size: 3000px; block-size: 150px; }
.tt-at-800 { position: absolute; left: 800px; top: 80px; }
.tt-zoom { zoom: 2; }
.tt-row { display: flex; justify-content: space-between; padding-block: 80px; }
`;

/** A tooltip, as the Rust builder writes it, around a button `{id}`. */
const tip = (id, { rich = false, at = "top", open = false, cls = "" } = {}) => {
  const text = rich
    ? `<span class="sm-tooltip__subhead">Share</span><span class="sm-tooltip__text">${LONG}</span>`
    : LONG;
  return `<div class="${cls}"><surface-tooltip class="sm-tooltip-host"><span id="${id}-root" class="sm-tooltip sm-tooltip--${rich ? "rich" : "plain"}${open ? " sm-tooltip--open" : ""}" data-sm-placement="${at}"><span class="sm-tooltip__trigger" data-sm-tooltip-trigger aria-describedby="${id}-tip"><button type="button" id="${id}">i</button></span><span id="${id}-tip" class="sm-tooltip__popup" role="tooltip"${open ? "" : " hidden"}>${text}</span></span></surface-tooltip></div>`;
};

export const tooltipTasks = ({ task, js }) => {
  // The browsers of this run emulate a finger, which has no hover.
  const size = async (tab, width, height = 800, scale = 1) => {
    await tab.send("Emulation.setTouchEmulationEnabled", { enabled: false });
    await tab.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false });
  };
  const restore = async (tab) => {
    await tab.send("Emulation.clearDeviceMetricsOverride");
    await tab.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
  };
  /** Past the placing and the enter animation. */
  const rest = (tab) =>
    tab.evaluate(
      "new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true)))).then(() => Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {})))).then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true)))))"
    );
  /** The popup, its trigger, the window and what scrolls sideways. */
  const at = (tab, id) =>
    tab.evaluate(`(() => { const p = document.getElementById("${id}-tip"); const r = p.getBoundingClientRect();
      const t = document.getElementById("${id}").getBoundingClientRect(); const de = document.documentElement;
      const n = (v) => Math.round(v * 100) / 100;
      return { shown: !p.hidden && r.width > 0, left: n(r.left), right: n(r.right), top: n(r.top), bottom: n(r.bottom), width: n(r.width),
        center: n(r.left + r.width / 2), trigger: n(t.left + t.width / 2), triggerTop: n(t.top), triggerBottom: n(t.bottom),
        view: de.clientWidth, scroll: de.scrollWidth, placement: document.getElementById("${id}-root").dataset.smPlacement }; })()`);
  const inside = (p, lo = 8, hi = p.view - 8) => p.shown && p.left >= lo - 0.5 && p.right <= hi + 0.5;
  const detail = (p) => `shown=${p.shown} x=${p.left}..${p.right} of ${p.view}, scrollWidth=${p.scroll}, ${p.placement}`;
  const centered = (p) => p.shown && Math.abs(p.center - p.trigger) < 0.5;

  const hover = async (tab, id) => {
    await tab.mouse("mouseMoved", 1, 1);
    await tab.mouse("mouseMoved", ...(await tab.center(`#${id}`)));
    await sleep(560);
    await rest(tab);
  };
  const leave = async (tab) => {
    await tab.mouse("mouseMoved", 1, 1);
    await sleep(200);
  };
  /** Keyboard focus: Tab after a focus on the element before the trigger. */
  const focus = async (tab, id) => {
    await tab.evaluate(`(() => { document.activeElement?.blur(); let e = document.getElementById("tt-before-${id}");
      if (!e) { e = document.createElement("button"); e.id = "tt-before-${id}"; e.type = "button";
        document.getElementById("${id}-root").closest("surface-tooltip").before(e); e.className = "tt-before"; }
      e.focus({ preventScroll: true }); return true; })()`);
    await tab.press("Tab");
    await rest(tab);
  };
  // A button before the trigger would move it: it is out of the flow and empty.
  const BEFORE = ".tt-before { position: absolute; inline-size: 1px; block-size: 1px; opacity: 0; padding: 0; border: 0; }";
  const open = async (tab, body, options) => {
    await tab.open("plain", body, options);
    await tab.evaluate(`document.styleSheets[1].insertRule(${JSON.stringify(BEFORE)}); true`);
  };
  const blur = async (tab) => {
    await tab.evaluate("document.activeElement?.blur(); true");
    await sleep(200);
  };

  const SPOTS = ["left", "mid", "right"];
  const ROWS = [
    [false, "top"],
    [false, "bottom"],
    [true, "top"],
    [true, "bottom"],
  ];
  for (const width of [1280, 390]) {
    for (const dir of ["ltr", "rtl"]) {
      task(`tooltip edge, ${width}, ${dir}`, async (tab, check) => {
        await size(tab, width);
        // No enter animation to wait for. The other tasks keep it.
        const motion = (value) => tab.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value }] });
        await motion("reduce");
        const all = ROWS.flatMap(([rich, place], row) =>
          SPOTS.map((spot) => ({ id: `${rich ? "r" : "p"}-${place}-${spot}`, rich, place, spot, row }))
        );
        await open(tab, `<div dir="${dir}">${all.map((c) => tip(c.id, { rich: c.rich, at: c.place, cls: `tt tt-${c.spot} tt-y${c.row}` })).join("")}</div>`);
        const before = await tab.evaluate("document.documentElement.scrollWidth");
        for (const c of all) {
          // A hover takes half a second: the edges, and one in the middle.
          const hovered = c.place === "top" && (c.spot !== "mid" || !c.rich);
          for (const how of hovered ? ["focus", "hover"] : ["focus"]) {
            if (how === "focus") await focus(tab, c.id);
            else await hover(tab, c.id);
            const p = await at(tab, c.id);
            const name = `509 tooltip ${width} ${dir}, ${c.id}, ${how}`;
            check(`${name}: 8 px inside`, inside(p), detail(p));
            check(`${name}: no sideways scroll`, p.scroll === before, `${before}->${p.scroll}`);
            const above = p.bottom <= p.triggerTop;
            check(`${name}: stays ${c.place}`, p.placement === c.place && above === (c.place === "top"), detail(p));
            if (c.spot === "mid") {
              const moved = await tab.evaluate(`document.getElementById("${c.id}-tip").hasAttribute("data-sm-shift")`);
              check(`${name}: not moved`, centered(p) && !moved, `${p.center} vs ${p.trigger}, shift=${moved}`);
            }
            // The next case reads its own popup: no wait for this one to close.
            if (how === "focus") await tab.evaluate("document.activeElement?.blur(); true");
            else await tab.mouse("mouseMoved", 1, 1);
          }
        }
        await motion("");
        await restore(tab);
      });
    }
  }

  task("tooltip edge, the pointer goes to a moved rich popup", async (tab, check) => {
    await size(tab, 390);
    await open(tab, tip("r", { rich: true, cls: "tt tt-right tt-y1" }) + tip("l", { rich: true, at: "bottom", cls: "tt tt-left tt-y2" }));
    for (const id of ["r", "l"]) {
      // Straight to the popup, and to its far side.
      for (const far of [false, true]) {
        await hover(tab, id);
        const from = await tab.center(`#${id}`);
        const p = await at(tab, id);
        const x = far ? (id === "r" ? p.left + 10 : p.right - 10) : Math.max(p.left + 2, Math.min(from[0], p.right - 2));
        const to = [x, (p.top + p.bottom) / 2];
        for (let step = 1; step <= 6; step += 1) {
          await tab.mouse("mouseMoved", from[0] + ((to[0] - from[0]) * step) / 6, from[1] + ((to[1] - from[1]) * step) / 6);
          await sleep(10);
        }
        await sleep(300);
        const still = await at(tab, id);
        check(`509 tooltip bridge, ${id}${far ? ", far side" : ""}: inside and open under the pointer`, inside(still), detail(still));
        await leave(tab);
        await sleep(100);
        check(`509 tooltip bridge, ${id}: closes when the pointer leaves`, !(await at(tab, id)).shown);
      }
    }
    await restore(tab);
  });

  task("tooltip edge, the second opening", async (tab, check) => {
    await size(tab, 1280);
    await open(tab, tip("a", { cls: "tt tt-right tt-y1" }));
    await focus(tab, "a");
    const first = await at(tab, "a");
    check("509 tooltip reopen: the first is inside", inside(first), detail(first));
    await tab.press("Escape");
    await focus(tab, "a");
    const again = await at(tab, "a");
    check("509 tooltip reopen: the same place again", inside(again) && again.left === first.left, `${first.left} then ${again.left}`);
    await tab.press("Escape");
    await blur(tab);
    await tab.evaluate(`document.getElementById("a-root").closest("div").className = "tt tt-mid tt-y1"; true`);
    await focus(tab, "a");
    const moved = await at(tab, "a");
    check("509 tooltip reopen: no old shift in the middle", centered(moved) && moved.width === first.width, `${moved.center} vs ${moved.trigger}, ${moved.width}`);
    await restore(tab);
  });

  task("tooltip edge, resize", async (tab, check) => {
    await size(tab, 1280);
    await open(tab, tip("a", { cls: "tt tt-340 tt-y1" }) + tip("r", { rich: true, cls: "tt tt-right tt-y2" }));
    for (const id of ["a", "r"]) {
      await focus(tab, id);
      const wide = await at(tab, id);
      await size(tab, 390);
      await rest(tab);
      const narrow = await at(tab, id);
      check(`509 tooltip resize, ${id}: inside at 390`, inside(narrow), detail(narrow));
      check(`509 tooltip resize, ${id}: no sideways scroll at 390`, narrow.scroll === narrow.view, detail(narrow));
      await size(tab, 1280);
      await rest(tab);
      const back = await at(tab, id);
      check(`509 tooltip resize, ${id}: as before at 1280`, back.left === wide.left && inside(back), `${wide.left} then ${back.left}`);
      await blur(tab);
    }
    await restore(tab);
  });

  // No animation and no resize tells of a container that the application shows.
  task("tooltip edge, server-open in a container that is shown later", async (tab, check) => {
    await size(tab, 390);
    await open(tab, `<div id="later" hidden>${served()}</div>`);
    await rest(tab);
    await tab.evaluate(`document.getElementById("later").hidden = false; true`);
    await rest(tab);
    for (const id of ["pl", "pr"]) {
      const p = await at(tab, id);
      check(`509 tooltip shown later, ${id}: 8 px inside`, inside(p), detail(p));
    }
    await restore(tab);
  });

  // Without the script a popup stays centered, also past the window.
  task("tooltip edge, without the script", async (tab, check) => {
    await size(tab, 390);
    await open(tab, served(), { script: false });
    for (const id of ["pl", "pr"]) {
      const p = await at(tab, id);
      check(`509 tooltip without script, ${id}: centered`, centered(p) && !inside(p), detail(p));
    }
    await restore(tab);
  });

  const served = () =>
    ["pl", "pr", "rl", "rr"].map((id) =>
      tip(id, { open: true, rich: id[0] === "r", cls: `tt tt-${id[1] === "l" ? "left" : "right"} tt-y${id[0] === "r" ? 2 : 1}` })
    ).join("");
  for (const late of [false, true]) {
    task(`tooltip edge, server-open${late ? ", late script" : ""}`, async (tab, check) => {
      await size(tab, 390);
      await open(tab, served(), { script: !late });
      if (late) await tab.evaluate(`(() => { ${js}\n })(); true`);
      await rest(tab);
      for (const id of ["pl", "pr", "rl", "rr"]) {
        const p = await at(tab, id);
        const name = `509 tooltip server-open${late ? " late" : ""}, ${id}`;
        check(`${name}: 8 px inside`, inside(p), detail(p));
        check(`${name}: no sideways scroll`, p.scroll === p.view, detail(p));
      }
      await restore(tab);
    });
  }

  const dialog = (body, open) =>
    `<surface-dialog data-sm-dialog-id="dlg"><dialog class="sm-dialog" id="dlg"${open ? " open" : ""}><div class="sm-dialog__surface"><div class="sm-dialog__content">${body}${"<p>Text</p>".repeat(60)}</div><div class="sm-dialog__actions"><button type="button" data-sm-dialog-close>Close</button></div></div></dialog></surface-dialog>`;
  const boxed = (tab) =>
    tab.evaluate(`(() => { const c = document.querySelector("#dlg .sm-dialog__content"); const r = c.getBoundingClientRect(); return { left: r.left, right: r.left + c.clientWidth, over: c.scrollWidth - c.clientWidth }; })()`);
  for (const width of [1280, 390]) {
    task(`tooltip edge, scrolling dialog, ${width}`, async (tab, check) => {
      await size(tab, width);
      const inner = (open) =>
        `<div class="tt-row">${tip("l", { open })}${tip("r", { open, rich: true })}</div>`;
      for (const how of ["open", "later", "server"]) {
        await open(tab, `<div class="triggers"><button type="button" data-sm-dialog-open="dlg">Dialog</button></div>${dialog(inner(how !== "open"), how === "server")}`);
        if (how !== "server") {
          await tab.clickOn("[data-sm-dialog-open]");
        }
        await rest(tab);
        for (const id of ["l", "r"]) {
          if (how === "open") await focus(tab, id);
          const p = await at(tab, id);
          const box = await boxed(tab);
          const name = `509 tooltip in a dialog ${width}, ${how === "open" ? "focus" : how === "later" ? "server-open, dialog opened later" : "server-open"}, ${id}`;
          check(`${name}: inside the dialog`, inside(p, box.left, box.right), `${detail(p)}, box ${box.left}..${box.right}`);
          check(`${name}: no sideways scroll`, box.over === 0 && p.scroll <= p.view, `dialog over=${box.over}, ${detail(p)}`);
          if (how === "open") await blur(tab);
        }
      }
      await restore(tab);
    });
  }

  task("tooltip edge, transformed, scrolled, zoomed and DPR 2", async (tab, check) => {
    await size(tab, 390, 800, 2);
    await open(tab, `<div class="tt-moved">${tip("t", { rich: true, cls: "tt tt-left tt-y0" })}</div>${tip("d", { cls: "tt tt-right tt-y1" })}`);
    for (const id of ["t", "d"]) {
      await focus(tab, id);
      const p = await at(tab, id);
      const name = id === "t" ? "transformed" : "DPR 2";
      check(`509 tooltip, ${name}: 8 px inside`, inside(p), detail(p));
      await blur(tab);
    }
    await open(tab, `<div class="tt-scroller"><div class="tt-wide">${tip("s", { cls: "tt-at-800" })}</div></div>`);
    await tab.evaluate(`document.querySelector(".tt-scroller").scrollLeft = 780; true`);
    await focus(tab, "s");
    const scrolled = await at(tab, "s");
    check("509 tooltip, scrolled container: 8 px inside the window", inside(scrolled), detail(scrolled));
    await size(tab, 1280);
    await open(tab, `<div class="tt-zoom">${tip("z", { cls: "tt tt-left tt-y1" })}</div>`);
    await focus(tab, "z");
    const zoomed = await at(tab, "z");
    check("509 tooltip, zoom 2: 8 px inside", inside(zoomed), detail(zoomed));
    await restore(tab);
  });

  const sheet = (body) =>
    `<surface-sheet class="sm-sheet-host" data-sm-sheet-id="ss"><dialog id="ss" class="sm-sheet sm-sheet--side sm-sheet--modal sm-sheet--open" aria-label="Filter" open><div class="sm-sheet__surface"><div class="sm-sheet__body">${body}</div></div></dialog></surface-sheet>`;
  task("tooltip edge, server-open in a sheet that slides in", async (tab, check) => {
    await size(tab, 1280);
    await open(tab, sheet(`<div class="tt-row">${tip("l", { open: true })}${tip("r", { open: true })}</div>`));
    await rest(tab);
    for (const id of ["l", "r"]) {
      const p = await at(tab, id);
      check(`509 tooltip in a sheet, ${id}: 8 px inside`, inside(p), detail(p));
      if (id === "l") check("509 tooltip in a sheet, l: centered where there is room", centered(p), `${p.center} vs ${p.trigger}`);
    }
    await restore(tab);
  });

  // A popup of 640 px has no room in 390: it wraps. A rich one is 400 px at
  // the least, so the start of the text stays.
  task("tooltip edge, no room", async (tab, check) => {
    await size(tab, 390);
    for (const dir of ["ltr", "rtl"]) {
      for (const spot of ["left", "right"]) {
        await open(tab, `<div dir="${dir}" class="tt-zoom">${tip("z", { cls: `tt tt-${spot} tt-y1` })}</div>`);
        await focus(tab, "z");
        const p = await at(tab, "z");
        check(`509 tooltip, no room, ${dir}, ${spot}: wraps 8 px inside`, inside(p) && p.width > p.view - 18, detail(p));
        await open(tab, `<div dir="${dir}" class="tt-zoom">${tip("y", { rich: true, cls: `tt tt-${spot} tt-y1` })}</div>`);
        await focus(tab, "y");
        const rich = await at(tab, "y");
        const start = dir === "ltr" ? Math.abs(rich.left - 8) < 1 : Math.abs(rich.right - (rich.view - 8)) < 1;
        check(`509 tooltip, no room, ${dir}, ${spot}, rich: the start of the text is inside`, rich.width > rich.view - 16 && start, detail(rich));
      }
    }
    await restore(tab);
  });

  // `Start` and `End` flip as before. With no side, above, else below.
  for (const dir of ["ltr", "rtl"]) {
    task(`tooltip edge, start and end, ${dir}`, async (tab, check) => {
      await size(tab, 390);
      await open(
        tab,
        `<div dir="${dir}">${tip("s", { at: "start", cls: "tt tt-mid tt-y1" })}${tip("e", { at: "end", cls: "tt tt-mid tt-y2" })}${tip("u", { at: "end", cls: "tt tt-mid tt-top" })}</div>`
      );
      for (const [id, want] of [["s", "top"], ["e", "top"], ["u", "bottom"]]) {
        await focus(tab, id);
        const p = await at(tab, id);
        const name = `509 tooltip ${dir}, no side fits, ${id}`;
        check(`${name}: goes ${want}`, p.placement === want, detail(p));
        check(`${name}: 8 px inside`, inside(p) && p.scroll === p.view, detail(p));
        await blur(tab);
      }
      await size(tab, 1280);
      for (const [id, want] of [["s", "start"], ["e", "end"]]) {
        await focus(tab, id);
        const p = await at(tab, id);
        const before = (p.center < p.trigger) === (dir === "ltr");
        check(`509 tooltip ${dir} 1280, ${id}: beside the trigger`, p.placement === want && before === (want === "start") && inside(p), detail(p));
        await blur(tab);
      }
      await restore(tab);
    });
  }
};
