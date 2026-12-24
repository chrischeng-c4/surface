// The small copies of the style sheet and the script against the full files, in
// Chrome (issue 569): the same rules after parsing, and the same exports with the
// same names (issue 616).
//
// Usage: node scripts/small-assets-probe.mjs
// Set CHROME as for elements-js-probe.mjs. Exits 1 when a check fails.
import { readFileSync } from "node:fs";
import { checker, launch } from "./lib/cdp.mjs";

const root = new URL("../crates/surface-material-html/assets/", import.meta.url);
const read = (path) => readFileSync(new URL(path, root), "utf8");
const { evaluate, close } = await launch({ name: "surface-small-assets" });
const { results, check } = checker();

// The browser writes each rule in its own form, so only a real difference shows.
// It keeps the spaces of custom properties, so runs of spaces count as one, but
// not in a string. The text of a rule holds the rules inside it.
const rules = async (css) => {
  const text = await evaluate(`(() => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(${JSON.stringify(css)});
    return [...sheet.cssRules].map((rule) => rule.cssText).join(" ");
  })()`);
  return text
    .replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\s+/g, (part) => (part.trim() ? part : " "))
    .split(/(?<=[{};])/);
};
const [full, small] = [await rules(read("css/surface-material.css")), await rules(read("css/surface-material.min.css"))];
const at = full.findIndex((rule, i) => rule !== small[i]);
check("the style sheet has rules and values", full.length > 1000, `${full.length}`);
check("the small style sheet has the same rules and values", at < 0 && full.length === small.length, `${full.length} and ${small.length}, first difference: ${full[at]} | ${small[at]}`);

// `import()` parses the file as a module, as a page does.
const exports = (js) =>
  evaluate(`(async () => {
    const url = URL.createObjectURL(new Blob([${JSON.stringify(js)}], { type: "text/javascript" }));
    const names = (value) => typeof value === "function" ? value.name + " " + Object.getOwnPropertyNames(value.prototype ?? {}).sort().join() : typeof value;
    return Object.entries(await import(url)).map(([key, value]) => key + ": " + names(value));
  })()`);
const [a, b] = [await exports(read("js/surface-elements.js")), await exports(read("js/surface-elements.min.js"))];
check("the script has exports", a?.length > 20, `${a?.length}`);
check("the small script has the same exports, class names and methods", JSON.stringify(a) === JSON.stringify(b), `${JSON.stringify(b)?.slice(0, 200)}`);

await close();
console.log(results.join("\n"));
process.exit(results.some((line) => line.startsWith("FAIL")) ? 1 : 0);
