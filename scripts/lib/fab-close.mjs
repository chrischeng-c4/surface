// Issue 509, item 12: the button of an open FAB menu is a close button. It
// keeps its name; `aria-expanded` and the look say that the menu is open. The
// colors of each palette are in the computed style check, family `fab-close`.
import { sleep } from "./cdp.mjs";

const TOGGLE = `document.querySelector("[data-sm-fab-toggle]")`;
/** Name, expanded, corner, icon size, width, height and the shown icon of the toggle. */
const STATE = `(() => { const b = ${TOGGLE}, r = b.getBoundingClientRect(), i = b.querySelector("span:not([hidden]) > svg"); return [b.getAttribute("aria-label"), b.getAttribute("aria-expanded"), getComputedStyle(b).borderTopLeftRadius, getComputedStyle(i).width, r.width, r.height, i.parentElement.className.replace("sm-fab-menu__icon-", "")].join(); })()`;
const CLOSED = "Create,false,16px,24px,56,56,open";
const OPEN = "Create,true,28px,20px,56,56,close";
const PLACE = `(({ x, y }) => [x, y].join())(${TOGGLE}.getBoundingClientRect())`;
/** Click, and name the transitions of the shape and the colors that start. One
 * script: a second call could come after they have ended. */
const CLICK_MOVING = `(() => { const b = ${TOGGLE}; getComputedStyle(b).borderTopLeftRadius; b.click(); getComputedStyle(b).borderTopLeftRadius; return [...new Set(b.getAnimations().map((a) => a.transitionProperty).filter((p) => ["border-top-left-radius", "background-color", "color"].includes(p)))].sort().join(" "); })()`;
const FILL = `getComputedStyle(${TOGGLE}).backgroundColor`;

export const fabCloseChecks = async ({ check, family, loadPlain, loadScripted, upgrade, send, evaluate, press, clickOn }) => {
  const reader = (name) => async (expected, script = STATE) => {
    await sleep(30);
    const got = await evaluate(script);
    check(`509 FAB close: ${name}`, got === expected, got === expected ? "" : `got "${got}", expected "${expected}"`);
  };
  const motion = (value) =>
    send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value }] });
  // The states are read at their end.
  await motion("reduce");

  await loadPlain(family["fab-menu-closed"]);
  await reader("closed without the script")(CLOSED);
  await loadPlain(family["fab-menu"]);
  await reader("open by the server, without the script")(OPEN);

  await loadScripted(family["fab-menu-closed"]);
  await reader("closed")(CLOSED);
  const place = await evaluate(PLACE);
  await clickOn("[data-sm-fab-toggle]");
  await reader("opened by a click")(OPEN);
  await reader("the close button is where the FAB was")(place, PLACE);
  await clickOn("[data-sm-fab-toggle]");
  await reader("closed by a click")(CLOSED);
  await evaluate(`${TOGGLE}.focus(); true`);
  await press("ArrowDown");
  await reader("opened by a key")(OPEN);
  await press("Escape");
  await reader("closed by Escape")(CLOSED);

  await loadScripted(family["fab-menu"]);
  await reader("open by the server")(OPEN);
  await clickOn("[data-sm-fab-toggle]");
  await reader("open by the server, closed by a click")(CLOSED);

  // Decision 0007: the application shows or hides the list.
  await loadScripted(family["fab-menu-closed"]);
  await evaluate(`document.querySelector('[role="menu"]').hidden = false; true`);
  await reader("shown by the application")(OPEN);
  await evaluate(`document.querySelector('[role="menu"]').hidden = true; true`);
  await reader("hidden by the application")(CLOSED);

  await loadPlain(family["fab-menu-closed"]);
  await evaluate(`document.querySelector('[role="menu"]').hidden = false; true`);
  await upgrade();
  await reader("shown by the application before the element starts")(OPEN);

  // A host may disable the button while its menu is open.
  await loadScripted(family["fab-menu-closed"]);
  await evaluate(`${TOGGLE}.disabled = true; true`);
  const disabled = await evaluate(FILL);
  await loadScripted(family["fab-menu"]);
  await evaluate(`${TOGGLE}.disabled = true; true`);
  await reader("a disabled open button looks disabled")(disabled, FILL);
  await loadScripted(family["fab-menu"]);
  await evaluate(`${TOGGLE}.setAttribute("aria-disabled", "true"); true`);
  await reader("an open button with aria-disabled looks disabled")(disabled, FILL);

  for (const [value, expected, name] of [
    ["no-preference", "background-color border-top-left-radius color", "shape and colors move"],
    ["reduce", "", "reduced motion changes them at once"],
  ]) {
    await motion(value);
    await loadScripted(family["fab-menu-closed"]);
    const got = await evaluate(CLICK_MOVING);
    check(`509 FAB close: ${name}`, got === expected, got === expected ? "" : `got "${got}", expected "${expected}"`);
  }
  await send("Emulation.setEmulatedMedia", { features: [] });
};
