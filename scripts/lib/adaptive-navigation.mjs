// Issue 444: adaptive navigation rail (wide) and bottom bar (compact) recipe
// in app_scaffold. Serves the fixture from
// crates/surface-material-html/tests/fixtures/adaptive_nav_444.html under a
// strict CSP including `style-src-attr 'none'`.
//
// Imported by scripts/elements-js-probe.mjs, and can also run directly:
//   node scripts/lib/adaptive-navigation.mjs
//   node scripts/lib/adaptive-navigation.mjs --without-recipe
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { pathToFileURL } from "node:url";
import { checker, launch, until } from "./cdp.mjs";

const CSP = "default-src 'none'; script-src 'self'; style-src 'self'; style-src-attr 'none'";
const HEIGHT = 720;
const WIDTHS = [320, 390, 768, 1280];
const BREAKPOINT = 600;

const fixturePath = new URL(
  "../../crates/surface-material-html/tests/fixtures/adaptive_nav_444.html",
  import.meta.url
);
const recipePath = new URL(
  "../../crates/surface-material-html/examples/style_check/adaptive-navigation.css",
  import.meta.url
);

const BASE_CSS = "body { margin: 0; }\n";
const WATCH_JS = `
window.__watchReady = true;
window.problems = [];
document.addEventListener("securitypolicyviolation", (e) => {
  window.problems.push("csp:" + e.violatedDirective + ":" + (e.blockedURI || ""));
});
window.addEventListener("error", (e) => window.problems.push("error:" + String(e.message)));
`;

const pageHtml = (body, { dir = "ltr", script = true, recipe = true } = {}) =>
  `<!doctype html><html lang="en" dir="${dir}"><head><meta charset="utf-8">` +
  `<meta name="viewport" content="width=device-width,initial-scale=1">` +
  `<link rel="stylesheet" href="/surface.css">` +
  `<link rel="stylesheet" href="/page.css">` +
  `${recipe ? `<link rel="stylesheet" href="/adaptive-navigation.css">` : ""}` +
  `<script src="/watch.js"></script>` +
  `${script ? `<script type="module" src="/elements.js"></script>` : ""}` +
  `</head><body>${body}</body></html>`;

const singleSlotHtml = (navHtml, id) =>
  `<div id="${id}" class="sm-scaffold"><div class="sm-scaffold__body">` +
  `<div class="sm-scaffold__nav">${navHtml}</div>` +
  `<main id="${id}-main" class="sm-scaffold__main" tabindex="-1"><p>Content</p></main>` +
  `</div></div>`;

