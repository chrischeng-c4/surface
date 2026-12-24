// A headless Chrome driven over the DevTools Protocol, with trusted key and
// mouse input (no npm dependencies). Used by all probes in scripts/.
//
// SIGHUP, SIGINT and SIGTERM close the browsers that this program started,
// remove their profiles and end the program (issue 603, docs/verification.md).
//
// Set CHROME to the Chrome or Chromium binary (default: the macOS Google Chrome
// app) and CHROME_NO_SANDBOX where the sandbox cannot start. Each launch uses a
// new temporary profile and a free port (CDP_PORT fixes the port).
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { spawn } from "node:child_process";
import { constants, tmpdir } from "node:os";
import { join } from "node:path";

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Poll `probe` until it returns a truthy value. */
export const until = async (what, probe, timeout = 10000) => {
  const end = Date.now() + timeout;
  for (;;) {
    let value;
    try {
      value = await probe();
    } catch {}
    if (value) return value;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
    await sleep(10);
  }
};

export const KEYS = {
  Tab: { code: "Tab", keyCode: 9 },
  Enter: { code: "Enter", keyCode: 13, text: "\r" },
  Space: { code: "Space", keyCode: 32, text: " ", key: " " },
  Escape: { code: "Escape", keyCode: 27 },
  ArrowLeft: { code: "ArrowLeft", keyCode: 37 },
  ArrowUp: { code: "ArrowUp", keyCode: 38 },
  ArrowRight: { code: "ArrowRight", keyCode: 39 },
  ArrowDown: { code: "ArrowDown", keyCode: 40 },
  End: { code: "End", keyCode: 35 },
  Home: { code: "Home", keyCode: 36 },
  PageUp: { code: "PageUp", keyCode: 33 },
  PageDown: { code: "PageDown", keyCode: 34 },
  d: { code: "KeyD", keyCode: 68, text: "d" },
  e: { code: "KeyE", keyCode: 69, text: "e" },
  ...Object.fromEntries(
    Array.from("0123456789", (d) => [d, { code: `Digit${d}`, keyCode: 48 + Number(d), text: d }])
  ),
};

/** An answer of the protocol with `error`: it has no result. */
class ProtocolError extends Error {
  constructor(method, { code, message }) {
    super(`${method}: ${message} (${code})`);
    this.reason = message;
  }
}

/** Chrome answers this to a pending call when the page navigates. Its text allows a closed page too. */
const PAGE_GONE = "Inspected target navigated or closed";

