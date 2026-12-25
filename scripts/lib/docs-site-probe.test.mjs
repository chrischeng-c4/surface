// Tests of docs-site-probe.mjs: how it shows an error of the browser protocol
// (issue 608). They start the probe with a stand-in for Chrome, so they need no
// browser and no built site. The checks of the probe need both.
//
// Usage: node --test scripts/lib/docs-site-probe.test.mjs
import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, describe, test } from "node:test";
import { leftovers, startProbe } from "./stand-in.mjs";

const dir = mkdtempSync(join(tmpdir(), "surface-docs-probe-test-"));
after(() => rmSync(dir, { recursive: true, force: true }));
writeFileSync(join(dir, "index.html"), "");

/**
 * The first page of the site. The first question whether it has loaded gets
 * `loading`, if that is an error. `navigates` gives it a new document. Then
 * each value is a box, and the calls in `failing` get another error.
 */
const page = ({ loading = "null", navigates = true, failing }) => `{
  loaderId: "first",
  loading: null,
  answer(method, params) {
    if (method === "Page.navigate" && params.url !== "about:blank") {
      this.loading = ${loading};
      if (${navigates}) this.loaderId = "second";
    }
    if (method === "Page.getFrameTree") return { result: { frameTree: { frame: { id: "main", loaderId: this.loaderId } } } };
    if (method === "Runtime.evaluate" && params.expression.includes("document.readyState")) {
      const error = this.loading;
      this.loading = null;
      return error ? { error } : { result: { result: { value: true } } };
    }
    if (${JSON.stringify(failing)}.includes(method)) return { error: OTHER };
    return { result: { result: { value: { x: 0, y: 0, width: 1, height: 1, scale: 1 } } } };
  },
}`;

/** The line of the check that fails when the probe stops early. */
const stopsWith = async (options) => {
  const probe = startProbe(dir, "docs-site-probe.mjs", [dir], page(options));
  try {
    const { code, out } = await probe.ended("the docs site probe");
    assert.equal(code, 1, out);
    assert.deepEqual(leftovers(probe), []);
    assert.deepEqual(readdirSync(probe.tmp), []);
    assert.match(out, /0 passed, 1 failed/);
    return out.split("\n").find((line) => line.startsWith("FAIL probe ran to the end"));
  } finally {
    probe.clean();
  }
};

describe("the docs site probe", { concurrency: 4 }, () => {
  test("shows the message of the protocol when a question to the page fails", async () => {
    const line = await stopsWith({ failing: ["Runtime.evaluate"] });
    assert.match(line, /Runtime\.evaluate: Internal error \(-32000\)/);
    assert.match(line, /dataset\.gpu === 'ready'/, "the question");
  });

  test("shows the message of the protocol when another call fails", async () => {
    assert.match(await stopsWith({ failing: ["Page.captureScreenshot"] }), /Page\.captureScreenshot: Internal error \(-32000\)/);
  });

  test("goes on when the page navigates in the wait for it to load", async () => {
    // It comes to the next question, which fails.
    assert.match(await stopsWith({ loading: "NAVIGATED", failing: ["Runtime.evaluate"] }), /Runtime\.evaluate: Internal error/);
  });

  test("fails on the same error when the page has the same document", async () => {
    const line = await stopsWith({ loading: "NAVIGATED", navigates: false, failing: ["Runtime.evaluate"] });
    assert.match(line, /Runtime\.evaluate: Inspected target navigated or closed/);
  });

  test("fails on another error in that wait, also when the page navigated", async () => {
    const line = await stopsWith({ loading: `{ code: -32000, message: "Not this one" }`, failing: [] });
    assert.match(line, /Runtime\.evaluate: Not this one/);
  });
});