export const adaptiveNavigationChecks = async ({ check, js, css, includeRecipe = true }) => {
  const fixture = readFileSync(fixturePath, "utf8");
  const recipeCss = readFileSync(recipePath, "utf8");
  const railMatch = fixture.match(/<nav id="primary-rail"[\s\S]*?<\/nav>/);
  const barMatch = fixture.match(/<nav id="primary-bar"[\s\S]*?<\/nav>/);
  if (!railMatch || !barMatch) throw new Error("could not extract rail/bar from adaptive_nav_444.html");

  const pages = new Map([
    ["/surface.css", ["text/css", css]],
    ["/page.css", ["text/css", BASE_CSS]],
    ["/adaptive-navigation.css", ["text/css", recipeCss]],
    ["/elements.js", ["text/javascript", js]],
    ["/watch.js", ["text/javascript", WATCH_JS]],
    ["/overview.html", ["text/html", pageHtml(fixture, { recipe: includeRecipe })]],
    ["/overview-nojs.html", ["text/html", pageHtml(fixture, { script: false, recipe: includeRecipe })]],
    ["/rtl.html", ["text/html", pageHtml(fixture, { dir: "rtl", recipe: includeRecipe })]],
    ["/single-rail.html", ["text/html", pageHtml(singleSlotHtml(railMatch[0], "single-rail"), { recipe: includeRecipe })]],
    ["/single-bar.html", ["text/html", pageHtml(singleSlotHtml(barMatch[0], "single-bar"), { recipe: includeRecipe })]],
    ["/nodes.html", ["text/html", `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Nodes</title></head><body><h1>Nodes</h1></body></html>`]],
    ["/events.html", ["text/html", `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Events</title></head><body><h1>Events</h1></body></html>`]],
    ["/settings.html", ["text/html", `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Settings</title></head><body><h1>Settings</h1></body></html>`]],
  ]);

  const server = createServer((req, res) => {
    const file = pages.get(req.url);
    if (!file) {
      res.writeHead(404).end();
      return;
    }
    res.writeHead(200, { "content-type": file[0], "content-security-policy": CSP });
    res.end(file[1]);
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const origin = `http://127.0.0.1:${server.address().port}`;

  const cdp = await launch({ name: "surface-adaptive-nav" });
  const { send, call, evaluate, frame, press, clickOn, close } = cdp;
  const problems = [];

  const collectProblems = async (label) => {
    try {
      const state = await evaluate(`({ ready: window.__watchReady === true, problems: window.problems || [] })`);
      if (!state || !state.ready) {
        problems.push(`${label}: watch listener not active`);
        return;
      }
      for (const p of state.problems) problems.push(`${label}: ${p}`);
    } catch (error) {
      problems.push(`${label}: could not read watch state (${error.message || error})`);
    }
  };

  const setViewport = async (width, height = HEIGHT, { waitFrame = true } = {}) => {
    await call("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: width <= BREAKPOINT,
    });
    if (waitFrame) await frame();
  };

  const openPage = async (path, width, { script = true } = {}) => {
    // Enable script execution briefly before setting viewport so rAF works cleanly.
    await call("Emulation.setScriptExecutionDisabled", { value: false });
    await setViewport(width, HEIGHT, { waitFrame: true });
    if (!script) await call("Emulation.setScriptExecutionDisabled", { value: true });
    await send("Page.navigate", { url: `${origin}${path}` });
    await until(`load ${path}`, async () => {
      const ready = await call("Runtime.evaluate", {
        expression: `location.pathname === ${JSON.stringify(path)} && document.readyState === "complete"${script ? ` && !!customElements.get("surface-drawer")` : ""}`,
        returnByValue: true,
      });
      return ready.result?.value === true;
    });
    if (script) await frame();
  };

  const evalPlain = async (expression) => {
    const r = await call("Runtime.evaluate", { expression, returnByValue: true });
    if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
    return r.result.value;
  };

  const focusInfo = async () =>
    evalPlain(`(() => {
      const a = document.activeElement;
      if (!a) return { tag: "null", id: "", hidden: false, inRail: false, inBar: false };
      const rects = a.getClientRects().length;
      const inRail = !!a.closest("#primary-rail");
      const inBar = !!a.closest("#primary-bar");
      const hidden = a !== document.body && a !== document.documentElement && rects === 0;
      return { tag: a.tagName, id: a.id || "", hidden, inRail, inBar, rects };
    })()`);

  const axNavSummary = async () => {
    const { nodes } = await call("Accessibility.getFullAXTree");
    const navs = nodes.filter(
      (n) => !n.ignored && n.role?.value === "navigation" && n.name?.value === "Primary navigation"
    );
    const current = [];
    const byId = new Map(nodes.map((n) => [n.nodeId, n]));
    const links = [];
    const walk = (id) => {
      const node = byId.get(id);
      if (!node) return;
      if (!node.ignored && node.role?.value === "link" && node.backendDOMNodeId) {
        links.push(node);
      }
      for (const cid of node.childIds || []) walk(cid);
    };
    for (const nav of navs) walk(nav.nodeId);
    for (const link of links) {
      const { node } = await call("DOM.describeNode", { backendNodeId: link.backendDOMNodeId });
      const attrs = node.attributes || [];
      for (let i = 0; i < attrs.length; i += 2) {
        if (attrs[i] === "aria-current" && attrs[i + 1] === "page") {
          current.push(link.name?.value || "");
        }
      }
    }
    return { count: navs.length, current };
  };

  const clickAndExpectPath = async (label, selector, wantPath, { script = true } = {}) => {
    try {
      if (script) {
        await clickOn(selector);
      } else {
        const at = await cdp.center(selector);
        if (!at) throw new Error(`nothing matches ${selector}`);
        for (const type of ["mousePressed", "mouseReleased"]) {
          await cdp.mouse(type, at[0], at[1], { button: "left", clickCount: 1 });
        }
      }
      await until(label, async () => {
        const r = await call("Runtime.evaluate", { expression: "location.pathname", returnByValue: true });
        return r.result?.value === wantPath;
      }, 3000);
      check(label, true, wantPath);
    } catch (error) {
      let current = "unknown";
      try {
        const r = await call("Runtime.evaluate", { expression: "location.pathname", returnByValue: true });
        current = r.result?.value ?? current;
      } catch {}
      check(label, false, `path=${current} err=${error.message || error}`);
    }
  };

  const prefix = includeRecipe ? "444 adaptive nav" : "444 adaptive nav (no recipe)";
  const resizeFocusLog = [];

  try {
    // 1. Geometry, scrolling, last row reachability, AX tree, and Tab order at 320, 390, 768, 1280.
    for (const width of WIDTHS) {
      const compact = width <= BREAKPOINT;
      await openPage("/overview.html", width);
      const metrics = await evalPlain(`(() => {
        const main = document.getElementById("console-main").getBoundingClientRect();
        const rail = document.getElementById("primary-rail").getBoundingClientRect();
        const doc = document.documentElement;
        return {
          innerWidth,
          innerHeight,
          clientWidth: doc.clientWidth,
          scrollWidth: doc.scrollWidth,
          scrollHeight: doc.scrollHeight,
          mainWidth: Math.round(main.width),
          railWidth: Math.round(rail.width),
          railRects: document.getElementById("primary-rail").getClientRects().length,
          barRects: document.getElementById("primary-bar").getClientRects().length,
        };
      })()`);

      check(
        `${prefix} ${width}px: document fits viewport`,
        metrics.scrollWidth <= metrics.clientWidth && metrics.innerWidth === width,
        `scrollWidth=${metrics.scrollWidth} clientWidth=${metrics.clientWidth} innerWidth=${metrics.innerWidth} want=${width}`
      );
      const wantMain = compact ? metrics.clientWidth : metrics.clientWidth - metrics.railWidth;
      check(
        `${prefix} ${width}px: main width matches layout`,
        Math.abs(metrics.mainWidth - wantMain) <= 1,
        `main=${metrics.mainWidth} want=${wantMain} rail=${metrics.railWidth} clientWidth=${metrics.clientWidth}`
      );
      check(
        `${prefix} ${width}px: only ${compact ? "bar" : "rail"} is visible`,
        compact
          ? metrics.railRects === 0 && metrics.barRects > 0
          : metrics.railRects > 0 && metrics.barRects === 0,
        `railRects=${metrics.railRects} barRects=${metrics.barRects}`
      );
      const tableCheck = await evalPlain(`(() => {
        const el = document.querySelector(".sm-table");
        el.scrollLeft = 0;
        window.scrollTo(0, 0);
        return {
          rects: el.getClientRects().length,
          scrollWidth: el.scrollWidth,
          clientWidth: el.clientWidth,
        };
      })()`);
      let tableScrollLeft = 0;
      let pageScrollX = 0;
      const canScroll = tableCheck.rects > 0 && tableCheck.clientWidth > 0 && tableCheck.scrollWidth > tableCheck.clientWidth;
      if (canScroll) {
        await evalPlain(`document.querySelector(".sm-table").focus(); true`);
        for (let i = 0; i < 4; i += 1) await press("ArrowRight");
        const moved = await until("table scrollLeft to advance", async () => {
          const r = await evalPlain(`({ left: Math.round(document.querySelector(".sm-table").scrollLeft), pageX: Math.round(window.scrollX) })`);
          return r.left > 0 ? r : null;
        }, 1000).catch(() => null);
        if (moved) {
          tableScrollLeft = moved.left;
          pageScrollX = moved.pageX;
        } else {
          const r = await evalPlain(`({ left: Math.round(document.querySelector(".sm-table").scrollLeft), pageX: Math.round(window.scrollX) })`);
          tableScrollLeft = r.left;
          pageScrollX = r.pageX;
        }
        await evalPlain(`document.querySelector(".sm-table").scrollLeft = 0; window.scrollTo(0, 0); true`);
      }
      check(
        `${prefix} ${width}px: wide table scrolls inside its container`,
        canScroll && tableScrollLeft > 0 && pageScrollX === 0,
        `rects=${tableCheck.rects} table=${tableCheck.scrollWidth}/${tableCheck.clientWidth} scrollLeft=${tableScrollLeft} pageX=${pageScrollX}`
      );
      check(
        `${prefix} ${width}px: page scrolls vertically`,
        metrics.scrollHeight > metrics.innerHeight,
        `scrollHeight=${metrics.scrollHeight} innerHeight=${metrics.innerHeight}`
      );

      if (compact) {
        const lastRow = await evalPlain(`(() => {
          window.scrollTo(0, document.documentElement.scrollHeight);
          const rows = document.querySelectorAll(".sm-table tbody tr");
          const last = rows[rows.length - 1].getBoundingClientRect();
          const bar = document.getElementById("primary-bar").getBoundingClientRect();
          return { lastBottom: Math.round(last.bottom), barTop: Math.round(bar.top), barHeight: Math.round(bar.height), scrollY: Math.round(scrollY) };
        })()`);
        check(
          `${prefix} ${width}px: last row lies above bottom bar after scrolling`,
          lastRow.barHeight > 0 && lastRow.lastBottom <= lastRow.barTop + 1,
          `lastBottom=${lastRow.lastBottom} barTop=${lastRow.barTop} barHeight=${lastRow.barHeight} scrollY=${lastRow.scrollY}`
        );
      }

      const ax = await axNavSummary();
      check(
        `${prefix} ${width}px: AX tree has one Primary navigation with current Overview`,
        ax.count === 1 && ax.current.length === 1 && ax.current[0] === "Overview",
        `count=${ax.count} current=${JSON.stringify(ax.current)}`
      );

      if (width === 390 || width === 1280) {
        await evalPlain(`window.scrollTo(0, 0); document.activeElement.blur(); true`);
        const wantPrefix = compact ? "bar" : "rail";
        const wantVisible = ["overview", "nodes", "events", "settings"].map((s) => `${wantPrefix}-${s}`);
        const reachedVisible = [];
        const hiddenHits = [];
        for (let i = 0; i < 12; i += 1) {
          await press("Tab");
          const info = await focusInfo();
          if (compact && info.inRail) hiddenHits.push(info.id);
          if (!compact && info.inBar) hiddenHits.push(info.id);
          if (info.hidden) hiddenHits.push(`${info.id}(hidden)`);
          if ((compact && info.inBar) || (!compact && info.inRail)) {
            if (!reachedVisible.includes(info.id)) reachedVisible.push(info.id);
          }
        }
        check(
          `${prefix} ${width}px: Tab reaches visible nav links and skips hidden navigation`,
          hiddenHits.length === 0 && JSON.stringify(reachedVisible) === JSON.stringify(wantVisible),
          `reached=${reachedVisible.join(",")} want=${wantVisible.join(",")} hidden=${hiddenHits.join(",")}`
        );
      }

      await collectProblems(`${width}px`);
    }

    // 2. Skip link works.
    await openPage("/overview.html", 1280);
    await evalPlain(`document.querySelector(".sm-scaffold__skip").focus(); true`);
    await press("Enter");
    await frame();
    check(
      `${prefix}: skip link focuses main`,
      (await evalPlain(`document.activeElement?.id`)) === "console-main",
      await evalPlain(`document.activeElement?.id`)
    );

    // 3. Resize across breakpoint with focus on a destination.
    await openPage("/overview.html", 1280);
    await evalPlain(`document.getElementById("rail-nodes").focus(); true`);
    const beforeWideToCompact = await focusInfo();
    await setViewport(390);
    const wideToCompactFocus = await focusInfo();
    resizeFocusLog.push({ from: 1280, to: 390, before: beforeWideToCompact.id, focus: wideToCompactFocus });
    check(
      `${prefix}: resize 1280->390 starts on rail-nodes and does not leave focus on a hidden link`,
      beforeWideToCompact.id === "rail-nodes" && !wideToCompactFocus.hidden,
      `before=${beforeWideToCompact.id} after=${JSON.stringify(wideToCompactFocus)}`
    );

    await openPage("/overview.html", 390);
    await evalPlain(`document.getElementById("bar-nodes").focus(); true`);
    const beforeCompactToWide = await focusInfo();
    await setViewport(1280);
    const compactToWideFocus = await focusInfo();
    resizeFocusLog.push({ from: 390, to: 1280, before: beforeCompactToWide.id, focus: compactToWideFocus });
    check(
      `${prefix}: resize 390->1280 starts on bar-nodes and does not leave focus on a hidden link`,
      beforeCompactToWide.id === "bar-nodes" && !compactToWideFocus.hidden,
      `before=${beforeCompactToWide.id} after=${JSON.stringify(compactToWideFocus)}`
    );

    // 4. Activate a destination after resizing across the breakpoint.
    await openPage("/overview.html", 1280);
    await setViewport(390);
    await clickAndExpectPath(`${prefix}: clicking bar link after 1280->390 resize navigates`, "#bar-nodes", "/nodes.html");

    await openPage("/overview.html", 390);
    await setViewport(1280);
    await clickAndExpectPath(`${prefix}: clicking rail link after 390->1280 resize navigates`, "#rail-events", "/events.html");

    // 5. Modal drawer survives resize across the breakpoint; Escape restores focus to toggle.
    for (const [start, target] of [
      [1280, 390],
      [390, 1280],
    ]) {
      await openPage("/overview.html", start);
      const toggleBefore = await evalPlain(`document.getElementById("drawer-toggle").getClientRects().length`);
      await clickOn("#drawer-toggle");
      await frame();
      const modalBefore = await evalPlain(`document.getElementById("console-drawer").matches(":modal")`);
      await setViewport(target);
      const modalAfter = await evalPlain(`document.getElementById("console-drawer").matches(":modal")`);
      await press("Escape");
      await frame();
      const closed = await evalPlain(`!document.getElementById("console-drawer").open`);
      const restored = await evalPlain(`document.activeElement?.id`);
      check(
        `${prefix}: modal drawer open across ${start}->${target} resize closes with Escape and restores focus`,
        toggleBefore > 0 && modalBefore && modalAfter && closed && restored === "drawer-toggle",
        `toggle=${toggleBefore} modalBefore=${modalBefore} modalAfter=${modalAfter} closed=${closed} focus=${restored}`
      );
      await collectProblems(`drawer-${start}-${target}`);
    }

    // 6. Right-to-left: rail sits on the right edge at 1280px; fits viewport at 390px.
    await openPage("/rtl.html", 1280);
    const rtlWide = await evalPlain(`(() => {
      const rail = document.getElementById("primary-rail").getBoundingClientRect();
      const main = document.getElementById("console-main").getBoundingClientRect();
      return {
        innerWidth,
        clientWidth: document.documentElement.clientWidth,
        scrollWidth: document.documentElement.scrollWidth,
        railLeft: Math.round(rail.left),
        railRight: Math.round(rail.right),
        mainRight: Math.round(main.right),
      };
    })()`);
    check(
      `${prefix} RTL 1280px: rail is on the right edge and document fits`,
      rtlWide.scrollWidth <= rtlWide.clientWidth &&
        Math.abs(rtlWide.railRight - rtlWide.clientWidth) <= 1 &&
        rtlWide.mainRight <= rtlWide.railLeft + 1,
      JSON.stringify(rtlWide)
    );
    await setViewport(390);
    const rtlCompact = await evalPlain(`({
      innerWidth,
      scrollWidth: document.documentElement.scrollWidth,
      railRects: document.getElementById("primary-rail").getClientRects().length,
      barRects: document.getElementById("primary-bar").getClientRects().length,
    })`);
    check(
      `${prefix} RTL 390px: bar shown, rail hidden, document fits`,
      rtlCompact.scrollWidth <= rtlCompact.innerWidth && rtlCompact.railRects === 0 && rtlCompact.barRects > 0,
      JSON.stringify(rtlCompact)
    );
    await collectProblems("rtl");

    // 7. Single-slot scaffolds without data-adaptive-nav="true" stay visible at all widths.
    await openPage("/single-rail.html", 390);
    const singleRail = await evalPlain(`({
      rects: document.getElementById("primary-rail").getClientRects().length,
      display: getComputedStyle(document.getElementById("primary-rail")).display,
    })`);
    check(
      `${prefix} single-slot rail 390px: remains visible without opt-in`,
      singleRail.rects > 0 && singleRail.display !== "none",
      JSON.stringify(singleRail)
    );
    await collectProblems("single-rail");

    await openPage("/single-bar.html", 1280);
    const singleBar = await evalPlain(`({
      rects: document.getElementById("primary-bar").getClientRects().length,
      display: getComputedStyle(document.getElementById("primary-bar")).display,
    })`);
    check(
      `${prefix} single-slot bar 1280px: remains visible without opt-in`,
      singleBar.rects > 0 && singleBar.display !== "none",
      JSON.stringify(singleBar)
    );
    await collectProblems("single-bar");

    // 8. Scripts disabled: rail link at 1280px and bar link at 390px both navigate.
    await openPage("/overview-nojs.html", 1280, { script: false });
    await clickAndExpectPath(`${prefix} no-JS 1280px: rail link navigates`, "#rail-nodes", "/nodes.html", { script: false });

    await openPage("/overview-nojs.html", 390, { script: false });
    await clickAndExpectPath(`${prefix} no-JS 390px: bar link navigates`, "#bar-events", "/events.html", { script: false });
    await call("Emulation.setScriptExecutionDisabled", { value: false });

    // 8. CSP (`style-src-attr 'none'`) and runtime errors.
    check(
      `${prefix}: no CSP violations or JS errors`,
      problems.length === 0,
      problems.join("; ")
    );
  } finally {
    await call("Emulation.setScriptExecutionDisabled", { value: false }).catch(() => {});
    await close();
    server.close();
  }

  return { resizeFocusLog };
};

// Direct CLI execution for local runs and the failing baseline without the recipe.
if (import.meta.url === pathToFileURL(process.argv[1] || "").href) {
  const withoutRecipe = process.argv.includes("--without-recipe");
  const root = new URL("../../crates/surface-material-html/assets/", import.meta.url);
  const css = readFileSync(new URL("css/surface-material.css", root), "utf8");
  const js = readFileSync(new URL("js/surface-elements.js", root), "utf8").replace(
    /(^|[;}])export (?=(?:const|class|function)\b)/gm,
    "$1"
  );
  const { results, check } = checker();
  const { resizeFocusLog } = await adaptiveNavigationChecks({
    check,
    js,
    css,
    includeRecipe: !withoutRecipe,
  });
  console.log(results.join("\n"));
  console.log("RESIZE_FOCUS=" + JSON.stringify(resizeFocusLog));
  process.exit(results.some((r) => r.startsWith("FAIL")) ? 1 : 0);
}