/** Collects PASS and FAIL lines. */
export const checker = () => {
  const results = [];
  const check = (name, ok, detail = "") => {
    results.push(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` (${detail})` : ""}`);
  };
  return { results, check };
};

/** The browsers that this program started and has not closed. */
const running = new Set();
let stopping = false;
const never = () => new Promise(() => {});

/** Wait for `promise`, `ms` at most. No timer stays behind to hold the program. */
const within = async (promise, ms) => {
  let timer;
  await Promise.race([promise, new Promise((r) => (timer = setTimeout(r, ms)))]);
  clearTimeout(timer);
};

/** Close a browser of this program, and remove its profile. */
const end = (browser) =>
  (browser.ended ||= (async () => {
    const { chrome, userDataDir } = browser;
    const exited = new Promise((r) => chrome.once("exit", r));
    for (const signal of ["SIGTERM", "SIGKILL"]) {
      // False when it has ended, or did not start.
      if (!chrome.kill(signal)) break;
      await within(exited, 1000);
    }
    // Its helper processes end a moment later, and a file that they still write
    // would bring the folder back.
    await within(browser.allEnded, 5000);
    running.delete(browser);
    try {
      rmSync(userDataDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 50 });
    } catch (error) {
      console.error(`could not remove ${userDataDir}: ${error.message}`);
    }
  })());

const stop = async (signal) => {
  if (stopping) return;
  stopping = true;
  await Promise.all([...running].map(end));
  process.exit(128 + constants.signals[signal]);
};

/** On the first launch: a program that starts no browser needs none of this. */
const closeWithProgram = () => {
  if (process.listeners("SIGTERM").includes(stop)) return;
  for (const signal of ["SIGHUP", "SIGINT", "SIGTERM"]) process.on(signal, stop);
  // A write fails after the terminal has closed or the reader of a pipe has
  // ended. Without a listener that ends the program before it has closed all.
  for (const output of [process.stdout, process.stderr]) output.on("error", () => {});
  process.on("exit", () => running.forEach(({ chrome }) => chrome.kill()));
};

/**
 * Start a browser. `args` are more Chrome switches. While the program stops, no
 * browser starts, and a start that breaks off does not end the program first.
 */
export const launch = async (options) => {
  if (stopping) return never();
  const browser = start(options);
  try {
    return await connect(browser);
  } catch (error) {
    await end(browser);
    if (stopping) return never();
    throw error;
  }
};

const start = ({ name = "surface-cdp", args = [] } = {}) => {
  // First: a signal that comes during the lines below waits until the browser
  // is in `running`.
  closeWithProgram();
  const userDataDir = mkdtempSync(join(tmpdir(), `${name}-`));
  const chrome = spawn(
    process.env.CHROME || "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    [
      "--headless=new",
      ...(process.env.CHROME_NO_SANDBOX ? ["--no-sandbox"] : []),
      `--remote-debugging-port=${Number(process.env.CDP_PORT || 0)}`,
      `--user-data-dir=${userDataDir}`,
      // A desktop with a mouse on every machine. Headless Chrome on Linux
      // reports none, and then `(hover: hover)` rules do not apply.
      "--blink-settings=primaryHoverType=2,availableHoverTypes=2,primaryPointerType=4,availablePointerTypes=4",
      "--no-first-run",
      ...args,
      "about:blank",
    ],
    // The helper processes of Chrome inherit this pipe. It ends with the last of
    // them, and then `close` comes. Nobody needs its text.
    { stdio: ["ignore", "pipe", "ignore"] }
  );
  chrome.stdout?.resume();
  const browser = { chrome, userDataDir, allEnded: new Promise((r) => chrome.once("close", r)) };
  chrome.on("error", (e) => (browser.spawnError = e));
  running.add(browser);
  return browser;
};

/** Wait for the browser to start, and connect to its page. */
const connect = async (browser) => {
  // Chrome writes the port it listens on into its profile.
  const port = await until(
    "Chrome to start",
    () => {
      if (browser.spawnError) return "failed";
      return readFileSync(join(browser.userDataDir, "DevToolsActivePort"), "utf8").split("\n")[0];
    },
    30000
  );
  if (browser.spawnError) throw browser.spawnError;
  const page = await until("a page target", async () =>
    (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === "page")
  );
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r, reject) => {
    ws.addEventListener("open", r);
    ws.addEventListener("error", reject);
  });
  let nextId = 1;
  const pending = new Map();
  const listeners = new Map();
  ws.addEventListener("message", (e) => {
    const msg = JSON.parse(e.data);
    if (msg.id && pending.has(msg.id)) {
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
    } else {
      listeners.get(msg.method)?.(msg.params);
    }
  });
  /** Call `listener` with the parameters of each event of this method. One for each method. */
  const on = (method, listener) => listeners.set(method, listener);
  /** The answer as it comes, also one with `error`. */
  const send = (method, params = {}) =>
    new Promise((resolve) => {
      const id = nextId++;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
    });
  /** The result of a call. It fails with the message of the protocol. */
  const call = async (method, params) => {
    const answer = await send(method, params);
    if (answer.error) throw new ProtocolError(method, answer.error);
    return answer.result;
  };
  await send("Page.bringToFront");
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
  const evaluate = async (expression) => {
    const r = await call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
    return r.result.value;
  };
  /** Wait until the page has drawn the effect of what was done. */
  const frame = () =>
    evaluate("new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true))))");
  /** `modifiers` is the DevTools bit mask: 8 is Shift. */
  const press = async (key, modifiers = 0) => {
    const k = KEYS[key];
    const name = k.key || key;
    await send("Input.dispatchKeyEvent", {
      type: k.text ? "keyDown" : "rawKeyDown",
      modifiers,
      key: name,
      code: k.code,
      windowsVirtualKeyCode: k.keyCode,
      text: k.text,
    });
    await send("Input.dispatchKeyEvent", { type: "keyUp", modifiers, key: name, code: k.code, windowsVirtualKeyCode: k.keyCode });
    await frame();
  };
  const mouse = (type, x, y, extra = {}) => send("Input.dispatchMouseEvent", { type, x, y, ...extra });
  /** The document in the page. Another one after a navigation, but not after a change of the hash. */
  const documentId = async () => (await call("Page.getFrameTree")).frameTree.frame.loaderId;
  /**
   * What `wait` gives, or nothing when the page navigated and took the wait
   * away: Chrome says so, and the document is not `before` (issue 595).
   */
  const orNavigated = async (before, wait) => {
    try {
      return await wait();
    } catch (error) {
      if (error.reason !== PAGE_GONE || (await documentId()) === before) throw error;
    }
  };
  const clickAt = async (x, y) => {
    const before = await documentId();
    for (const type of ["mousePressed", "mouseReleased"]) await mouse(type, x, y, { button: "left", clickCount: 1 });
    await orNavigated(before, frame);
  };
  /** The center of the first element that matches, or null. */
  const center = (selector) =>
    evaluate(
      `(() => { const e = document.querySelector(${JSON.stringify(selector)}); if (!e) return null; const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`
    );
  const clickOn = async (selector) => {
    const at = await center(selector);
    if (!at) throw new Error(`nothing matches ${selector}`);
    await clickAt(...at);
  };
  const close = async () => {
    ws.close();
    await end(browser);
    // The program ends with the code of the signal, not by itself.
    if (stopping) await never();
  };
  return { send, call, on, evaluate, frame, press, mouse, center, documentId, orNavigated, clickAt, clickOn, close };
};
