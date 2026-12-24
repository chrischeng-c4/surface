// A stand-in for Chrome, for the tests of the browser driver cdp.mjs and of the
// probes that use it. A shell script takes the place of the program, and
// `connect` the place of its protocol, so a test needs no browser and does not
// depend on luck.
import { execFile } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

// What Chrome 159 answers to a pending call when the page navigates.
export const NAVIGATED = { code: -32000, message: "Inspected target navigated or closed" };
// The same code: only the message tells the two apart.
export const OTHER = { code: -32000, message: "Internal error" };

/**
 * Write the program that `launch` starts in place of Chrome, and return its
 * path. It adds its pid and its profile folder to the file `STAND_IN_LOG`, if
 * that is set. `slow` never writes the port file, so the start does not end.
 * `stubborn` ignores SIGTERM and SIGHUP. `helper` has a second process that, as the network
 * process of Chrome, ends after the first one and still writes into the profile.
 */
export const standInChrome = (dir, { slow = false, stubborn = false, helper = false } = {}) => {
  const path = join(dir, `chrome${slow ? "-slow" : ""}${stubborn ? "-stubborn" : ""}${helper ? "-helper" : ""}`);
  // One file for all tests: a Mac checks each new program at its first start.
  if (existsSync(path)) return path;
  writeFileSync(
    path,
    `#!/bin/sh
${stubborn ? "trap '' TERM HUP" : ""}
for arg; do
  case "$arg" in --user-data-dir=*) profile="\${arg#*=}" ;; esac
done
[ -z "$STAND_IN_LOG" ] || echo "browser $$ $profile" >> "$STAND_IN_LOG"
${slow ? "" : `echo 1 > "$profile/DevToolsActivePort"`}
${
  helper
    ? `(
  while kill -0 $$ 2>/dev/null; do sleep 0.05; done
  sleep 0.3
  mkdir -p "$profile/Default"
  echo "helper ended" >> "$STAND_IN_LOG"
) &`
    : ""
}
# Not for ever: a test that is ended by force cannot stop it.
i=0; while [ $i -lt 300 ]; do sleep 1 >/dev/null; i=$((i+1)); done
`,
    { mode: 0o755 }
  );
  return path;
};

/**
 * Answer for the protocol. `page` returns the page behind the next connection:
 * its `answer(method, params)` gives the answer to a call, or nothing for a
 * call that stays open, and `events(method)` the events that come before it.
 */
export const connect = (page) => {
  globalThis.fetch = async () => ({ json: async () => [{ type: "page", webSocketDebuggerUrl: "ws://stand-in" }] });
  globalThis.WebSocket = class extends EventTarget {
    page = page();
    constructor() {
      super();
      queueMicrotask(() => this.dispatchEvent(new Event("open")));
    }
    tell(message) {
      queueMicrotask(() => this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify(message) })));
    }
    send(text) {
      const { id, method, params } = JSON.parse(text);
      const answer = this.page.answer(method, params);
      for (const event of this.page.events?.(method) ?? []) this.tell(event);
      if (answer) this.tell({ id, ...answer });
    }
    close() {}
  };
};

const lib = new URL(".", import.meta.url);

/**
 * How long a test waits for a probe to end. The steps of a probe to close its
 * browser take 7 seconds at most.
 */
const LIMIT = 30_000;

/**
 * Start a probe as a program of its own, with the stand-in. `page` is the text
 * of a JavaScript expression that makes the page. Its temporary folder is
 * `tmp`, which is empty when the probe left nothing behind. `atSpawn` is a
 * signal that the probe gets before `spawn` has returned its first browser. With
 * `terminal` the probe runs in a terminal that closes when `program.stdin` ends,
 * and it writes a line there every few milliseconds.
 */
