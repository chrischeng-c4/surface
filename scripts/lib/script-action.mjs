// Issue 542: a click on a button with the `Script` action does not send the
// form around it, with and without the script. Part of elements-js-probe.mjs.
import { readFileSync } from "node:fs";

const fixture = readFileSync(
  new URL("../../crates/surface-material-html/tests/fixtures/script_action_542.html", import.meta.url),
  "utf8"
);

export const scriptActionChecks = async ({ check, js, css, send, evaluate }) => {
  for (const script of [true, false]) {
    const where = `542 ${script ? "with" : "without"} the script`;
    await send("Page.navigate", { url: "about:blank" });
    const html = `<!doctype html><html lang="en"><head><style>${css}</style></head><body><form id="form">${fixture}<button id="send">Send</button></form></body></html>`;
    await evaluate(`document.open(); document.write(${JSON.stringify(html)}); document.close();
      window.sent = 0; document.getElementById("form").addEventListener("submit", (e) => { e.preventDefault(); window.sent += 1; }); true`);
    if (script) await evaluate(`(() => { ${js}\n;defineSurfaceElements(); })(); true`);
    const cases = await evaluate(`[...document.querySelectorAll("section")].map((s) => {
      const buttons = [...s.querySelectorAll("button")], before = window.sent;
      buttons.forEach((b) => b.click());
      return [s.dataset.case, buttons.length, window.sent - before]; })`);
    check(`${where}: each component is in the form`, cases.length === 9 && cases.every(([, n]) => n > 0), JSON.stringify(cases));
    for (const [name, , sent] of cases) check(`${where}: ${name} does not send the form`, sent === 0, `sent ${sent}`);
    const sent = await evaluate(`document.getElementById("send").click(); window.sent`);
    check(`${where}: a submit button sends it (control)`, sent === 1, `sent ${sent}`);
  }
};
