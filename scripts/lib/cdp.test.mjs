// Tests of the browser driver cdp.mjs, and of the "another page" checks of
// links.mjs that depend on it (issue 595). They need no Chrome: a stand-in
// answers for the protocol, so a page navigates in the wait after the click
// each time, and not by luck.
//
// Usage: node --test scripts/lib/cdp.test.mjs
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { launch } from "./cdp.mjs";
import { linkTasks } from "./links.mjs";
import { connect, NAVIGATED, OTHER, standInChrome } from "./stand-in.mjs";

// `launch` starts this in place of Chrome. It only writes the port file.
const dir = mkdtempSync(join(tmpdir(), "surface-cdp-test-"));
after(() => rmSync(dir, { recursive: true, force: true }));
process.env.CHROME = standInChrome(dir);

/** The page behind the next connection: `click` is what a click does to it. */
let nextPage;
connect(() => nextPage);

/**
 * A page that a click takes to `goesTo`, or leaves where it is. `sameDocument`
 * is a change of the hash. The wait for a frame that comes next is answered
 * with `error`, and the question for the document after it with `treeError`.
 */
const pageThat = ({ goesTo, sameDocument, error, treeError }) => {
  let path = "/page.html";
  let loaderId = "first";
  let pending;
  let clicked = false;
  const value = (v) => ({ result: { result: { value: v } } });
  return {
    answer(method, params) {
      if (method === "Page.getFrameTree" && clicked && treeError) return { error: treeError };
      if (method === "Page.getFrameTree") return { result: { frameTree: { frame: { id: "main", loaderId, url: path } } } };
      if (method === "Input.dispatchMouseEvent" && params.type === "mouseReleased") {
        clicked = true;
        pending = error;
        if (goesTo) path = goesTo;
        if (goesTo && !sameDocument) loaderId = "second";
      }
      if (method !== "Runtime.evaluate") return { result: {} };
      const { expression } = params;
      if (pending && expression.includes("requestAnimationFrame")) {
        const answer = { error: pending };
        pending = undefined;
        return answer;
      }
      if (expression === "throw") return { result: { result: {}, exceptionDetails: { text: "Uncaught" } } };
      if (expression.includes("location.pathname")) return value(path === "/other.html");
      if (expression.includes("getBoundingClientRect")) return value([10, 10]);
      return value(true);
    },
  };
};

/** Open one at a time: the connection takes `nextPage`. */
const open = (page) => {
  nextPage = page;
  return launch({ name: "surface-cdp-test" });
};
const withPage = async (page, run) => {
  const cdp = await open(page);
  try {
    return await run(cdp);
  } finally {
    await cdp.close();
  }
};

test("the wait after a click goes on when the page navigated", async () => {
  await withPage(pageThat({ goesTo: "/other.html", error: NAVIGATED }), async (cdp) => {
    await cdp.clickOn("#page");
    assert.equal(await cdp.evaluate("location.pathname"), true);
  });
});

test("the same error fails when the page has the same document", async () => {
  await withPage(pageThat({ error: NAVIGATED }), (cdp) =>
    assert.rejects(cdp.clickAt(10, 10), /Inspected target navigated or closed/)
  );
});

test("the same error fails when only the hash changed", async () => {
  await withPage(pageThat({ goesTo: "/page.html#section", sameDocument: true, error: NAVIGATED }), (cdp) =>
    assert.rejects(cdp.clickAt(10, 10), /Inspected target navigated or closed/)
  );
});

test("an error of the question for the document fails with its message", async () => {
  await withPage(pageThat({ goesTo: "/other.html", error: NAVIGATED, treeError: OTHER }), (cdp) =>
    assert.rejects(cdp.clickAt(10, 10), /Page.getFrameTree: Internal error/)
  );
});

test("another protocol error after a click fails with its message", async () => {
  await withPage(pageThat({ error: OTHER }), (cdp) => assert.rejects(cdp.clickAt(10, 10), /Internal error/));
});

test("another protocol error fails also when the page navigated", async () => {
  await withPage(pageThat({ goesTo: "/other.html", error: OTHER }), (cdp) =>
    assert.rejects(cdp.clickAt(10, 10), /Internal error/)
  );
});

test("a call that is not the wait after a click fails when the page navigates", async () => {
  await withPage(pageThat({ goesTo: "/other.html", error: NAVIGATED }), async (cdp) => {
    await cdp.mouse("mouseReleased", 10, 10);
    await assert.rejects(cdp.frame(), /Inspected target navigated or closed/);
  });
});

test("an exception in the page still fails", async () => {
  await withPage(pageThat({}), (cdp) => assert.rejects(cdp.evaluate("throw"), /Uncaught/));
});

test("a call with a result fails with the method and the message", async () => {
  const page = { answer: (method) => (method === "Page.captureScreenshot" ? { error: OTHER } : { result: { data: "x" } }) };
  await withPage(page, async (cdp) => {
    assert.deepEqual(await cdp.call("DOM.getDocument"), { data: "x" });
    await assert.rejects(cdp.call("Page.captureScreenshot"), /Page.captureScreenshot: Internal error/);
  });
});

test("an event of the protocol reaches its listener", async () => {
  const page = {
    answer: () => ({ result: {} }),
    events: (method) => (method === "Runtime.enable" ? [{ method: "Runtime.consoleAPICalled", params: { type: "error" } }, { method: "Other.event", params: {} }] : []),
  };
  await withPage(page, async (cdp) => {
    const seen = [];
    cdp.on("Runtime.consoleAPICalled", (params) => seen.push(params));
    await cdp.send("Runtime.enable");
    assert.deepEqual(seen, [{ type: "error" }]);
  });
});

/** The results of the "another page" checks of links.mjs, on such a page. */
const anotherPage = async (behavior) => {
  const tasks = [];
  linkTasks({ task: (name, run) => tasks.push([name, run]), drawerMarkup: () => "" });
  const results = [];
  const browsers = [];
  for (const [name, run] of tasks.filter(([name]) => name.endsWith(": another page"))) {
    browsers.push([name, run, await open(pageThat(behavior))]);
  }
  // Together: a check that fails waits for 3 s.
  await Promise.all(
    browsers.map(async ([name, run, cdp]) => {
      const tab = { ...cdp, open: async () => {} };
      await run(tab, (what, ok) => results.push([what, ok])).catch((error) => results.push([name, String(error)]));
      await cdp.close();
    })
  );
  assert.equal(results.length, 6);
  return results.filter(([, ok]) => ok !== true);
};

test("the checks of another page pass when the page navigates in the wait", async () => {
  assert.deepEqual(await anotherPage({ goesTo: "/other.html", error: NAVIGATED }), []);
});

test("the checks of another page fail when the link does not navigate", async () => {
  const failed = await anotherPage({});
  assert.equal(failed.length, 6);
  for (const [what, ok] of failed) assert.equal(ok, false, what);
});

test("the checks of another page fail when the link goes to a wrong page", async () => {
  const failed = await anotherPage({ goesTo: "/wrong.html", error: NAVIGATED });
  assert.equal(failed.length, 6);
  for (const [what, ok] of failed) assert.equal(ok, false, what);
});