export const startProbe = (dir, script, args, page, { env = {}, atSpawn, terminal = false, ...chrome } = {}) => {
  const home = mkdtempSync(join(dir, "run-"));
  const tmp = join(home, "tmp");
  mkdirSync(tmp);
  const log = join(home, "log");
  writeFileSync(log, "");
  const preload = join(home, "preload.mjs");
  writeFileSync(
    preload,
    `import { appendFileSync, readFileSync } from "node:fs";
import childProcess from "node:child_process";
import { syncBuiltinESMExports } from "node:module";
import { connect, NAVIGATED, OTHER } from ${JSON.stringify(new URL("stand-in.mjs", lib).href)};
const log = (line) => appendFileSync(${JSON.stringify(log)}, line + "\\n");
log("probe " + process.pid);
connect(() => (${page}));
if (${terminal}) {
  setInterval(() => {
    console.log("a line");
    console.error("a line");
    log("wrote");
  }, 5);
}
const { spawn } = childProcess;
if (${JSON.stringify(atSpawn ?? null)}) {
  childProcess.spawn = (...args) => {
    const child = spawn(...args);
    // Until the stand-in has written its pid, 60 s at most.
    const pause = new Int32Array(new SharedArrayBuffer(4));
    for (let i = 0; i < 6000 && !readFileSync(${JSON.stringify(log)}, "utf8").includes("browser "); i += 1) Atomics.wait(pause, 0, 0, 10);
    process.kill(process.pid, ${JSON.stringify(atSpawn ?? null)});
    return child;
  };
  syncBuiltinESMExports();
}
`
  );
  let program;
  let over;
  const done = new Promise((settle) => {
    const command = [process.execPath, "--import", pathToFileURL(preload).href, resolve(fileURLToPath(lib), "..", script), ...args];
    if (terminal) command.unshift("python3", fileURLToPath(new URL("hangup.py", lib)));
    program = execFile(
      command[0],
      command.slice(1),
      { env: { ...process.env, TMPDIR: tmp, CHROME: standInChrome(dir, chrome), STAND_IN_LOG: log, ...env } },
      (error, stdout, stderr) => settle((over = { code: program.exitCode, signal: program.signalCode, out: stdout + stderr }))
    );
  });
  const lines = (word) => readFileSync(log, "utf8").split("\n").filter((line) => line.startsWith(word));
  const browsers = () => lines("browser ").map((line) => line.split(" ")).map(([, pid, profile]) => ({ pid: Number(pid), profile }));
  /** End the probe and its browsers, by the pids that they wrote themselves. */
  const end = () => {
    const running = program.exitCode === null && program.signalCode === null;
    // In a terminal the probe is a child of `program`, which ends right after
    // it: only while `program` runs is the pid of the probe taken as its own.
    if (terminal && running) for (const line of lines("probe ")) kill(Number(line.split(" ")[1]));
    for (const { pid } of browsers()) kill(pid);
    if (running) program.kill("SIGKILL");
  };
  /**
   * How the program ended. When it takes longer than `limit` ms, it and its
   * browsers are ended and this fails: no test waits without a limit.
   */
  const ended = async (what, limit = LIMIT) => {
    let timer;
    const late = new Promise((r) => (timer = setTimeout(r, limit)));
    const result = await Promise.race([done, late]);
    clearTimeout(timer);
    if (result) return result;
    end();
    throw new Error(`${what} did not end within ${limit / 1000} s`);
  };
  /** End what a failed test left. */
  const clean = () => {
    end();
    rmSync(home, { recursive: true, force: true });
  };
  return { program, ended, over: () => over, lines, browsers, tmp, clean };
};

const kill = (pid) => {
  if (isAlive(pid)) process.kill(pid, "SIGKILL");
};

export const isAlive = (pid) => {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
};

/** What is left of the browsers of a probe: living processes and folders. */
export const leftovers = ({ browsers }) =>
  browsers().flatMap(({ pid, profile }) => [...(isAlive(pid) ? [`process ${pid}`] : []), ...(existsSync(profile) ? [profile] : [])]);
