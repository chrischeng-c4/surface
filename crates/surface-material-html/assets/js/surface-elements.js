// Surface Material Light-DOM Custom Elements (zero-dependency ES module).
// Strict CSP-safe: no dynamic code evaluation, no HTML string injection, no inline styles.
// Works progressively on top of server-rendered semantic HTML without Shadow DOM.

/**
 * Shared registry of Surface Light-DOM custom element constructors.
 *
 * @type {Map<string, CustomElementConstructor>}
 */
export const SURFACE_ELEMENT_REGISTRY = new Map();

/**
 * Base Light-DOM custom element with automatic AbortController teardown.
 *
 * An application may put new server HTML inside the element (issue 549). When
 * one of the `parts` is another node than before, the element mounts again.
 */
export class SurfaceElement extends HTMLElement {
  /**
   * Selectors of the nodes that `mount` holds. Empty: nothing is watched.
   * @type {string[]}
   */
  static parts = [];

  constructor() {
    super();
    /** @type {AbortController | null} */
    this._abort = null;
  }

  connectedCallback() {
    this._start(false);
  }

  /** @param {boolean} again The element stayed and a part of it is new. */
  _start(again) {
    this._teardown();
    if (again) {
      this.unmount();
      this._replaced();
    }
    this._abort = new AbortController();
    const { signal } = this._abort;
    this.mount(signal, again);
    this._watchParts(signal);
  }

  /**
   * It looks after `mount`, so what `mount` changes does not start it again.
   * @param {AbortSignal} signal
   */
  _watchParts(signal) {
    const { parts } = /** @type {typeof SurfaceElement} */ (this.constructor);
    if (!parts.length || typeof MutationObserver !== "function") return;
    const held = parts.map((selector) => this.querySelector(selector));
    const observer = new MutationObserver(() => {
      if (parts.some((selector, i) => this.querySelector(selector) !== held[i])) this._start(true);
      this.contentChanged();
    });
    observer.observe(this, { childList: true, subtree: true });
    signal.addEventListener("abort", () => observer.disconnect(), { once: true });
  }

  disconnectedCallback() {
    this._teardown();
    this.unmount();
  }

  /**
   * Override in subclasses to bind Light-DOM listeners with `signal`.
   * @param {AbortSignal} _signal
   * @param {boolean} [_again] A part was replaced, see `parts`.
   */
  mount(_signal, _again) {}

  /** Before a new `mount`: finish what the listeners of the old one would have. */
  _replaced() {}

  /** Nodes below the element came or went, and it mounted again if it had to. */
  contentChanged() {}

  /** Override in subclasses for optional cleanup beyond AbortSignal listeners. */
  unmount() {}

  _teardown() {
    if (this._abort) {
      this._abort.abort();
      this._abort = null;
    }
  }
}

/**
 * Register a Light-DOM custom element idempotently.
 * Safe to call in SSR/non-DOM environments and safe across duplicate imports.
 *
 * @param {string} tagName
 * @param {CustomElementConstructor} ElementClass
 */
export function registerSurfaceElement(tagName, ElementClass) {
  SURFACE_ELEMENT_REGISTRY.set(tagName, ElementClass);
  if (typeof customElements !== "undefined" && !customElements.get(tagName)) {
    customElements.define(tagName, ElementClass);
  }
}

const INTERACTIVE_SELECTOR =
  "a[href], button, input, select, textarea, summary, label, [tabindex]:not([tabindex='-1'])";

const FOCUSABLE_SELECTOR =
  "a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex='-1'])";

// The control that a tooltip describes. A disabled one stays the same control,
// so that a tooltip that waits does not start again.
const TOOLTIP_CONTROL =
  "a[href], button, input, select, textarea, [tabindex]:not([tabindex='-1'])";

const OPEN_INNER_OVERLAY_SELECTOR =
  ".sm-menu--open, .sm-split-button--open, .sm-fab-menu--open, .sm-tooltip--open, .sm-search--open, .sm-date-picker--open";

const TYPEAHEAD_TIMEOUT_MS = 500;
const VIEWPORT_SAFE_INSET = 8;

/**
 * Count extended grapheme clusters, matching Rust `unicode-segmentation`.
 * @param {string} text
 * @returns {number}
 */
function countGraphemes(text) {
  if (!text) return 0;
  if (typeof Intl !== "undefined" && typeof Intl.Segmenter === "function") {
    const segmenter = new Intl.Segmenter(undefined, { granularity: "grapheme" });
    let count = 0;
    for (const _ of segmenter.segment(text)) {
      count += 1;
    }
    return count;
  }
  return Array.from(text).length;
}

/**
 * Escape a string for safe inclusion inside a CSS attribute value selector.
 * @param {string} value
 * @returns {string}
 */
function escapeAttrValue(value) {
  if (typeof CSS !== "undefined" && typeof CSS.escape === "function") {
    return CSS.escape(value);
  }
  return value.replace(/["\\]/g, "\\$&");
}

/**
 * @param {Element} el
 * @returns {boolean}
 */
function isDisabledEl(el) {
  return (
    el.hasAttribute("disabled") || el.getAttribute("aria-disabled") === "true"
  );
}

/**
 * @param {Element} el
 * @returns {boolean}
 */
function isRtl(el) {
  return (
    typeof getComputedStyle === "function" &&
    getComputedStyle(el).direction === "rtl"
  );
}

/**
 * @returns {boolean}
 */
function prefersReducedMotion() {
  return (
    typeof matchMedia === "function" &&
    matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/**
 * @returns {boolean}
 */
function supportsHover() {
  return (
    typeof matchMedia !== "function" || matchMedia("(hover: hover)").matches
  );
}

/**
 * Whether `el` has keyboard (`:focus-visible`) focus. Browsers without the
 * selector count every focus as visible.
 * @param {EventTarget | null} el
 * @returns {boolean}
 */
function isFocusVisible(el) {
  if (!(el instanceof Element)) return false;
  try {
    return el.matches(":focus-visible");
  } catch (_error) {
    return true;
  }
}

/**
 * Whether `el` edits text, so arrow, Home and End keys move its caret.
 * @param {Element} el
 * @returns {boolean}
 */
function isTextEntry(el) {
  if (el instanceof HTMLElement && el.isContentEditable) return true;
  if (el.tagName === "TEXTAREA") return true;
  if (el.tagName !== "INPUT") return false;
  const type = (el.getAttribute("type") || "text").toLowerCase();
  return ![
    "button",
    "checkbox",
    "color",
    "file",
    "hidden",
    "image",
    "radio",
    "reset",
    "submit",
  ].includes(type);
}

/**
 * Check if an inner anchored overlay that holds focus is open inside a modal
 * container (used for Escape layer isolation).
 *
 * Only an overlay that contains `document.activeElement` counts. An overlay
 * that stayed open after focus left it cannot receive the Escape key, so it
 * must not stop the outer layer from closing.
 * @param {Element} container
 * @returns {boolean}
 */
function hasOpenInnerOverlay(container) {
  return findFocusedInnerOverlay(container) !== null;
}

/**
 * @param {Element} container
 * @returns {Element | null}
 */
function findFocusedInnerOverlay(container) {
  const active = typeof document !== "undefined" ? document.activeElement : null;
  if (!active) return null;
  for (const overlay of container.querySelectorAll(OPEN_INNER_OVERLAY_SELECTOR)) {
    if (overlay.contains(active)) return overlay;
  }
  return null;
}

/**
 * A close request (`cancel` event without a key, such as the Android back
 * gesture) on a modal: close the focused inner overlay first by sending it
 * the Escape key its own handler listens for.
 * @param {Element} container
 * @param {Event} event
 */
function closeInnerOverlayOnCancel(container, event) {
  if (!hasOpenInnerOverlay(container)) return;
  event.preventDefault();
  const active = document.activeElement;
  if (active) {
    active.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })
    );
  }
}

/**
 * Close an overlay when focus leaves its host element.
 * @param {Element} host
 * @param {() => void} close
 * @param {AbortSignal} signal
 */
function closeOnFocusOut(host, close, signal) {
  // A press inside the host can blur to `<body>` (a non-focusable option)
  // before its click lands. Keep the overlay open until that click is done.
  let pressInside = false;
  host.addEventListener(
    "pointerdown",
    () => {
      pressInside = true;
    },
    { signal, capture: true }
  );
  const endPress = () => {
    setTimeout(() => {
      pressInside = false;
    }, 0);
  };
  document.addEventListener("pointerup", endPress, { signal, capture: true });
  document.addEventListener("pointercancel", endPress, { signal, capture: true });
  host.addEventListener(
    "focusout",
    (event) => {
      if (pressInside) return;
      const next = /** @type {FocusEvent} */ (event).relatedTarget;
      if (next instanceof Node) {
        if (!host.contains(next)) close();
        return;
      }
      // No related target: focus left the document, or the focused node was
      // removed while its content rebuilt. Decide once focus has settled.
      setTimeout(() => {
        if (!pressInside && !host.contains(document.activeElement)) close();
      }, 0);
    },
    { signal }
  );
}

/** The items that hold, or last held, the Tab stop of their group. */
const ROVING_STOPS = new WeakSet();

/** An item that the application, or the server, marked as selected. */
const CHOSEN_SELECTOR =
  '[aria-selected="true"], [aria-checked="true"], [aria-pressed="true"], .sm-button-group__item--selected';

/**
 * Enforce roving tabindex across a list of composite widget items.
 * @param {HTMLElement[]} items
 * @param {number} activeIndex
 * @param {boolean} shouldFocus
 */
function applyRovingTabindex(items, activeIndex, shouldFocus) {
  if (items.length === 0) return;
  const clamped = ((activeIndex % items.length) + items.length) % items.length;
  for (let i = 0; i < items.length; i += 1) {
    items[i].setAttribute("tabindex", i === clamped ? "0" : "-1");
    if (i === clamped) ROVING_STOPS.add(items[i]);
    else ROVING_STOPS.delete(items[i]);
  }
  if (shouldFocus && items[clamped] instanceof HTMLElement) {
    items[clamped].focus();
  }
}

/**
 * An item that Tab can stop on: enabled, not `hidden` inside its group, and not
 * in a closed disclosure.
 * @param {Element} item
 * @param {Element} root
 */
function canTakeStop(item, root) {
  if (isDisabledEl(item)) return false;
  for (let el = item; el && el !== root; el = el.parentElement) {
    if (el.hasAttribute("hidden")) return false;
    const parent = el.parentElement;
    if (parent instanceof HTMLDetailsElement && !parent.open && el.tagName !== "SUMMARY") {
      return false;
    }
  }
  return true;
}

/**
 * Give a group one Tab stop, and keep it one while the application changes the
 * items. The stop is the focused item, else the current stop, else `fallback`.
 * Only `tabindex` is written, and the observer does not watch it, so it cannot
 * answer its own writes. It stops with `signal`, when the element leaves the
 * page.
 * @param {Element} root
 * @param {() => HTMLElement[]} getItems all items, also the disabled ones
 * @param {AbortSignal} signal
 * @param {(usable: HTMLElement[]) => HTMLElement | undefined} [fallback]
 */
function keepOneTabStop(root, getItems, signal, fallback) {
  const sync = () => {
    const items = getItems();
    const usable = items.filter((el) => canTakeStop(el, root));
    const focused = /** @type {Document} */ (root.getRootNode()).activeElement;
    const stop =
      usable.find((el) => el === focused) ||
      usable.find((el) => ROVING_STOPS.has(el)) ||
      (fallback ? fallback(usable) : usable.find((el) => el.matches(CHOSEN_SELECTOR))) ||
      usable[0];
    for (const el of items) {
      const value = el === stop ? "0" : "-1";
      claimTabIndex(el, value);
      if (el === stop) ROVING_STOPS.add(el);
      else ROVING_STOPS.delete(el);
    }
  };
  sync();
  const observer = new MutationObserver(sync);
  observer.observe(root, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["disabled", "hidden", "aria-disabled", "open"],
  });
  signal.addEventListener("abort", () => observer.disconnect(), { once: true });
}

/**
 * Create a 500ms prefix typeahead matcher for menu-like widgets.
 * @param {() => HTMLElement[]} getItems
 * @param {(item: HTMLElement) => string} getLabel
 * @param {(items: HTMLElement[], index: number) => void} onMatch
 */
function createTypeahead(getItems, getLabel, onMatch) {
  let buffer = "";
  /** @type {ReturnType<typeof setTimeout> | null} */
  let timer = null;

  const reset = () => {
    buffer = "";
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  };

  /**
   * @param {KeyboardEvent} event
   * @returns {boolean} true when consumed by typeahead
   */
  const handleKey = (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return false;
    const key = event.key;
    if (key.length !== 1) return false;
    if (key === " " && buffer.length === 0) return false;

    const items = getItems();
    if (items.length === 0) return false;

    const ch = key.toLowerCase();
    const isRepeat = buffer.length === 1 && buffer === ch;
    const nextBuffer = isRepeat ? ch : buffer + ch;
    buffer = nextBuffer;

    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(reset, TYPEAHEAD_TIMEOUT_MS);

    const activeIdx = items.indexOf(/** @type {HTMLElement} */ (document.activeElement));
    // A single character searches from the next item (WAI-ARIA APG, and the
    // Canvas `MenuTypeahead`); a longer prefix keeps the current item.
    const startIdx =
      nextBuffer.length === 1
        ? (activeIdx + 1) % items.length
        : Math.max(0, activeIdx);

    for (let offset = 0; offset < items.length; offset += 1) {
      const idx = (startIdx + offset) % items.length;
      const label = getLabel(items[idx]).trim().toLowerCase();
      if (label.startsWith(nextBuffer)) {
        event.preventDefault();
        onMatch(items, idx);
        return true;
      }
    }

    if (nextBuffer.length > 1) {
      // Fallback to matching just the newly typed character.
      buffer = ch;
      for (let offset = 1; offset <= items.length; offset += 1) {
        const idx = (Math.max(0, activeIdx) + offset) % items.length;
        const label = getLabel(items[idx]).trim().toLowerCase();
        if (label.startsWith(ch)) {
          event.preventDefault();
          onMatch(items, idx);
          return true;
        }
      }
    }
    return false;
  };

  return { handleKey, reset };
}

let shiftUid = 0;

/**
 * A sideways move for a popup, through a constructable stylesheet, so that a
 * strict style-src CSP allows it.
 * @param {Element} popupEl
 * @param {Element} rootEl
 * @param {AbortSignal} signal
 * @returns {(left: number | null, more?: string) => void} sets `left` in the
 * popup's containing block, with `more` declarations, or gives the place back
 * to the style sheet
 */
function createPopupShift(popupEl, rootEl, signal) {
  const scope = /** @type {Document | ShadowRoot} */ (rootEl.getRootNode());
  if (
    typeof CSSStyleSheet !== "function" ||
    !("replaceSync" in CSSStyleSheet.prototype) ||
    !Array.isArray(scope.adoptedStyleSheets)
  ) {
    return () => {};
  }
  const uid = `p${++shiftUid}`;
  const sheet = new CSSStyleSheet();
  popupEl.setAttribute("data-sm-shift", uid);
  scope.adoptedStyleSheets = [...scope.adoptedStyleSheets, sheet];
  signal.addEventListener(
    "abort",
    () => {
      scope.adoptedStyleSheets = scope.adoptedStyleSheets.filter((x) => x !== sheet);
    },
    { once: true }
  );
  // `left`, not `translate`: Chrome can keep the page wider after a box is
  // translated back inside it.
  return (left, more = "") =>
    sheet.replaceSync(
      left === null ? "" : `[data-sm-shift="${uid}"]{left:${left}px;right:auto${more}}`
    );
}

/**
 * Compute viewport collision flip using `data-sm-placement` and `data-sm-align`
 * attributes, and keep the popup inside the window (zero inline styles).
 * @param {Element} anchorEl
 * @param {Element} popupEl
 * @param {Element} rootEl
 * @param {"below" | "above"} preferredVertical
 * @param {"start" | "end"} preferredAlign
 * @param {(left: number | null) => void} shift
 */
function applyViewportFlip(
  anchorEl,
  popupEl,
  rootEl,
  preferredVertical,
  preferredAlign,
  shift
) {
  if (typeof window === "undefined") return;
  shift(null);
  const anchorRect = anchorEl.getBoundingClientRect();
  const popupRect = popupEl.getBoundingClientRect();
  const vw = window.innerWidth || 0;
  const vh = window.innerHeight || 0;
  // A popup that is not shown, for example in a closed dialog, has no box yet.
  if (vw === 0 || vh === 0 || popupRect.width === 0) return;

  const clip = dialogClipRect(rootEl);
  const spaceBelow = (clip ? clip.bottom : vh - VIEWPORT_SAFE_INSET) - anchorRect.bottom;
  const spaceAbove = anchorRect.top - (clip ? clip.top : VIEWPORT_SAFE_INSET);
  let vertical = preferredVertical;
  if (vertical === "below" && popupRect.height > spaceBelow && spaceAbove > spaceBelow) {
    vertical = "above";
  } else if (vertical === "above" && popupRect.height > spaceAbove && spaceBelow > spaceAbove) {
    vertical = "below";
  }

  // Sideways, as `place_menu` of the canvas: the preferred edge of the
  // trigger, else the other edge, else the preferred one moved inside.
  const left = clip ? clip.left : VIEWPORT_SAFE_INSET;
  const right = clip
    ? clip.right
    : document.documentElement.clientWidth - VIEWPORT_SAFE_INSET;
  const place = (/** @type {"start" | "end"} */ align) => {
    writePlacement(rootEl, `${vertical === "above" ? "top" : "bottom"}-${align}`);
    rootEl.setAttribute("data-sm-align", align);
    const rect = popupEl.getBoundingClientRect();
    return { rect, fits: rect.left >= left - 0.5 && rect.right <= right + 0.5 };
  };
  if (place(preferredAlign).fits) return;
  if (place(preferredAlign === "start" ? "end" : "start").fits) return;
  const { rect } = place(preferredAlign);
  const moved = Math.max(left, Math.min(rect.left, right - rect.width)) - rect.left;
  shift(/** @type {HTMLElement} */ (popupEl).offsetLeft + moved);
}

/**
 * For each popup root: the side that the server or the application wants, and
 * what the script last wrote over it.
 * @type {WeakMap<Element, { wanted: string, written: string }>}
 */
const placements = new WeakMap();

/**
 * The side to try first. A value that the script did not write is a new wish.
 * @param {Element} root
 * @param {string} fallback
 * @returns {string}
 */
function preferredPlacement(root, fallback) {
  const now = root.getAttribute("data-sm-placement") || fallback;
  const known = placements.get(root);
  if (known?.written === now) return known.wanted;
  placements.set(root, { wanted: now, written: now });
  return now;
}

/**
 * @param {Element} root
 * @param {string} placement
 */
function writePlacement(root, placement) {
  root.setAttribute("data-sm-placement", placement);
  const known = placements.get(root);
  if (known) known.written = placement;
}

/**
 * Shared controller for anchored menus (`<surface-menu>`, `<surface-split-button>`, `<surface-fab-menu>`).
 * @param {{
 *   host: HTMLElement,
 *   root: Element,
 *   trigger: HTMLElement,
 *   list: HTMLElement,
 *   openClass: string,
 *   preferredVertical: "below" | "above",
 *   preferredAlign: "start" | "end",
 *   onOpenChange?: (open: boolean) => void,
 *   signal: AbortSignal,
 *   again?: boolean,
 *   standIn?: (lost: Element) => HTMLElement | null,
 *   prefer?: () => ["below" | "above", "start" | "end"],
 * }} cfg
 */
function attachMenuController(cfg) {
  const {
    host,
    root,
    trigger,
    list,
    openClass,
    preferredVertical,
    preferredAlign,
    onOpenChange,
    signal,
    again,
    standIn,
    prefer,
  } = cfg;

  if (list.id) {
    trigger.setAttribute("aria-controls", list.id);
  }
  trigger.setAttribute("aria-haspopup", "menu");

  const isOpen = () => !list.hidden;
  const allItems = () =>
    /** @type {HTMLElement[]} */ (
      Array.from(
        list.querySelectorAll(
          '[role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"]'
        )
      )
    );
  const enabledItems = () => allItems().filter((el) => !isDisabledEl(el));

  const typeahead = createTypeahead(
    enabledItems,
    (el) => el.textContent || "",
    (items, idx) => applyRovingTabindex(items, idx, true)
  );

  const shift = createPopupShift(list, root, signal);
  const place = () => {
    if (isOpen()) {
      const [vertical, align] = prefer?.() ?? [preferredVertical, preferredAlign];
      applyViewportFlip(trigger, list, root, vertical, align, shift);
    }
  };
  /** After the layout settled: a dialog around the menu measures itself first. */
  const placeLater = () => requestAnimationFrame(() => requestAnimationFrame(place));
  window.addEventListener("resize", placeLater, { signal });

  const setOpen = (next, focusIndex, restoreFocus) => {
    list.hidden = !next;
    ownWrites();
    root.classList.toggle(openClass, next);
    trigger.setAttribute("aria-expanded", next ? "true" : "false");
    if (typeof onOpenChange === "function") {
      onOpenChange(next);
    }

    if (next) {
      place();
      const items = enabledItems();
      if (items.length > 0) {
        const targetIdx = typeof focusIndex === "number" ? focusIndex : 0;
        applyRovingTabindex(items, targetIdx, typeof focusIndex === "number");
      }
    } else {
      typeahead.reset();
      if (restoreFocus && trigger.isConnected) {
        trigger.focus();
      }
    }
  };

  trigger.setAttribute("aria-expanded", isOpen() ? "true" : "false");
  if (again) {
    // Only one part may be new; the others follow the list.
    root.classList.toggle(openClass, isOpen());
    onOpenChange?.(isOpen());
  }
  followFocus(host, signal);
  // The application shows or hides the list. The focus does not move into it.
  const ownWrites = followHost(list, signal, { attributeFilter: ["hidden"] }, (records) => {
    if (wasHidden(records) === list.hidden) return;
    setOpen(isOpen(), undefined, list.contains(document.activeElement));
  });
  // A menu that the server rendered open is placed too.
  place();
  placeLater();
  keepOneTabStop(list, allItems, signal, (usable) => usable[0]);

  trigger.addEventListener(
    "click",
    (event) => {
      if (isDisabledEl(trigger)) return;
      event.preventDefault();
      if (isOpen()) {
        setOpen(false, undefined, true);
      } else {
        setOpen(true, 0, false);
      }
    },
    { signal }
  );

  trigger.addEventListener(
    "keydown",
    (event) => {
      if (isDisabledEl(trigger)) return;
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setOpen(true, 0, false);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        const items = enabledItems();
        setOpen(true, Math.max(0, items.length - 1), false);
      }
    },
    { signal }
  );

  // Handle Escape on `root` so any focused descendant inside the open menu
  // container (trigger, list, split-button leading action, etc.) closes the
  // menu first and isolates Escape from enclosing modals.
  root.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Escape" && isOpen() && !event.defaultPrevented) {
        event.preventDefault();
        event.stopPropagation();
        setOpen(false, undefined, true);
      }
    },
    { signal }
  );

  list.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Tab") {
        setOpen(false, undefined, false);
        return;
      }

      const items = enabledItems();
      if (items.length === 0) return;
      const currentIndex = items.indexOf(/** @type {HTMLElement} */ (document.activeElement));

      if (event.key === "ArrowDown") {
        event.preventDefault();
        const next = currentIndex < 0 ? 0 : (currentIndex + 1) % items.length;
        applyRovingTabindex(items, next, true);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        const prev =
          currentIndex < 0
            ? items.length - 1
            : (currentIndex - 1 + items.length) % items.length;
        applyRovingTabindex(items, prev, true);
      } else if (event.key === "Home") {
        event.preventDefault();
        applyRovingTabindex(items, 0, true);
      } else if (event.key === "End") {
        event.preventDefault();
        applyRovingTabindex(items, items.length - 1, true);
      } else {
        typeahead.handleKey(event);
      }
    },
    { signal }
  );

  list.addEventListener(
    "click",
    (event) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const item = target.closest(
        '[role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"]'
      );
      if (!item) return;
      if (isDisabledEl(item)) {
        event.preventDefault();
        return;
      }
      const role = item.getAttribute("role");
      if (role === "menuitemcheckbox") {
        const checked = item.getAttribute("aria-checked") === "true";
        item.setAttribute("aria-checked", checked ? "false" : "true");
        return;
      }
      setOpen(false, undefined, true);
    },
    { signal }
  );

  // A click elsewhere may be what shows the menu.
  let openBefore = false;
  document.addEventListener("click", () => (openBefore = isOpen()), { signal, capture: true });
  document.addEventListener(
    "click",
    (event) => {
      if (!isOpen() || !openBefore) return;
      const target = event.target;
      if (target instanceof Node && !host.contains(target)) {
        setOpen(false, undefined, false);
      }
    },
    { signal }
  );

  signal.addEventListener("abort", () => typeahead.reset());
  /** The focus went away with a part or an item that was replaced. */
  const restoreFocus = () =>
    restoreLostFocus(host, (lost) => {
      const item = isOpen() ? enabledItems().find((el) => ROVING_STOPS.has(el)) : null;
      (standIn?.(lost) || item || trigger).focus({ preventScroll: true });
    });
  return { setOpen, isOpen, restoreFocus };
}

// ---------------------------------------------------------------------------
// Core 10 Custom Elements
// ---------------------------------------------------------------------------

/**
 * `<surface-button>`: Light-DOM enhancement for `.sm-button`.
 * Adds pointer/keyboard press feedback class toggles for Expressive corner morph.
 */
export class SurfaceButtonElement extends SurfaceElement {
  static parts = [".sm-button"];

  mount(signal) {
    const control = this.querySelector(".sm-button");
    if (!control) return;

    const pressOn = () => {
      if (!isDisabledEl(control)) {
        control.classList.add("sm-button--pressing");
      }
    };
    const pressOff = () => {
      control.classList.remove("sm-button--pressing");
    };

    control.addEventListener("pointerdown", pressOn, { signal });
    control.addEventListener("pointerup", pressOff, { signal });
    control.addEventListener("pointercancel", pressOff, { signal });
    control.addEventListener("pointerleave", pressOff, { signal });
    control.addEventListener("blur", pressOff, { signal });

    control.addEventListener(
      "keydown",
      (event) => {
        if (isDisabledEl(control)) return;
        const isButton = control.tagName === "BUTTON";
        if (event.key === "Enter" || (isButton && event.key === " ")) {
          pressOn();
        }
      },
      { signal }
    );

    control.addEventListener(
      "keyup",
      (event) => {
        if (event.key === "Enter" || event.key === " ") {
          pressOff();
        }
      },
      { signal }
    );
  }
}

/**
 * `<surface-text-field>`: Light-DOM enhancement for `.sm-text-field`.
 */
export class SurfaceTextFieldElement extends SurfaceElement {
  static parts = [
    ".sm-text-field",
    ".sm-text-field__input",
    "[data-sm-counter]",
    ".sm-text-field__face",
  ];

  mount(signal, again) {
    const root = this.querySelector(".sm-text-field");
    const input = this.querySelector(".sm-text-field__input");
    if (!root || !input) return;

    const counter = this.querySelector("[data-sm-counter]");
    const face = this.querySelector(".sm-text-field__face");
    const isGrow =
      root.classList.contains("sm-text-field--grow") &&
      input.tagName === "TEXTAREA";
    const supportsFieldSizing =
      typeof CSS !== "undefined" &&
      typeof CSS.supports === "function" &&
      CSS.supports("field-sizing", "content");

    const syncCounter = () => {
      if (!counter) return;
      const maxAttr = counter.getAttribute("data-sm-counter");
      const max = maxAttr ? Number.parseInt(maxAttr, 10) : Number.NaN;
      if (!Number.isFinite(max) || max <= 0) return;
      const count = countGraphemes(input.value);
      counter.textContent = `${count}/${max}`;
      const exceeded = !input.disabled && count > max;
      counter.classList.toggle("sm-text-field__count--error", exceeded);
      root.classList.toggle("sm-text-field--over-limit", exceeded);
    };

    const syncGrowRows = () => {
      if (!isGrow || supportsFieldSizing) return;
      const lines = input.value ? input.value.split("\n").length : 1;
      input.rows = Math.max(1, lines);
    };

    input.addEventListener(
      "input",
      () => {
        syncCounter();
        syncGrowRows();
      },
      { signal }
    );

    if (face) {
      face.addEventListener(
        "click",
        (event) => {
          if (input.disabled) return;
          const target = event.target;
          if (target instanceof Element && target.closest(INTERACTIVE_SELECTOR)) {
            return;
          }
          input.focus();
        },
        { signal }
      );
    }

    // A new counter has the text of the server.
    if (again) syncCounter();
    syncGrowRows();

    if (!counter && (!isGrow || supportsFieldSizing)) return;
    const follow = () => {
      syncCounter();
      syncGrowRows();
    };
    watchWrites(input, "value", signal, follow);
    // The first value of an input is an attribute, that of a textarea its text.
    const parts = { attributeFilter: ["value", "disabled"], childList: true, characterData: true, subtree: true };
    followHost(input, signal, parts, follow);
  }
}

/**
 * `<surface-card>`: Light-DOM enhancement for `.sm-card`.
 */
export class SurfaceCardElement extends SurfaceElement {
  static parts = [".sm-card", ".sm-card--link .sm-card__target"];

  mount(signal) {
    const card = this.querySelector(".sm-card");
    if (!card) return;

    const isPress = card.classList.contains("sm-card--press");
    const isLink = card.classList.contains("sm-card--link");
    if (!isPress && !isLink) return;

    const target = isLink ? card.querySelector(".sm-card__target") : card;
    if (!target) return;

    const isDisabled = () =>
      card.classList.contains("sm-card--disabled") || isDisabledEl(target);

    const pressOn = (event) => {
      if (isDisabled()) return;
      if (isLink && event.target instanceof Element) {
        const interactive = event.target.closest(INTERACTIVE_SELECTOR);
        if (interactive && interactive !== target) return;
      }
      card.classList.add("sm-card--pressing");
    };
    const pressOff = () => {
      card.classList.remove("sm-card--pressing");
    };

    card.addEventListener("pointerdown", pressOn, { signal });
    card.addEventListener("pointerup", pressOff, { signal });
    card.addEventListener("pointercancel", pressOff, { signal });
    card.addEventListener("pointerleave", pressOff, { signal });
    card.addEventListener("blur", pressOff, { signal });

    card.addEventListener(
      "keydown",
      (event) => {
        if (isDisabled()) return;
        if (event.target !== card && event.target !== target) return;
        if (event.key === "Enter" || (isPress && event.key === " ")) {
          card.classList.add("sm-card--pressing");
        }
      },
      { signal }
    );

    card.addEventListener(
      "keyup",
      (event) => {
        if (event.key === "Enter" || event.key === " ") {
          pressOff();
        }
      },
      { signal }
    );
  }
}

/**
 * `<surface-checkbox>`: Light-DOM enhancement for `.sm-checkbox`.
 */
export class SurfaceCheckboxElement extends SurfaceElement {
  static parts = [".sm-checkbox", "input.sm-checkbox__input"];

  mount(signal) {
    const root = this.querySelector(".sm-checkbox");
    const input = this.querySelector("input.sm-checkbox__input");
    if (!root || !input) return;

    const isMixed = () => input.getAttribute("data-sm-indeterminate") === "true";
    if (isMixed()) input.indeterminate = true;
    const ownWrites = followHost(input, signal, { attributeFilter: ["data-sm-indeterminate"] }, () => {
      const mixed = isMixed();
      input.indeterminate = mixed;
      root.classList.toggle("sm-checkbox--indeterminate", mixed);
      if (mixed) input.setAttribute("aria-checked", "mixed");
      else if (input.getAttribute("aria-checked") === "mixed") input.removeAttribute("aria-checked");
    });

    input.addEventListener(
      "change",
      () => {
        input.indeterminate = false;
        input.removeAttribute("data-sm-indeterminate");
        if (input.getAttribute("aria-checked") === "mixed") {
          input.removeAttribute("aria-checked");
        }
        root.classList.remove("sm-checkbox--indeterminate");
        // The application may set `indeterminate` after this.
        ownWrites();
      },
      { signal }
    );
  }
}

/**
 * The box that clips `el` inside a dialog that scrolls, or null when nothing
 * clips it. Popups are placed inside this box.
 * @param {Element} el
 * @returns {DOMRect | null}
 */
function dialogClipRect(el) {
  const content = el.closest(".sm-dialog__content");
  if (!content || content.hasAttribute("data-sm-fits")) return null;
  return content.getBoundingClientRect();
}

/**
 * The box around a tooltip that cuts off its popup: the content of a scrolling
 * dialog, the panel of a drawer or the surface of a sheet.
 * @param {Element} el
 */
function tooltipClipBox(el) {
  return el.closest(
    ".sm-dialog__content:not([data-sm-fits]), .sm-drawer__panel, .sm-sheet__surface"
  );
}

/**
 * Focus for a dialog that just opened: `autofocus`, else `preferred`, else the
 * first control. Without one, the browser's choice stays (the scroll box or the
 * dialog).
 * @param {HTMLDialogElement} dialog
 * @param {string | null} [preferred] A selector, for the current destination.
 */
function focusDialogStart(dialog, preferred = null, keepScroll = false) {
  const usable = (/** @type {Element} */ el) =>
    el instanceof HTMLElement &&
    !el.matches(":disabled") &&
    !el.closest("[inert]") &&
    el.getClientRects().length > 0;
  // The handle of a bottom sheet is a Tab stop, not where a sheet starts.
  const target =
    Array.from(dialog.querySelectorAll("[autofocus]")).find(usable) ||
    (preferred && Array.from(dialog.querySelectorAll(preferred)).find(usable)) ||
    Array.from(dialog.querySelectorAll(FOCUSABLE_SELECTOR)).find(
      (el) =>
        usable(el) && !el.matches(SHEET_HANDLE) && /** @type {HTMLElement} */ (el).tabIndex >= 0
    );
  if (!(target instanceof HTMLElement)) return;
  target.focus({ preventScroll: true });
  if (keepScroll) return;
  // A current destination low in a long drawer comes into view.
  if (preferred) target.scrollIntoView({ block: "nearest", inline: "nearest" });
  // The start of the text stays in view.
  const content = dialog.querySelector(".sm-dialog__content");
  if (content) content.scrollTop = 0;
}

// The modals that lock the page; `base.css` names the same ones.
const SURFACE_MODAL = ":is(.sm-dialog, .sm-sheet, .sm-date-picker__dialog, .sm-drawer--modal):modal";

/**
 * Tell the style sheet what to lock while a modal is open: the element that
 * gives the viewport its overflow, and whether its scrollbar takes width. CSS
 * cannot read either. While a modal is open the lock changes both, so the last
 * answer stays.
 */
function readScrollLock() {
  const html = document.documentElement;
  const body = document.body;
  if (!body || document.querySelector(SURFACE_MODAL)) return;
  const visible = (/** @type {CSSStyleDeclaration} */ style) =>
    style.overflowX === "visible" && style.overflowY === "visible";
  const style = getComputedStyle(html);
  if (visible(style) && !visible(getComputedStyle(body))) {
    html.setAttribute("data-sm-scroll-lock", "body");
  } else {
    html.removeAttribute("data-sm-scroll-lock");
  }
  // A gutter of the page's own already keeps the room.
  const gutter = style.getPropertyValue("scrollbar-gutter");
  html.toggleAttribute(
    "data-sm-scrollbar",
    (!gutter || gutter === "auto") && window.innerWidth > html.clientWidth
  );
}

let scrollLockReadAtUpgrade = false;

/**
 * The read at upgrade. Elements that upgrade together share one: each read
 * makes the browser compute styles again.
 */
function readScrollLockAtUpgrade() {
  if (scrollLockReadAtUpgrade) return;
  scrollLockReadAtUpgrade = true;
  queueMicrotask(() => {
    scrollLockReadAtUpgrade = false;
  });
  readScrollLock();
}

// A host that changes an element in place (issue 577). The last change wins,
// and none of them fires `input` or `change`.

/**
 * Call `follow` for what changes on `el`. The function that comes back forgets
 * the changes so far: call it after the script's own writes. A `follow` that
 * writes what it watches must do that too, or change nothing the second time.
 * @param {Element} el
 * @param {AbortSignal} signal
 * @param {MutationObserverInit} what
 * @param {(records: MutationRecord[]) => void} follow
 * @returns {() => void}
 */
function followHost(el, signal, what, follow) {
  if (typeof MutationObserver !== "function") return () => {};
  const observer = new MutationObserver(follow);
  observer.observe(el, { attributeOldValue: true, ...what });
  signal.addEventListener("abort", () => observer.disconnect(), { once: true });
  return () => void observer.takeRecords();
}

/**
 * Whether the element had `hidden` before these changes of it.
 * @param {MutationRecord[]} records
 */
const wasHidden = (records) => records[0].oldValue !== null;

/**
 * Follow the open state of a standard drawer or sheet, which has several
 * attributes for it. One that changed and no longer says `isOpen()` counts.
 * @param {Element} overlay
 * @param {AbortSignal} signal
 * @param {string[]} names
 * @param {string} openClass
 * @param {(open: boolean) => void} setOpen
 * @returns {(open: boolean) => void} Call it after the script's own writes.
 */
function followStandard(overlay, signal, names, openClass, setOpen) {
  const says = (/** @type {string | null} */ name, /** @type {string | null} */ value) =>
    name === "class"
      ? (value || "").split(/\s+/).includes(openClass)
      : name === "hidden"
        ? value === null
        : value === "true";
  let known = overlay.classList.contains(openClass);
  const ownWrites = followHost(overlay, signal, { attributeFilter: names }, (records) => {
    const seen = new Set();
    for (const { attributeName: name, oldValue } of records) {
      // The first record of a name has the value before all of them.
      if (seen.has(name)) continue;
      seen.add(name);
      const now = says(name, overlay.getAttribute(/** @type {string} */ (name)));
      if (now === known || now === says(name, oldValue)) continue;
      setOpen(now);
      return;
    }
  });
  return (open) => {
    known = open;
    ownWrites();
  };
}

/** The control that has the focus, unless it is inside `overlay`. */
function focusOutside(/** @type {Element} */ overlay) {
  const now = document.activeElement;
  return now instanceof HTMLElement && now !== document.body && !overlay.contains(now) ? now : null;
}

/**
 * The control that had the focus before `overlay` opened. The application may
 * put the focus inside before the script hears of the opening.
 * @param {Element} overlay
 * @param {AbortSignal} signal
 * @returns {() => HTMLElement | null}
 */
function focusBefore(overlay, signal) {
  /** @type {HTMLElement | null} */
  let from = null;
  overlay.addEventListener(
    "focusin",
    (event) => {
      const last = /** @type {FocusEvent} */ (event).relatedTarget;
      if (last instanceof Element && overlay.contains(last)) return;
      from = last instanceof HTMLElement ? last : null;
    },
    { signal }
  );
  return () => (overlay.contains(document.activeElement) ? from : focusOutside(overlay));
}

/**
 * Standard drawers and sheets that the application opened. When the user closes
 * one, a focus outside stays where it is.
 * @type {WeakSet<Element>}
 */
const openedByHost = new WeakSet();

/**
 * What to do when `open`, or the open state of a modal drawer, changed. No
 * records: the overlay waited, and its place is shown now.
 * @type {WeakMap<Element, (records: MutationRecord[]) => void>}
 */
const openFollowers = new WeakMap();

/** Dialogs that a script opened with `show()`: they stay in place. */
const shownInPlace = new WeakSet();

/**
 * One observer for all: its records come in the order of the writes, and the
 * dialog that was written last goes on top.
 * @type {MutationObserver | null}
 */
let openObserver = null;

/** Overlays that should be modal, but their place in the page is hidden. */
const waiting = new WeakSet();

/** @param {Element} overlay */
const isWaiting = (overlay) => waiting.has(overlay) && !overlay.matches(":modal");

/** Open overlays whose place was shown. */
const inPlace = new WeakSet();

/**
 * They hear when the place of an open overlay is shown or hidden. Its box comes
 * or goes with `display`. In closed details, or with `hidden="until-found"`, it
 * keeps its box and only leaves the view.
 * @type {(ResizeObserver | IntersectionObserver)[]}
 */
const placeObservers = [];

/**
 * Not in a closed dialog, a hidden panel or another part without a box. A modal
 * there would lock the page, and nobody would see it.
 * @param {Element} overlay
 */
function placeIsShown(overlay) {
  const outer = overlay.parentElement?.closest("dialog");
  if (outer && !outer.open) return false;
  let child = overlay;
  for (let el = overlay.parentElement; el; child = el, el = el.parentElement) {
    const style = getComputedStyle(el);
    if (style.display === "none" || style.contentVisibility === "hidden") return false;
    // What hides the content of closed details is not in the page.
    if (el instanceof HTMLDetailsElement && !el.open && child !== el.querySelector(":scope > summary")) {
      return false;
    }
  }
  return true;
}

/** @param {Element} overlay */
function leavePlace(overlay) {
  for (const observer of placeObservers) observer.unobserve(overlay);
  inPlace.delete(overlay);
  waiting.delete(overlay);
}

/** @param {Element} overlay */
function followPlace(overlay) {
  if (!overlay.matches("[open]")) {
    leavePlace(overlay);
    return;
  }
  if (placeIsShown(overlay)) inPlace.add(overlay);
  if (!placeObservers.length) {
    for (const Kind of [window.ResizeObserver, window.IntersectionObserver]) {
      if (typeof Kind !== "function") continue;
      const observer = new Kind((/** @type {{ target: Element }[]} */ entries) => {
        // Later: an overlay that opens here would change sizes in the observer.
        setTimeout(() => settlePlaces(entries.map(({ target }) => target)));
      });
      placeObservers.push(observer);
    }
  }
  for (const observer of placeObservers) {
    // Again at the end: the order of the entries is the order of the writes.
    observer.unobserve(overlay);
    observer.observe(overlay);
  }
}

/**
 * Close a modal whose place was hidden after it opened.
 * @param {Element} overlay
 */
function closeWithPlace(overlay) {
  if (!inPlace.has(overlay) || !overlay.isConnected || !overlay.matches(":modal")) return;
  if (placeIsShown(overlay)) return;
  inPlace.delete(overlay);
  /** @type {HTMLDialogElement} */ (overlay).close("");
}

/** @param {Element[]} overlays */
function settlePlaces(overlays) {
  // The top one first.
  [...overlays].reverse().forEach(closeWithPlace);
  /** @type {Map<Element, MutationRecord[]>} */
  const shown = new Map();
  for (const overlay of overlays) {
    if (!overlay.isConnected || !placeIsShown(overlay)) continue;
    inPlace.add(overlay);
    if (isWaiting(overlay)) shown.set(overlay, []);
  }
  runInOrder(shown);
}

/**
 * @param {Element} overlay
 * @param {AbortSignal} signal
 * @param {string[]} attributeFilter
 * @param {(records: MutationRecord[]) => void} follow
 */
function followOpen(overlay, signal, attributeFilter, follow) {
  if (typeof MutationObserver !== "function") return;
  openObserver ??= new MutationObserver(settleOpen);
  openObserver.observe(overlay, { attributeFilter, attributeOldValue: true });
  openFollowers.set(overlay, follow);
  if (overlay.matches("[open]")) followPlace(overlay);
  signal.addEventListener(
    "abort",
    () => {
      if (openFollowers.get(overlay) !== follow) return;
      openFollowers.delete(overlay);
      leavePlace(overlay);
    },
    { once: true }
  );
}

/**
 * Call the follower of one overlay, once.
 * @param {Map<Element, MutationRecord[]>} changed
 * @param {Element} overlay
 */
function runFollower(changed, overlay) {
  const own = changed.get(overlay);
  if (!own) return;
  changed.delete(overlay);
  if (!own.length) waiting.delete(overlay);
  const follow = openFollowers.get(overlay);
  if (!follow) return;
  try {
    follow(own);
  } catch (error) {
    // The others still follow.
    reportError(error);
  }
  if (own.length) followPlace(overlay);
}

/** @param {Map<Element, MutationRecord[]>} changed */
function runInOrder(changed) {
  for (const overlay of [...changed.keys()]) {
    // A dialog goes above the one around it.
    const around = [];
    for (let el = overlay.parentElement; el; el = el.parentElement) around.unshift(el);
    for (const el of around) runFollower(changed, el);
    runFollower(changed, overlay);
    // It waited for this one.
    for (const inner of overlay.querySelectorAll("dialog[open]")) {
      if (isWaiting(inner) && !changed.has(inner) && placeIsShown(inner)) {
        runFollower(new Map([[inner, []]]), inner);
      }
    }
  }
}

/** @param {MutationRecord[]} records */
function settleOpen(records) {
  /** @type {Map<Element, MutationRecord[]>} */
  const changed = new Map();
  for (const record of records) {
    const overlay = /** @type {Element} */ (record.target);
    const own = changed.get(overlay) || [];
    // Again at the end: the last write counts.
    changed.delete(overlay);
    changed.set(overlay, [...own, record]);
  }
  // What closes goes first, so that the focus is back in the page.
  for (const overlay of [...changed.keys()]) {
    if (overlay.matches("[open], .sm-drawer--open")) continue;
    runFollower(changed, overlay);
    // A modal inside it would lock the page, and nobody would see it.
    for (const inner of overlay.querySelectorAll("dialog[open]")) {
      if (openFollowers.has(inner) && inner.matches(":modal")) {
        /** @type {HTMLDialogElement} */ (inner).close("");
      }
    }
  }
  runInOrder(changed);
}

/**
 * A re-render of the server may remove `open` from a modal. The browser then
 * hides it and keeps it modal: the page stays inert and `close()` does nothing.
 * Set `open` again and close it, so `close` fires and the focus returns once.
 * @param {HTMLDialogElement} dialog
 */
function closeIfOpenIsRemoved(dialog) {
  if (dialog.hasAttribute("open")) return;
  shownInPlace.delete(dialog);
  if (!dialog.matches(":modal")) return;
  dialog.setAttribute("open", "");
  // No value: an earlier one would say that the user chose it again.
  dialog.close("");
}

/**
 * A dialog or modal sheet follows a written `open`: it becomes modal, as with a
 * trigger. `show()` of the application keeps it in place.
 * @param {{ _returnFocus: HTMLElement | null, _followed: FollowedLink | null }} host
 * @param {HTMLDialogElement} dialog
 * @param {AbortSignal} signal
 * @param {() => void} show Calls `showModal()` and puts the focus.
 */
function followWrittenOpen(host, dialog, signal, show) {
  watchWrites(dialog, "show", signal, () => shownInPlace.add(dialog));
  watchWrites(dialog, "close", signal, () => shownInPlace.delete(dialog));
  const before = focusBefore(dialog, signal);
  followOpen(dialog, signal, ["open"], () => {
    if (!dialog.hasAttribute("open")) {
      closeIfOpenIsRemoved(dialog);
    } else if (waitsForModal(dialog)) {
      host._returnFocus = before();
      host._followed = null;
      showWrittenOpen(dialog, show);
    }
  });
}

/**
 * It has `open` and should become modal now. In a hidden place it waits.
 * @param {HTMLDialogElement} dialog
 */
function waitsForModal(dialog) {
  if (
    !dialog.open ||
    typeof dialog.showModal !== "function" ||
    !dialog.isConnected ||
    dialog.matches(":modal") ||
    shownInPlace.has(dialog)
  ) {
    return false;
  }
  if (placeIsShown(dialog)) return true;
  waiting.add(dialog);
  return false;
}

/**
 * Removing the attribute first fires no `close` event.
 * @param {HTMLDialogElement} dialog
 * @param {() => void} show
 * @returns {boolean} Whether the focus still needs its first place.
 */
function showWrittenOpen(dialog, show) {
  const before = document.activeElement;
  dialog.removeAttribute("open");
  try {
    show();
  } catch (error) {
    // It stays as it was written, and is not tried again.
    dialog.setAttribute("open", "");
    shownInPlace.add(dialog);
    console.warn(error);
    return false;
  }
  if (before instanceof HTMLElement && dialog.contains(before)) {
    // The application, or the user, put the focus there.
    before.focus({ preventScroll: true });
    return false;
  }
  return true;
}

/**
 * A dialog that the server rendered open becomes modal at once; only the focus
 * waits a microtask.
 * @param {HTMLDialogElement} dialog
 * @param {AbortSignal} signal
 * @param {() => void} show Calls `showModal()`.
 * @param {() => void} focusStart Puts the first focus.
 */
function makeServerOpenModal(dialog, signal, show, focusStart) {
  if (!waitsForModal(dialog)) return;
  // Inside another server-open dialog that is not modal yet: that one goes
  // first, or it would cover this one.
  const outer = dialog.parentElement?.closest("dialog[open]");
  if (outer && !outer.matches(":modal")) {
    queueMicrotask(() => {
      if (!signal.aborted && waitsForModal(dialog)) showServerOpen(dialog, signal, show, focusStart);
    });
    return;
  }
  showServerOpen(dialog, signal, show, focusStart);
}

/**
 * @param {HTMLDialogElement} dialog
 * @param {AbortSignal} signal
 * @param {() => void} show
 * @param {() => void} focusStart
 */
function showServerOpen(dialog, signal, show, focusStart) {
  if (!showWrittenOpen(dialog, show)) return;
  // The groups inside upgrade after this element, and would take a focused item
  // for their Tab stop. A focus on the dialog or on its scroll box stays.
  const first = document.activeElement;
  if (
    first instanceof HTMLElement &&
    dialog.contains(first) &&
    first.matches(`[autofocus], ${FOCUSABLE_SELECTOR}`)
  ) {
    first.blur();
  }
  queueMicrotask(() => {
    // It left the page or was closed meanwhile.
    if (signal.aborted || !dialog.isConnected) return;
    if (!dialog.matches(":modal")) return;
    const focused = document.activeElement;
    if (focused !== dialog && dialog.contains(focused)) return;
    focusStart();
  });
}

// The focus of an overlay whose content is replaced (issue 549). The browser
// drops the focus of a node that leaves the page.

const OVERLAY_HOSTS =
  "surface-dialog, surface-sheet, surface-drawer, surface-menu, surface-split-button, surface-fab-menu";

/**
 * The control in the overlay that has the focus, the innermost overlay around
 * it and the box of the overlay that scrolls.
 * @type {WeakMap<Element, { control: Element, owner: Element | null, box: Element | null }>}
 */
const overlayFocus = new WeakMap();

/** @param {Element} host */
const activeIn = (host) => /** @type {Document} */ (host.getRootNode()).activeElement;

/**
 * @param {Element} host
 * @param {AbortSignal} signal
 */
function followFocus(host, signal) {
  const remember = () => {
    const control = activeIn(host);
    if (control && host.contains(control)) {
      const boxes = ".sm-dialog__content, .sm-drawer__panel, .sm-sheet__surface";
      const overlays = "dialog, .sm-sheet, .sm-drawer";
      // The outer one is first: it contains the others.
      const overlay = host.querySelector(overlays);
      overlayFocus.set(host, {
        control,
        owner: control.closest(OVERLAY_HOSTS),
        // The box of this overlay, not of one inside it. The markup says which:
        // an application may register its own tag.
        box: Array.from(host.querySelectorAll(boxes)).find((el) => el.closest(overlays) === overlay) ?? null,
      });
    }
  };
  remember();
  host.addEventListener("focusin", remember, { signal });
  host.addEventListener(
    "focusout",
    () => {
      // After the task: a control that left the page is still remembered.
      queueMicrotask(() => {
        const last = overlayFocus.get(host)?.control;
        if (last && host.contains(last) && activeIn(host) !== last) overlayFocus.delete(host);
      });
    },
    { signal }
  );
}

/**
 * Put the focus back if a replacement took it: on the control with the same
 * `id`, else where `fallback` says. Not if anything else has it now.
 * @param {Element} host
 * @param {(lost: Element, box: Element | null) => void} fallback
 */
function restoreLostFocus(host, fallback) {
  const last = overlayFocus.get(host);
  if (!last || host.contains(last.control)) return;
  overlayFocus.delete(host);
  // The overlay inside this one does it, unless it was emptied.
  const { owner } = last;
  if (
    owner &&
    owner !== host &&
    host.contains(owner) &&
    owner.querySelector('[role="menu"], dialog, .sm-sheet, .sm-drawer')
  ) {
    return;
  }
  const lost = () => {
    const now = activeIn(host);
    return !now || now === document.body;
  };
  if (!lost()) return;
  const id = last.control.id;
  const same = id ? host.querySelector(`[id="${escapeAttrValue(id)}"]`) : null;
  if (same instanceof HTMLElement && same.getClientRects().length > 0) {
    same.focus({ preventScroll: true });
  }
  if (lost()) fallback(last.control, last.box);
}

/**
 * The same for a dialog, sheet or drawer.
 * @param {Element & { _returnFocus: HTMLElement | null, _followed: FollowedLink | null }} host
 * @param {string} selector
 * @param {string | null} [preferred]
 */
function restoreOverlayFocus(host, selector, preferred = null) {
  restoreLostFocus(host, (_lost, box) => {
    const overlay = host.querySelector(selector);
    // The host was emptied, or the new markup is closed.
    if (!(overlay instanceof HTMLElement) || !overlay.matches("[open], .sm-sheet--open, .sm-drawer--open")) {
      returnFocusOf(host);
      return;
    }
    // A box that stayed keeps its scroll position.
    focusDialogStart(/** @type {HTMLDialogElement} */ (overlay), preferred, !!box && host.contains(box));
    if (!overlay.contains(activeIn(host))) overlay.focus({ preventScroll: true });
  });
}

// Links in a dialog, sheet or modal drawer (issue 553). An overlay keeps the
// trigger in `_returnFocus` and the link that closed it in `_followed`.

/**
 * The link that a click activates. `here` is false when the browser sends the
 * click somewhere else: a modifier key, another button, another `target` or
 * `download`.
 * @param {MouseEvent} event
 * @returns {{ link: Element, here: boolean } | null}
 */
function clickedLink(event) {
  // The nearest control is what the click activates.
  const link = /** @type {Element} */ (event.target).closest(
    "a[href], area[href], button, input, select, textarea, summary, label"
  );
  if (!link?.matches("a[href], area[href]")) return null;
  const target = (
    link.getAttribute("target") ??
    document.querySelector("base[target]")?.getAttribute("target") ??
    ""
  ).toLowerCase();
  const here =
    event.button === 0 &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.shiftKey &&
    !event.altKey &&
    !link.hasAttribute("download") &&
    (target === "" ||
      target === "_self" ||
      (target === "_top" && window.top === window) ||
      (target === "_parent" && window.parent === window));
  return { link, here };
}

/**
 * Close for a link. The click goes on, so the browser follows it once the
 * overlay is closed and the page lock is over.
 * @param {{ _followed: FollowedLink | null }} overlay
 * @param {Event} event
 * @param {Element} link
 * @param {() => void} close
 */
function closeForLink(overlay, event, link, close) {
  const followed = { event, link, focused: /** @type {Element | null} */ (null) };
  overlay._followed = followed;
  close();
  followed.focused = document.activeElement;
}

/**
 * A click on a close control. A link closes and is followed, unless it goes
 * somewhere else. Anything else only closes: a button submits no form.
 * @param {{ _followed: FollowedLink | null }} overlay
 * @param {MouseEvent} event
 * @param {() => void} close
 */
function closeByControl(overlay, event, close) {
  const clicked = clickedLink(event);
  if (!clicked) {
    event.preventDefault();
    close();
  } else if (clicked.here) {
    closeForLink(overlay, event, clicked.link, close);
  }
}

/** An overlay that is open: a dialog, a drawer or a standard sheet. */
const OPEN_OVERLAY = "[open], .sm-drawer--open, .sm-sheet:not(dialog, [hidden])";

/**
 * The close attributes of a click that a host took.
 * @type {WeakMap<Event, string[]>}
 */
const takenCloses = new WeakMap();

/**
 * The close control of `host` that a click is on. It belongs to the nearest
 * host of its kind whose overlay holds it or is open, so an overlay inside
 * another one closes alone (issue 617). If there is none, it belongs to the
 * nearest host that has an overlay. The click goes on: applications listen for
 * it.
 * @param {Element} host
 * @param {Event} event
 * @param {string} attribute
 * @param {typeof SurfaceElement} Kind Not the tag: an application may register its own.
 */
function ownCloser(host, event, attribute, Kind) {
  const closer = /** @type {Element} */ (event.target).closest(`[${attribute}]`);
  // The owner is first to hear the click and may close its overlay: a host
  // around it must not ask again.
  if (takenCloses.get(event)?.includes(attribute)) return null;
  let owner = null;
  for (let el = closer; el; el = el.parentElement) {
    if (!(el instanceof Kind)) continue;
    // The first part is the overlay.
    const overlay = el.querySelector(Kind.parts[0]);
    if (!overlay) continue;
    if (overlay.contains(closer) || overlay.matches(OPEN_OVERLAY)) {
      owner = el;
      break;
    }
    owner ??= el;
  }
  if (owner !== host) return null;
  takenCloses.set(event, [...(takenCloses.get(event) ?? []), attribute]);
  return closer;
}

/**
 * True when the link moves the browser to a shown part of this page.
 * @param {Element} link
 */
function movesToTarget(link) {
  let url;
  try {
    url = new URL(link.getAttribute("href") || "", document.baseURI);
  } catch {
    return false;
  }
  const [page, ...rest] = url.href.split("#");
  if (!rest.length || page !== location.href.split("#")[0]) return false;
  let id = rest.join("#");
  if (!id) return true;
  if (!document.getElementById(id)) {
    try {
      id = decodeURIComponent(id);
    } catch {
      return false;
    }
  }
  const target = document.getElementById(id) || document.getElementsByName(id)[0];
  if (!target) return id.toLowerCase() === "top";
  // A closed dialog keeps its boxes while it fades out.
  return !target.closest("dialog:not([open])") && target.getClientRects().length > 0;
}

/**
 * The control that opened an overlay that closed.
 * @type {WeakMap<Element, HTMLElement>}
 */
const openers = new WeakMap();

/**
 * The control that gets the focus back. One inside an overlay that closed
 * meanwhile stands for the control that opened that overlay.
 * @param {HTMLElement | null} opener
 */
function shownOpener(opener) {
  const seen = new Set();
  for (let el = opener; el; ) {
    const closed = el.isConnected
      ? el.closest("dialog:not([open]), .sm-sheet[hidden], .sm-drawer:not(.sm-drawer--open)")
      : el;
    if (!closed) return el;
    let host = closed.parentElement;
    const openerOf = () => (host ? /** @type {any} */ (host)._returnFocus || openers.get(host) : null);
    while (host && !openerOf()) host = host.parentElement;
    if (!host || seen.has(host)) return opener;
    seen.add(host);
    el = openerOf();
  }
  return null;
}

/**
 * Return the focus to the trigger of an overlay that closed. After a link it
 * does not undo what the browser or the application did meanwhile.
 * @param {Element & { _returnFocus: HTMLElement | null, _followed: FollowedLink | null }} overlay
 * @param {boolean} [move] False only forgets the trigger.
 */
function returnFocusOf(overlay, move = true) {
  if (overlay._returnFocus) openers.set(overlay, overlay._returnFocus);
  const trigger = shownOpener(overlay._returnFocus);
  const followed = overlay._followed;
  overlay._returnFocus = null;
  overlay._followed = null;
  if (!move || !trigger?.isConnected) return;
  if (!followed) {
    trigger.focus();
    return;
  }
  // The browser moved the position and the Tab order to the target.
  if (!followed.event.defaultPrevented && movesToTarget(followed.link)) return;
  // The application moved the focus after the overlay closed.
  const now = document.activeElement;
  if (now && now !== document.body && now !== followed.focused) return;
  trigger.focus({ preventScroll: true });
}

/** @typedef {{ event: Event, link: Element, focused: Element | null }} FollowedLink */

/**
 * `<surface-dialog>`: Light-DOM enhancement for native `<dialog class="sm-dialog">`.
 * Includes Escape layer isolation so inner open menus/tooltips/popups close first.
 */
export class SurfaceDialogElement extends SurfaceElement {
  static parts = ["dialog.sm-dialog", ".sm-dialog__surface", ".sm-dialog__content"];

  constructor() {
    super();
    /** @type {HTMLElement | null} */
    this._returnFocus = null;
    /** @type {FollowedLink | null} */
    this._followed = null;
  }

  mount(signal) {
    const dialog = this.querySelector("dialog.sm-dialog");
    if (!dialog) return;

    followFocus(this, signal);
    const dialogId = this.getAttribute("data-sm-dialog-id") || dialog.id;
    const surface = dialog.querySelector(".sm-dialog__surface");

    const content = dialog.querySelector(".sm-dialog__content");
    // A text that does not scroll must not clip popups and focus rings.
    const syncFits = () => {
      if (!content || !surface || !dialog.open) return;
      // An open popup adds to the scroll size; keep the last answer then.
      if (hasOpenInnerOverlay(dialog)) return;
      content.removeAttribute("data-sm-fits");
      const fits =
        content.scrollHeight <= content.clientHeight &&
        content.scrollWidth <= content.clientWidth;
      content.toggleAttribute("data-sm-fits", fits);
      surface.toggleAttribute("data-sm-fits", fits);
    };
    if (content && typeof ResizeObserver === "function") {
      const observer = new ResizeObserver(syncFits);
      observer.observe(content);
      for (const child of content.children) observer.observe(child);
      signal.addEventListener("abort", () => observer.disconnect());
    }

    readScrollLockAtUpgrade();
    const showModal = () => {
      readScrollLock();
      dialog.showModal();
      focusDialogStart(dialog);
      syncFits();
    };
    followWrittenOpen(this, dialog, signal, showModal);

    const openDialog = (trigger) => {
      this._returnFocus = trigger instanceof HTMLElement ? trigger : null;
      this._followed = null;
      if (dialog.hasAttribute("open")) return;
      if (typeof dialog.showModal === "function") {
        showModal();
      } else {
        dialog.setAttribute("open", "");
      }
    };

    const closeDialog = (returnValue) => {
      if (!dialog.hasAttribute("open")) return;
      if (typeof dialog.close === "function") {
        dialog.close(returnValue);
      } else {
        dialog.removeAttribute("open");
        dialog.dispatchEvent(new Event("close"));
      }
    };

    if (dialogId) {
      document.addEventListener(
        "click",
        (event) => {
          const target = event.target;
          if (!(target instanceof Element)) return;
          const opener = target.closest(
            `[data-sm-dialog-open="${escapeAttrValue(dialogId)}"]`
          );
          if (!opener || isDisabledEl(opener)) return;
          event.preventDefault();
          openDialog(opener);
        },
        { signal }
      );
    }

    this.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;

        const closer = ownCloser(this, event, "data-sm-dialog-close", SurfaceDialogElement);
        if (closer) {
          const val = closer.getAttribute("data-sm-dialog-close") || "dismiss";
          closeByControl(this, event, () => closeDialog(val));
          return;
        }

        if (
          event.target === dialog &&
          dialog.getAttribute("data-sm-close-on-backdrop") !== "false"
        ) {
          if (surface) {
            const rect = surface.getBoundingClientRect();
            const inside =
              event.clientX >= rect.left &&
              event.clientX <= rect.right &&
              event.clientY >= rect.top &&
              event.clientY <= rect.bottom;
            if (inside) return;
          }
          closeDialog("backdrop");
        }
      },
      { signal }
    );

    makeServerOpenModal(dialog, signal, showModal, () => {
      focusDialogStart(dialog);
      syncFits();
    });

    dialog.addEventListener(
      "cancel",
      (event) => closeInnerOverlayOnCancel(dialog, event),
      { signal }
    );

    dialog.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape" && dialog.hasAttribute("open")) {
          if (event.defaultPrevented || hasOpenInnerOverlay(dialog)) {
            return;
          }
          event.preventDefault();
          closeDialog("escape");
        }
      },
      { signal }
    );

    dialog.addEventListener(
      "close",
      () => {
        // Opened again before this event arrived.
        if (!dialog.open) returnFocusOf(this);
      },
      { signal }
    );
    // `close()` sends its event later; the dialog may be gone from the host then.
    this._settle = () => {
      if (!dialog.open) returnFocusOf(this);
    };
  }

  _replaced() {
    this._settle?.();
    this._settle = null;
  }

  contentChanged() {
    restoreOverlayFocus(this, "dialog.sm-dialog");
  }
}

/**
 * `<surface-menu>`: Light-DOM enhancement for `.sm-menu`.
 * Roving tabindex, 500ms typeahead, viewport collision flip, Escape isolation,
 * outside-click dismiss, and mandatory focus restoration to trigger.
 */
export class SurfaceMenuElement extends SurfaceElement {
  static parts = [
    ".sm-menu",
    "[data-sm-menu-trigger]",
    "[data-sm-menu-trigger] :is(button, a[href], [tabindex])",
    '[role="menu"]',
  ];

  mount(signal, again) {
    this._menu = null;
    const root = this.querySelector(".sm-menu");
    const triggerWrap = this.querySelector("[data-sm-menu-trigger]");
    const list = /** @type {HTMLElement | null} */ (
      this.querySelector('[role="menu"]')
    );
    if (!root || !triggerWrap || !list) return;

    const triggerControl = /** @type {HTMLElement} */ (
      triggerWrap.querySelector("button, a[href], [tabindex]") || triggerWrap
    );
    const preferredVertical =
      root.classList.contains("sm-menu--top-start") ||
      root.classList.contains("sm-menu--top-end")
        ? "above"
        : "below";
    const preferredAlign =
      root.classList.contains("sm-menu--bottom-end") ||
      root.classList.contains("sm-menu--top-end")
        ? "end"
        : "start";

    this._menu = attachMenuController({
      host: this,
      root,
      trigger: triggerControl,
      list,
      openClass: "sm-menu--open",
      preferredVertical,
      preferredAlign,
      signal,
      again,
    });
  }

  contentChanged() {
    this._menu?.restoreFocus();
  }
}

/**
 * `<surface-tabs>`: Light-DOM enhancement for `.sm-tabs`.
 */
export class SurfaceTabsElement extends SurfaceElement {
  static parts = [".sm-tabs", '[role="tablist"]'];

  mount(signal, again) {
    const root = this.querySelector(".sm-tabs");
    const tablist = this.querySelector('[role="tablist"]');
    if (!root || !tablist) return;

    const allTabs = () => Array.from(tablist.querySelectorAll('[role="tab"]'));
    const enabledTabs = () => allTabs().filter((tab) => !isDisabledEl(tab));

    // The panels may stay when the tab list is new.
    if (again && allTabs().some((tab) => tab.getAttribute("aria-selected") === "true")) {
      for (const tab of allTabs()) {
        const panel = document.getElementById(tab.getAttribute("aria-controls") || "");
        if (panel) panel.hidden = tab.getAttribute("aria-selected") !== "true";
      }
    }

    /** The class and the panel say the same as `aria-selected`. */
    const showTab = (tab, selected) => {
      tab.classList.toggle("sm-tabs__tab--active", selected);
      const panel = document.getElementById(tab.getAttribute("aria-controls") || "");
      if (panel) panel.hidden = !selected;
    };

    // The application selects a tab. It may write only the new one.
    const what = { attributeFilter: ["aria-selected"], subtree: true };
    const ownWrites = followHost(tablist, signal, what, (records) => {
      const tabs = allTabs();
      const isSelected = (tab) => tab.getAttribute("aria-selected") === "true";
      const written = records
        .map(({ target }) => /** @type {Element} */ (target))
        .filter((tab) => tabs.includes(tab) && isSelected(tab));
      const selected = written.at(-1) || tabs.find(isSelected);
      const focused = document.activeElement;
      const panel = tabs
        .map((tab) => document.getElementById(tab.getAttribute("aria-controls") || ""))
        .find((el) => el?.contains(focused));
      for (const tab of tabs) {
        if (tab !== selected && isSelected(tab)) tab.setAttribute("aria-selected", "false");
        // Without a selected tab the Tab stop stays where it is.
        if (selected && !isDisabledEl(selected)) tab.setAttribute("tabindex", tab === selected ? "0" : "-1");
        showTab(tab, tab === selected);
      }
      // The browser would drop a focus in the panel that is hidden now.
      if (panel?.hidden && selected instanceof HTMLElement) {
        selected.focus({ preventScroll: true });
      }
    });

    const activateTab = (targetTab, shouldFocus) => {
      if (isDisabledEl(targetTab)) return;
      const tabs = allTabs();
      for (const tab of tabs) {
        const selected = tab === targetTab;
        tab.setAttribute("aria-selected", selected ? "true" : "false");
        tab.setAttribute("tabindex", selected ? "0" : "-1");
        showTab(tab, selected);
      }
      ownWrites();
      if (shouldFocus && targetTab instanceof HTMLElement) {
        targetTab.focus();
      }
      root.dispatchEvent(new Event("change", { bubbles: true }));
    };

    tablist.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const tab = target.closest('[role="tab"]');
        if (!tab || !tablist.contains(tab)) return;
        activateTab(tab, false);
      },
      { signal }
    );

    tablist.addEventListener(
      "keydown",
      (event) => {
        const tabs = enabledTabs();
        if (tabs.length === 0) return;
        const target = event.target;
        if (!(target instanceof Element)) return;
        const currentTab = target.closest('[role="tab"]');
        if (!currentTab) return;
        const currentIndex = tabs.indexOf(currentTab);
        if (currentIndex < 0) return;

        const rtl = isRtl(tablist);
        let nextIndex = -1;
        if (event.key === "ArrowRight") {
          nextIndex = rtl
            ? (currentIndex - 1 + tabs.length) % tabs.length
            : (currentIndex + 1) % tabs.length;
        } else if (event.key === "ArrowLeft") {
          nextIndex = rtl
            ? (currentIndex + 1) % tabs.length
            : (currentIndex - 1 + tabs.length) % tabs.length;
        } else if (event.key === "Home") {
          nextIndex = 0;
        } else if (event.key === "End") {
          nextIndex = tabs.length - 1;
        }

        if (nextIndex >= 0) {
          event.preventDefault();
          activateTab(tabs[nextIndex], true);
        }
      },
      { signal }
    );
  }
}

// What can take the focus inside a cell of a table grid.
const GRID_CONTROL =
  "a[href], area[href], button, input:not([type='hidden']), select, textarea, summary, iframe, audio[controls], video[controls], [contenteditable]:not([contenteditable='false']), [tabindex]:not(td, th)";

// An open dialog or popover that the browser closes with Escape. `:is` skips a
// selector that the browser does not know.
const NATIVE_LAYER =
  ":is(:modal, :popover-open, dialog[open][closedby='any' i], dialog[open][closedby='closerequest' i]):not([popover='manual' i])";

/**
 * Whether the control uses the arrow keys itself, so a grid does not stop on it.
 * @param {Element} el
 */
function usesArrowKeys(el) {
  return (
    isTextEntry(el) ||
    el.matches(
      "select, input[type='radio'], input[type='range'], [role='combobox'], [role='slider'], [role='spinbutton'], [role='listbox'], [role='radio'], [aria-haspopup]:not([aria-haspopup='false'])"
    )
  );
}

/** @param {Element} el It has a box, so it is shown. */
function hasBox(el) {
  return el.getClientRects().length > 0 && getComputedStyle(el).visibility !== "hidden";
}

/**
 * The cell of `table` that holds `node`, also through a table inside a cell.
 * @param {EventTarget | null} node
 * @param {HTMLTableElement} table
 * @returns {HTMLTableCellElement | null}
 */
function cellOf(node, table) {
  let cell = node instanceof Element ? node.closest("td, th") : null;
  while (cell && cell.closest("table") !== table) {
    cell = cell.parentElement?.closest("td, th") ?? null;
  }
  return /** @type {HTMLTableCellElement | null} */ (cell);
}

// `tabindex` of a cell or control in a grid: as its owner wants it, and as the
// grid wrote it last. Not on the element, which may start again on the same table.
/** @type {WeakMap<Element, string | null>} */
const gridOwned = new WeakMap();
/** @type {WeakMap<Element, string | null>} */
const gridWritten = new WeakMap();

// The regions that are a grid now, also when they lost `data-sm-grid`.
/** @type {WeakSet<Element>} */
const boundGrids = new WeakSet();

/** @param {Element} el The `tabindex` that its owner wants, also outside a grid. */
function ownTabIndex(el) {
  const have = el.getAttribute("tabindex");
  return gridWritten.has(el) && have === gridWritten.get(el) ? (gridOwned.get(el) ?? null) : have;
}

/**
 * Write the `tabindex` that a widget wants. When a grid around it wrote the same
 * value, no attribute changes, so the grid gets to know it here.
 * @param {Element} el
 * @param {string} value
 */
function claimTabIndex(el, value) {
  if (gridWritten.has(el)) gridOwned.set(el, value);
  if (el.getAttribute("tabindex") !== value) el.setAttribute("tabindex", value);
}

/**
 * @param {Element} el
 * @param {string | null} value
 */
function writeGridTabIndex(el, value) {
  gridOwned.set(el, ownTabIndex(el));
  gridWritten.set(el, value);
  if (el.getAttribute("tabindex") === value) return;
  if (value === null) el.removeAttribute("tabindex");
  else el.setAttribute("tabindex", value);
}

/** @param {HTMLTableElement} table */
function gridCells(table) {
  return Array.from(table.rows).flatMap((row) => Array.from(row.cells));
}

/**
 * The cell of `row` over the logical column `column`, else its last cell.
 * @param {HTMLTableCellElement[]} cells the shown cells of the row
 * @param {number} column
 */
function cellAtColumn(cells, column) {
  return cells.find((cell) => columnOf(cell) + cell.colSpan > column) ?? cells.at(-1);
}

/** @param {HTMLTableCellElement} cell */
function columnOf(cell) {
  let column = 0;
  for (let el = cell.previousElementSibling; el; el = el.previousElementSibling) {
    column += /** @type {HTMLTableCellElement} */ (el).colSpan;
  }
  return column;
}

/**
 * Move the focused cell into view, also from under a sticky header.
 * @param {HTMLTableCellElement} cell
 * @param {Element} scroller
 */
function revealCell(cell, scroller) {
  cell.scrollIntoView({ block: "nearest", inline: "nearest" });
  const table = /** @type {HTMLTableElement} */ (cell.closest("table"));
  const head = table.tHead;
  const header = head?.rows[0]?.cells[0];
  if (!head || !header || head.contains(cell)) return;
  const sticky = [header, header.parentElement, head].some(
    (el) => el && getComputedStyle(el).position === "sticky"
  );
  if (!sticky) return;
  const under = header.getBoundingClientRect().bottom - cell.getBoundingClientRect().top;
  if (under > 0) scroller.scrollTop -= under;
}

/**
 * `<surface-table>`: Light-DOM enhancement for `.sm-table`.
 */
export class SurfaceTableElement extends SurfaceElement {
  static parts = [
    "[data-sm-select-all]",
    'input[type="checkbox"][data-sm-select-all], [data-sm-select-all] input[type="checkbox"]',
    ".sm-table",
    "table",
  ];

  constructor() {
    super();
    /** @type {HTMLTableCellElement | null} The cell that holds the Tab stop. */
    this._cell = null;
    /** @type {number | null} The column of the last move up or down. */
    this._column = null;
    /** @type {(() => void) | null} Rows came or went. */
    this._followRows = null;
  }

  mount(signal) {
    this._followRows = null;
    this._bindSelection(signal);
    const table = this.querySelector("table");
    const wrapper = table?.closest(".sm-table");
    if (!table || !wrapper) return;
    if (wrapper.hasAttribute("data-sm-grid")) this._bindGrid(wrapper, table, signal);
    else this._bindRowKeys(table, signal);
  }

  /** @param {AbortSignal} signal */
  _bindSelection(signal) {
    const selectAllMarker = this.querySelector("[data-sm-select-all]");
    if (!selectAllMarker) return;

    const selectAll =
      selectAllMarker instanceof HTMLInputElement &&
      selectAllMarker.type === "checkbox"
        ? selectAllMarker
        : selectAllMarker.querySelector('input[type="checkbox"]');
    if (!selectAll) return;

    const rowCheckboxes = () =>
      Array.from(
        this.querySelectorAll(
          'tbody [data-sm-row-select] input[type="checkbox"]:not(:disabled)'
        )
      );

    const syncRowVisual = (checkbox) => {
      const row = checkbox.closest("tr");
      if (!row) return;
      row.classList.toggle("sm-table__row--selected", checkbox.checked);
      row.setAttribute("aria-selected", checkbox.checked ? "true" : "false");
    };

    const syncSelectAll = () => {
      const boxes = rowCheckboxes();
      if (boxes.length === 0) {
        selectAll.checked = false;
        selectAll.indeterminate = false;
        return;
      }
      const checkedCount = boxes.filter((cb) => cb.checked).length;
      selectAll.checked = checkedCount === boxes.length;
      selectAll.indeterminate = checkedCount > 0 && checkedCount < boxes.length;
    };

    selectAll.addEventListener(
      "change",
      () => {
        const next = selectAll.checked;
        selectAll.indeterminate = false;
        for (const cb of rowCheckboxes()) {
          if (cb.checked !== next) {
            cb.checked = next;
            syncRowVisual(cb);
            cb.dispatchEvent(new Event("change", { bubbles: true }));
          } else {
            syncRowVisual(cb);
          }
        }
      },
      { signal }
    );

    this.addEventListener(
      "change",
      (event) => {
        const target = event.target;
        if (
          !(target instanceof HTMLInputElement) ||
          target.type !== "checkbox" ||
          target === selectAll
        ) {
          return;
        }
        if (!target.closest("[data-sm-row-select]")) return;
        syncRowVisual(target);
        syncSelectAll();
      },
      { signal }
    );

    syncSelectAll();

    // The application writes `checked` of a row, or `aria-selected`. When both
    // changed in one task, the checkbox wins.
    /** @type {Set<HTMLInputElement>} */
    const written = new Set();
    const boxOf = (/** @type {Element} */ row) =>
      /** @type {HTMLInputElement | null} */ (
        row.querySelector(':scope > [data-sm-row-select] input[type="checkbox"]')
      );
    const settle = (/** @type {MutationRecord[]} */ records) => {
      for (const { target, attributeName } of records) {
        if (attributeName === "checked" && boxes.has(target)) written.add(/** @type {any} */ (target));
      }
      for (const { target, attributeName } of records) {
        if (attributeName !== "aria-selected" || !(target instanceof HTMLTableRowElement)) continue;
        const box = boxOf(target);
        if (!box || !boxes.has(box) || written.has(box)) continue;
        const selected = target.getAttribute("aria-selected") === "true";
        const shown = target.classList.contains("sm-table__row--selected");
        if (box.checked === selected && shown === selected) continue;
        if (box.checked !== selected) box.checked = selected;
        written.add(box);
      }
      if (!written.size) return;
      for (const box of written) {
        if (this.contains(box)) syncRowVisual(box);
      }
      written.clear();
      syncSelectAll();
    };
    const what = { attributeFilter: ["checked", "aria-selected"], subtree: true };
    followHost(this, signal, what, settle);

    /** @type {Map<Node, AbortController>} The checkboxes whose writes are seen. */
    const boxes = new Map();
    this._followRows = () => {
      const now = new Set(this.querySelectorAll('tbody [data-sm-row-select] input[type="checkbox"]'));
      for (const [box, gone] of boxes) {
        if (now.has(/** @type {Element} */ (box))) continue;
        gone.abort();
        boxes.delete(box);
      }
      for (const box of now) {
        if (boxes.has(box)) continue;
        const gone = new AbortController();
        boxes.set(box, gone);
        watchWrites(box, "checked", gone.signal, () => {
          written.add(/** @type {HTMLInputElement} */ (box));
          queueMicrotask(() => {
            if (!signal.aborted) settle([]);
          });
        });
      }
    };
    this._followRows();
    signal.addEventListener("abort", () => boxes.forEach((gone) => gone.abort()), { once: true });
  }

  contentChanged() {
    this._followRows?.();
  }

  /**
   * The default table: the arrows, Home and End go from the selection checkbox
   * of one row to that of another. Tab order does not change.
   * @param {HTMLTableElement} table
   * @param {AbortSignal} signal
   */
  _bindRowKeys(table, signal) {
    this.addEventListener(
      "keydown",
      (event) => {
        if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
        if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
        const boxes = Array.from(table.tBodies)
          .flatMap((body) => Array.from(body.rows))
          .filter(hasBox)
          .map((row) => row.querySelector(':scope > [data-sm-row-select] input[type="checkbox"]:not(:disabled)'))
          .filter((box) => box instanceof HTMLElement);
        const from = boxes.indexOf(/** @type {HTMLElement} */ (event.target));
        if (from < 0) return;
        event.preventDefault();
        const to = { ArrowUp: from - 1, ArrowDown: from + 1, Home: 0, End: boxes.length - 1 }[event.key];
        /** @type {HTMLElement | undefined} */ (boxes[to])?.focus();
      },
      { signal }
    );
  }

  /**
   * The grid option: one Tab stop for the table, and the arrows move between
   * the cells. A cell with one control gives the focus to the control. A cell
   * with more, or with one that uses the arrows, takes it itself: Enter goes
   * in, Escape comes back.
   * @param {Element} wrapper
   * @param {HTMLTableElement} table
   * @param {AbortSignal} signal
   */
  _bindGrid(wrapper, table, signal) {
    // Not those of a table inside a cell.
    const rowSelect = ":scope > tbody > tr > [data-sm-row-select]";

    /** Whether `el` belongs to a grid inside a cell of this one. */
    const inInnerGrid = (el) => {
      let region = el.closest(".sm-table");
      while (region && region !== wrapper) {
        // The attribute counts before the inner one upgrades.
        if (boundGrids.has(region) || region.hasAttribute("data-sm-grid")) return wrapper.contains(region);
        region = region.parentElement?.closest(".sm-table") ?? null;
      }
      return false;
    };
    boundGrids.add(wrapper);

    /** The controls of the cell, without those of a grid inside it. */
    const controlsOf = (cell) =>
      Array.from(cell.querySelectorAll(GRID_CONTROL)).filter((el) => !inInnerGrid(el));

    const usableIn = (cell) => {
      const usable = controlsOf(cell).filter((el) => !el.matches(":disabled") && canTakeStop(el, cell));
      // A table that is not shown yet has no boxes at all.
      return hasBox(cell) ? usable.filter(hasBox) : usable;
    };

    /** What takes the focus for the cell. */
    const targetOf = (cell) => {
      const usable = usableIn(cell);
      return usable.length === 1 && !usesArrowKeys(usable[0]) ? usable[0] : cell;
    };

    /**
     * The cells whose `tabindex` follows the focus.
     * @type {HTMLTableCellElement[]}
     */
    let touched = [];

    /** Whether the table changed, so that `sync` has to write each cell. */
    let changed = false;
    /** @type {Set<HTMLTableCellElement>} The cells where an attribute changed. */
    const noted = new Set();

    /**
     * Keep each `tabindex` that another script wrote, also when it is the value
     * that is there. `sync` drops the records of its own writes. A grid inside
     * a cell keeps its own.
     * @param {MutationRecord[]} records
     */
    const note = (records) => {
      for (const { attributeName, target } of records) {
        const el = /** @type {Element} */ (target);
        const cell = cellOf(el, table);
        if (attributeName === "tabindex") {
          // A row that left for another grid is not of this one either.
          if (inInnerGrid(el) || !wrapper.contains(el)) continue;
          gridOwned.set(el, el.getAttribute("tabindex"));
          if (cell) noted.add(cell);
        } else if (attributeName && cell && cell !== el) {
          noted.add(cell);
        } else {
          changed = true;
        }
      }
    };
    const changes = new MutationObserver((records) => {
      note(records);
      sync(undefined, false);
    });

    /**
     * Give the table its one Tab stop. A move of the focus changes only the
     * cells it left and reached, so that a long table does not pay for all of
     * them; `whole` writes each cell, after the table changed.
     */
    const sync = (focused = activeIn(this), whole = true) => {
      note(changes.takeRecords());
      if (changed) whole = true;
      if (table.getAttribute("role") !== "grid") table.setAttribute("role", "grid");
      const radios = table.querySelector(`${rowSelect} input[type='radio']`);
      const many =
        table.querySelector(`${rowSelect} input[type='checkbox']`) ||
        (!radios && table.querySelector(":scope > thead > tr > th [data-sm-select-all]"));
      if (many) table.setAttribute("aria-multiselectable", "true");
      else table.removeAttribute("aria-multiselectable");
      wrapper.removeAttribute("tabindex");

      const active = focused instanceof Element && table.contains(focused) ? cellOf(focused, table) : null;
      if (active) this._cell = active;
      if (this._cell && !table.contains(this._cell)) this._cell = null;
      let cell = this._cell && hasBox(this._cell) ? this._cell : null;
      /** @type {HTMLTableCellElement[] | null} */
      let cells = null;
      if (!cell) {
        cells = gridCells(table);
        cell =
          cells.find((one) => hasBox(one) && usableIn(one).length > 0) ??
          cells.find(hasBox) ??
          // A table that is not shown has no boxes.
          this._cell ??
          cells.find((one) => usableIn(one).length > 0) ??
          cells[0] ??
          null;
      }
      // The focus is inside a cell: Tab moves through its controls.
      const inside = active && focused !== active && focused !== targetOf(active) ? active : null;
      const stop = inside ? null : active && focused === active ? active : cell && targetOf(cell);

      const some = [...touched, ...noted, cell, active].filter((one) => one && table.contains(one));
      // Read all before the first write: a read after a write lays the page out
      // again, once for each cell.
      /** @type {[Element, string | null][]} */
      const writes = [];
      for (const one of whole ? (cells ?? gridCells(table)) : new Set(some)) {
        if (!one) continue;
        const target = targetOf(one);
        if (one === stop) writes.push([one, "0"]);
        else if (target === one || one === inside || one === focused) writes.push([one, "-1"]);
        else if (gridWritten.has(one)) writes.push([one, null]);
        for (const control of controlsOf(one)) {
          if (one === inside) writes.push([control, ownTabIndex(control)]);
          else writes.push([control, control === stop ? "0" : "-1"]);
        }
      }
      for (const [el, value] of writes) writeGridTabIndex(el, value);
      changes.takeRecords();
      changed = false;
      noted.clear();
      touched = /** @type {HTMLTableCellElement[]} */ ([cell, active].filter(Boolean));
    };

    const move = (cell) => {
      this._cell = cell;
      sync(null, false);
      const target = targetOf(cell);
      target.focus({ preventScroll: true });
      revealCell(cell, wrapper);
    };

    this.addEventListener(
      "focusin",
      (event) => {
        const cell = cellOf(event.target, table);
        if (!cell) return;
        sync(/** @type {Element} */ (event.target), false);
        if (isFocusVisible(event.target)) revealCell(cell, wrapper);
      },
      { signal }
    );
    this.addEventListener(
      "focusout",
      (event) => {
        const next = event.relatedTarget;
        if (!(next instanceof Node) || !table.contains(next)) sync(null, false);
      },
      { signal }
    );

    // A popover opens and closes without a change of an attribute. The event
    // does not bubble.
    this.addEventListener(
      "toggle",
      (event) => {
        const cell = cellOf(event.target, table);
        if (!cell) return;
        noted.add(cell);
        sync(undefined, false);
      },
      { signal, capture: true }
    );

    this.addEventListener(
      "keydown",
      (event) => {
        if (event.defaultPrevented || event.isComposing || event.altKey || event.metaKey) return;
        const target = /** @type {Element} */ (event.target);
        const cell = cellOf(target, table);
        if (!cell) return;
        const { key } = event;
        // An open native dialog or popover in the cell has its own keys, also
        // one in the shadow tree of a component. It closes before Escape
        // comes back to the cell.
        const path = event.composedPath();
        const inside = path.slice(0, path.indexOf(cell));
        if (inside.some((el) => el instanceof Element && el.matches(NATIVE_LAYER))) return;
        if (key === "Escape" && cell.querySelector(NATIVE_LAYER)) return;
        if (target !== cell && target !== targetOf(cell)) {
          if (key !== "Escape") return;
          event.preventDefault();
          writeGridTabIndex(cell, "-1");
          cell.focus({ preventScroll: true });
          return;
        }
        if (event.shiftKey || (event.ctrlKey && key !== "Home" && key !== "End")) return;
        if (key === " ") {
          // A button or a box keeps what Space does.
          if (target !== cell && !target.matches("a[href]")) return;
          event.preventDefault();
          if (event.repeat) return;
          const box = cell.parentElement?.querySelector(
            ":scope > [data-sm-row-select] :is(input[type='checkbox'], input[type='radio']):not(:disabled)"
          );
          /** @type {HTMLElement | null | undefined} */ (box)?.click();
          return;
        }
        if (key === "Enter") {
          if (target !== cell) return;
          const usable = usableIn(cell);
          const first = usable.find((el) => ownTabIndex(el) !== "-1") ?? usable[0];
          if (!first) return;
          event.preventDefault();
          /** @type {HTMLElement} */ (first).focus();
          return;
        }
        const rows = Array.from(table.rows).filter(hasBox);
        const cellsOf = (row) => Array.from(row.cells).filter(hasBox);
        const row = rows.indexOf(/** @type {HTMLTableRowElement} */ (cell.parentElement));
        const along = cellsOf(cell.parentElement);
        const at = along.indexOf(cell);
        /** @type {HTMLTableCellElement | undefined} */
        let next;
        if (event.ctrlKey) {
          if (key === "Home") next = cellsOf(rows[0])[0];
          else if (key === "End") next = cellsOf(rows.at(-1)).at(-1);
          else return;
        } else if (key === "ArrowLeft" || key === "ArrowRight") {
          const step = (key === "ArrowRight") === !isRtl(table) ? 1 : -1;
          next = along[at + step];
        } else if (key === "ArrowUp" || key === "ArrowDown") {
          const to = rows[row + (key === "ArrowDown" ? 1 : -1)];
          // A cell over more than one column keeps the column it was entered in.
          const column = cell.colSpan > 1 ? (this._column ?? columnOf(cell)) : columnOf(cell);
          this._column = column;
          next = to && cellAtColumn(cellsOf(to), column);
        } else if (key === "Home") {
          next = along[0];
        } else if (key === "End") {
          next = along.at(-1);
        } else {
          return;
        }
        event.preventDefault();
        if (next && next !== cell) move(next);
      },
      { signal }
    );

    changes.observe(wrapper, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["tabindex", "role", "disabled", "hidden", "aria-disabled", "aria-haspopup", "open"],
    });
    sync();
    const sizes = typeof ResizeObserver === "function" ? new ResizeObserver(() => sync()) : null;
    sizes?.observe(table);
    signal.addEventListener(
      "abort",
      () => {
        note(changes.takeRecords());
        boundGrids.delete(wrapper);
        changes.disconnect();
        sizes?.disconnect();
      },
      { once: true }
    );
  }
}

/**
 * `<surface-drawer>`: Light-DOM enhancement for `.sm-drawer`.
 * Includes modal focus trap, Escape layer isolation, and focus restoration.
 */
export class SurfaceDrawerElement extends SurfaceElement {
  static parts = [".sm-drawer"];

  constructor() {
    super();
    /** @type {HTMLElement | null} */
    this._returnFocus = null;
    /** @type {FollowedLink | null} */
    this._followed = null;
  }

  mount(signal) {
    const drawer = this.querySelector(".sm-drawer");
    if (!drawer) return;

    followFocus(this, signal);
    const drawerId = this.getAttribute("data-sm-drawer-id") || drawer.id;
    const modal =
      drawer.tagName === "DIALOG" && drawer.classList.contains("sm-drawer--modal")
        ? /** @type {HTMLDialogElement} */ (drawer)
        : null;

    const isOpen = () => drawer.classList.contains("sm-drawer--open");

    const syncToggleAttrs = (open) => {
      if (!drawerId) return;
      const toggles = document.querySelectorAll(
        `[data-sm-drawer-toggle="${escapeAttrValue(drawerId)}"]`
      );
      for (const toggle of toggles) {
        toggle.setAttribute("aria-expanded", open ? "true" : "false");
        toggle.setAttribute("aria-controls", drawerId);
      }
    };

    /** The class, the attribute and the toggles say the same. */
    const mark = (open) => {
      drawer.classList.toggle("sm-drawer--open", open);
      drawer.setAttribute("data-sm-open", open ? "true" : "false");
      syncToggleAttrs(open);
      ownWrites?.(open);
    };

    // The application, or a re-render of the server, opens or closes a standard
    // drawer. The focus moves only out of a drawer that closed.
    const before = focusBefore(drawer, signal);
    const ownWrites = modal
      ? null
      : followStandard(drawer, signal, ["class", "data-sm-open"], "sm-drawer--open", (open) => {
          const inside = drawer.contains(document.activeElement);
          if (open) {
            this._returnFocus = before();
            this._followed = null;
            openedByHost.add(this);
          }
          mark(open);
          if (!open) returnFocusOf(this, inside);
        });

    const returnFocus = (move = true) => returnFocusOf(this, move);

    const focusStart = () => {
      if (modal) focusDialogStart(modal, '[aria-current="page"][href]');
    };

    const show = () => {
      // Before showModal(): a hidden drawer takes no focus.
      mark(true);
      readScrollLock();
      modal?.showModal();
      // The panel scrolls, so Chrome may choose it. The focus of a server-open
      // drawer would stay there.
      if (document.activeElement === drawer.querySelector(".sm-drawer__panel")) {
        modal?.focus({ preventScroll: true });
      }
    };

    /** Make the modal drawer follow `open`. */
    const follow = (open) => {
      if (!modal) return;
      mark(open);
      if (!open) {
        // `close` returns the focus.
        if (modal.open) modal.close();
      } else if (modal.matches(":modal")) {
        // The application called showModal() on a drawer that was hidden.
        if (!modal.contains(document.activeElement)) focusStart();
      } else if (!placeIsShown(modal)) {
        // It waits. With `open` it gets a box when its place is shown.
        if (!modal.open) modal.setAttribute("open", "");
        waiting.add(modal);
      } else if (modal.open) {
        // The server rendered it open.
        makeServerOpenModal(modal, signal, show, focusStart);
      } else {
        show();
        focusStart();
      }
    };

    const setOpen = (next, trigger) => {
      if (next && !isOpen()) {
        this._returnFocus = trigger instanceof HTMLElement ? trigger : null;
        this._followed = null;
        openedByHost.delete(this);
      }
      if (modal) {
        follow(next);
        return;
      }
      const wasOpen = isOpen();
      const move = !openedByHost.has(this) || !focusOutside(drawer);
      mark(next);
      if (!next && wasOpen) returnFocus(move);
    };

    syncToggleAttrs(isOpen());

    this._settle = () => {
      // An emptied host has no drawer that could be open.
      if (!this.querySelector(".sm-drawer")) syncToggleAttrs(false);
      // Closed, and the `close` event is still to come.
      if (modal && !modal.open) {
        mark(false);
        returnFocus();
      }
    };

    if (drawerId) {
      document.addEventListener(
        "click",
        (event) => {
          const target = event.target;
          if (!(target instanceof Element)) return;
          const toggle = target.closest(
            `[data-sm-drawer-toggle="${escapeAttrValue(drawerId)}"]`
          );
          if (!toggle) return;
          event.preventDefault();
          setOpen(!isOpen(), toggle);
        },
        { signal }
      );
    }

    this.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const close = () => setOpen(false, null);
        const closer = ownCloser(this, event, "data-sm-drawer-close", SurfaceDrawerElement);
        if (closer) {
          // A standard drawer keeps a close link as it was: no navigation.
          if (!modal) {
            event.preventDefault();
            close();
          } else {
            closeByControl(this, event, close);
          }
          return;
        }
        // A destination closes the modal drawer, also when the application
        // routes it and calls preventDefault().
        if (!modal || !isOpen()) return;
        const clicked = clickedLink(event);
        if (clicked?.here && clicked.link.matches(".sm-drawer__link:not([data-sm-drawer-keep-open])")) {
          closeForLink(this, event, clicked.link, close);
        }
      },
      { signal }
    );

    if (!modal) return;

    readScrollLockAtUpgrade();
    modal.addEventListener(
      "cancel",
      (event) => closeInnerOverlayOnCancel(modal, event),
      { signal }
    );
    modal.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape" && modal.open) {
          if (event.defaultPrevented || hasOpenInnerOverlay(modal)) return;
          event.preventDefault();
          setOpen(false, null);
        }
      },
      { signal }
    );
    modal.addEventListener(
      "close",
      () => {
        // Opened again before this event arrived.
        if (modal.open) return;
        mark(false);
        returnFocus();
      },
      { signal }
    );

    // The application, or a re-render of the server, changes the class,
    // `data-sm-open` or `open`. Only a net change counts.
    followOpen(modal, signal, ["class", "data-sm-open", "open"], (records) => {
      closeIfOpenIsRemoved(modal);
      const old = new Map();
      for (const { attributeName, oldValue } of records) {
        if (!old.has(attributeName)) old.set(attributeName, oldValue);
      }
      // No records: it waited for its place.
      let next = records.length ? null : modal.open || null;
      if (old.has("open") && old.get("open") === null && modal.open) {
        next = true;
      }
      const value = modal.getAttribute("data-sm-open");
      if (old.has("data-sm-open") && old.get("data-sm-open") !== value) {
        next = value === "true";
      }
      const classes = (old.get("class") || "").split(/\s+/);
      if (old.has("class") && classes.includes("sm-drawer--open") !== isOpen()) {
        next = isOpen();
      }
      if (next === null) return;
      if (next && !modal.matches(":modal")) {
        this._returnFocus = before();
        this._followed = null;
      }
      follow(next);
    });

    if (isOpen() || modal.open) follow(true);
  }

  _replaced() {
    this._settle?.();
    this._settle = null;
  }

  contentChanged() {
    restoreOverlayFocus(this, ".sm-drawer", '[aria-current="page"][href]');
  }
}

/**
 * `<surface-snackbar>`: Light-DOM enhancement for `.sm-snackbar`.
 */
export class SurfaceSnackbarElement extends SurfaceElement {
  static parts = [".sm-snackbar"];

  constructor() {
    super();
    /** @type {ReturnType<typeof setTimeout> | null} */
    this._timer = null;
  }

  mount(signal) {
    const snackbar = this.querySelector(".sm-snackbar");
    if (!snackbar) return;

    const clearTimer = () => {
      if (this._timer !== null) {
        clearTimeout(this._timer);
        this._timer = null;
      }
    };

    const dismiss = () => {
      clearTimer();
      if (snackbar.hidden) return;
      snackbar.hidden = true;
      snackbar.classList.remove("sm-snackbar--open");
      ownWrites();
      snackbar.dispatchEvent(new Event("close"));
    };

    const startTimer = () => {
      clearTimer();
      if (snackbar.hidden) return;
      const raw = snackbar.getAttribute("data-sm-timeout-ms");
      const ms = raw ? Number.parseInt(raw, 10) : Number.NaN;
      if (!Number.isFinite(ms) || ms <= 0) return;
      this._timer = setTimeout(dismiss, ms);
    };

    this.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const closer = target.closest("[data-sm-snackbar-dismiss]");
        if (closer && this.contains(closer)) {
          event.preventDefault();
          dismiss();
        }
      },
      { signal }
    );

    snackbar.addEventListener("pointerenter", clearTimer, { signal });
    snackbar.addEventListener("focusin", clearTimer, { signal });
    snackbar.addEventListener("pointerleave", startTimer, { signal });
    snackbar.addEventListener("focusout", startTimer, { signal });

    // The application shows it again, or hides it. That fires no `close`: a page
    // that shows its next message there would skip one.
    const ownWrites = followHost(snackbar, signal, { attributeFilter: ["hidden"] }, (records) => {
      // Hidden and shown again in one task is a new message: its time starts.
      if (snackbar.hidden ? wasHidden(records) : records.every(({ oldValue }) => oldValue === null)) return;
      snackbar.classList.toggle("sm-snackbar--open", !snackbar.hidden);
      startTimer();
    });

    startTimer();
  }

  unmount() {
    if (this._timer !== null) {
      clearTimeout(this._timer);
      this._timer = null;
    }
  }
}

// ---------------------------------------------------------------------------
// Extended 15 Custom Elements (40-family MD3 Parity)
// ---------------------------------------------------------------------------

/**
 * `<surface-icon-button>`: Press corner morph and client-managed toggle sync.
 */
export class SurfaceIconButtonElement extends SurfaceElement {
  static parts = [".sm-icon-button"];

  mount(signal) {
    const control = this.querySelector(".sm-icon-button");
    if (!control) return;

    const pressOn = () => {
      if (!isDisabledEl(control)) {
        control.classList.add("sm-icon-button--pressing");
      }
    };
    const pressOff = () => {
      control.classList.remove("sm-icon-button--pressing");
    };

    control.addEventListener("pointerdown", pressOn, { signal });
    control.addEventListener("pointerup", pressOff, { signal });
    control.addEventListener("pointercancel", pressOff, { signal });
    control.addEventListener("pointerleave", pressOff, { signal });
    control.addEventListener("blur", pressOff, { signal });

    control.addEventListener(
      "keydown",
      (event) => {
        if (isDisabledEl(control)) return;
        if (event.key === "Enter" || (control.tagName === "BUTTON" && event.key === " ")) {
          pressOn();
        }
      },
      { signal }
    );
    control.addEventListener(
      "keyup",
      (event) => {
        if (event.key === "Enter" || event.key === " ") {
          pressOff();
        }
      },
      { signal }
    );

    if (
      control.getAttribute("data-sm-toggle") === "client" &&
      control.hasAttribute("aria-pressed")
    ) {
      control.addEventListener(
        "click",
        () => {
          if (isDisabledEl(control)) return;
          const next = control.getAttribute("aria-pressed") !== "true";
          control.setAttribute("aria-pressed", next ? "true" : "false");
          control.classList.toggle("sm-icon-button--selected", next);
          const unSel = control.querySelector(".sm-icon-button__icon-slot--unselected");
          const sel = control.querySelector(".sm-icon-button__icon-slot--selected");
          if (unSel instanceof HTMLElement) unSel.hidden = next;
          if (sel instanceof HTMLElement) sel.hidden = !next;
          control.dispatchEvent(new Event("change", { bubbles: true }));
        },
        { signal }
      );
    }
  }
}

/**
 * `<surface-segmented-button>`: Roving tabindex, RTL arrows, single/multi selection.
 */
export class SurfaceSegmentedButtonElement extends SurfaceElement {
  static parts = [".sm-segmented"];

  mount(signal) {
    const root = this.querySelector(".sm-segmented");
    if (!root) return;

    const isMulti = this.getAttribute("data-sm-selection") === "multiple";
    const showCheck = this.getAttribute("data-sm-show-check") !== "false";

    const allItems = () =>
      /** @type {HTMLElement[]} */ (
        Array.from(root.querySelectorAll(".sm-segmented__item"))
      );
    const enabledItems = () => allItems().filter((el) => !isDisabledEl(el));
    // Inside a toolbar, the toolbar owns the one Tab stop.
    if (!this.closest("surface-toolbar")) keepOneTabStop(root, allItems, signal);

    const syncItemVisual = (item, selected) => {
      item.classList.toggle("sm-segmented__item--selected", selected);
      if (isMulti) {
        item.setAttribute("aria-pressed", selected ? "true" : "false");
      } else {
        item.setAttribute("aria-checked", selected ? "true" : "false");
      }
      const checkWrap = item.querySelector(".sm-segmented__check-wrap");
      const iconWrap = item.querySelector(".sm-segmented__icon-wrap");
      const hasLabel = item.querySelector(".sm-segmented__label") !== null;
      if (checkWrap instanceof HTMLElement) {
        checkWrap.hidden = !(showCheck && selected);
      }
      if (iconWrap instanceof HTMLElement && hasLabel && showCheck) {
        iconWrap.hidden = selected;
      }
    };

    const selectItem = (target, shouldFocus) => {
      if (isDisabledEl(target)) return;
      const items = allItems();
      if (isMulti) {
        const next = target.getAttribute("aria-pressed") !== "true";
        syncItemVisual(target, next);
      } else {
        for (const item of items) {
          syncItemVisual(item, item === target);
        }
      }
      const enabled = enabledItems();
      const idx = enabled.indexOf(target);
      if (idx >= 0) {
        applyRovingTabindex(enabled, idx, shouldFocus);
      }
      root.dispatchEvent(new Event("change", { bubbles: true }));
    };

    root.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const item = target.closest(".sm-segmented__item");
        if (!(item instanceof HTMLElement) || !root.contains(item)) return;
        selectItem(item, false);
      },
      { signal }
    );

    root.addEventListener(
      "keydown",
      (event) => {
        const items = enabledItems();
        if (items.length === 0) return;
        const target = event.target;
        if (!(target instanceof Element)) return;
        const current = target.closest(".sm-segmented__item");
        if (!(current instanceof HTMLElement)) return;
        const currentIndex = items.indexOf(current);
        if (currentIndex < 0) return;

        const rtl = isRtl(root);
        let nextIndex = -1;
        if (event.key === "ArrowRight") {
          nextIndex = rtl
            ? (currentIndex - 1 + items.length) % items.length
            : (currentIndex + 1) % items.length;
        } else if (event.key === "ArrowLeft") {
          nextIndex = rtl
            ? (currentIndex + 1) % items.length
            : (currentIndex - 1 + items.length) % items.length;
        } else if (event.key === "Home") {
          nextIndex = 0;
        } else if (event.key === "End") {
          nextIndex = items.length - 1;
        }

        if (nextIndex >= 0) {
          event.preventDefault();
          if (!isMulti) {
            selectItem(items[nextIndex], true);
          } else {
            applyRovingTabindex(items, nextIndex, true);
          }
        }
      },
      { signal }
    );
  }
}

/**
 * `<surface-button-group>`: Roving tabindex, connected press morph, optional selection.
 */
export class SurfaceButtonGroupElement extends SurfaceElement {
  static parts = [".sm-button-group"];

  mount(signal) {
    const root = this.querySelector(".sm-button-group");
    if (!root) return;

    const selection = this.getAttribute("data-sm-selection") || "none";
    const allItems = () =>
      /** @type {HTMLElement[]} */ (
        Array.from(root.querySelectorAll(".sm-button-group__item"))
      );
    const enabledItems = () => allItems().filter((el) => !isDisabledEl(el));
    // Inside a toolbar, the toolbar owns the one Tab stop.
    if (!this.closest("surface-toolbar")) keepOneTabStop(root, allItems, signal);

    root.addEventListener(
      "pointerdown",
      (event) => {
        const item = event.target instanceof Element
          ? event.target.closest(".sm-button-group__item")
          : null;
        if (item && !isDisabledEl(item)) {
          item.classList.add("sm-button-group__item--pressing");
        }
      },
      { signal }
    );

    const clearPress = () => {
      for (const el of root.querySelectorAll(".sm-button-group__item--pressing")) {
        el.classList.remove("sm-button-group__item--pressing");
      }
    };
    root.addEventListener("pointerup", clearPress, { signal });
    root.addEventListener("pointercancel", clearPress, { signal });
    root.addEventListener("pointerleave", clearPress, { signal });

    root.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const item = target.closest(".sm-button-group__item");
        if (!(item instanceof HTMLElement) || isDisabledEl(item)) return;

        const enabled = enabledItems();
        const idx = enabled.indexOf(item);
        if (idx >= 0) applyRovingTabindex(enabled, idx, false);

        if (selection === "single") {
          // Clear every item, including a disabled one that SSR pre-selected,
          // so single-select never shows two selections.
          for (const el of root.querySelectorAll(".sm-button-group__item")) {
            const sel = el === item;
            el.classList.toggle("sm-button-group__item--selected", sel);
            el.setAttribute("aria-pressed", sel ? "true" : "false");
          }
          root.dispatchEvent(new Event("change", { bubbles: true }));
        } else if (selection === "multiple") {
          const next = item.getAttribute("aria-pressed") !== "true";
          item.classList.toggle("sm-button-group__item--selected", next);
          item.setAttribute("aria-pressed", next ? "true" : "false");
          root.dispatchEvent(new Event("change", { bubbles: true }));
        }
      },
      { signal }
    );

    root.addEventListener(
      "keydown",
      (event) => {
        const items = enabledItems();
        if (items.length === 0) return;
        const current = event.target instanceof Element
          ? event.target.closest(".sm-button-group__item")
          : null;
        if (!(current instanceof HTMLElement)) return;
        const idx = items.indexOf(current);
        if (idx < 0) return;

        const rtl = isRtl(root);
        let next = -1;
        if (event.key === "ArrowRight") {
          next = rtl
            ? (idx - 1 + items.length) % items.length
            : (idx + 1) % items.length;
        } else if (event.key === "ArrowLeft") {
          next = rtl
            ? (idx + 1) % items.length
            : (idx - 1 + items.length) % items.length;
        } else if (event.key === "Home") {
          next = 0;
        } else if (event.key === "End") {
          next = items.length - 1;
        }

        if (next >= 0) {
          event.preventDefault();
          applyRovingTabindex(items, next, true);
        }
      },
      { signal }
    );
  }
}

/**
 * `<surface-split-button>`: Trailing disclosure menu with full MD3 Menu UX.
 */
export class SurfaceSplitButtonElement extends SurfaceElement {
  static parts = [".sm-split-button", "[data-sm-split-trigger]", '[role="menu"]'];

  mount(signal, again) {
    this._menu = null;
    const root = this.querySelector(".sm-split-button");
    const trigger = /** @type {HTMLElement | null} */ (
      this.querySelector("[data-sm-split-trigger]")
    );
    const list = /** @type {HTMLElement | null} */ (
      this.querySelector('[role="menu"]')
    );
    if (!root || !trigger || !list) return;

    /** @returns {["below" | "above", "start" | "end"]} */
    const prefer = () => {
      const placement = preferredPlacement(root, "bottom-end");
      return [placement.startsWith("top") ? "above" : "below", placement.endsWith("start") ? "start" : "end"];
    };
    const [preferredVertical, preferredAlign] = prefer();

    this._menu = attachMenuController({
      host: this,
      root,
      trigger,
      list,
      openClass: "sm-split-button--open",
      prefer,
      // The leading button is no part of the menu.
      standIn: (lost) =>
        lost.matches(".sm-split-button__leading")
          ? /** @type {HTMLElement | null} */ (this.querySelector(".sm-split-button__leading"))
          : null,
      preferredVertical,
      preferredAlign,
      signal,
      again,
    });
  }

  contentChanged() {
    this._menu?.restoreFocus();
  }
}

/**
 * `<surface-fab-menu>`: Expandable FAB speed-dial menu with icon/label swap,
 * roving tabindex, 500ms typeahead, viewport flip, and Escape focus restoration.
 */
export class SurfaceFabMenuElement extends SurfaceElement {
  static parts = [".sm-fab-menu", "[data-sm-fab-toggle]", '[role="menu"]'];

  mount(signal, again) {
    this._menu = null;
    const root = this.querySelector(".sm-fab-menu");
    const trigger = /** @type {HTMLElement | null} */ (
      this.querySelector("[data-sm-fab-toggle]")
    );
    const list = /** @type {HTMLElement | null} */ (
      this.querySelector('[role="menu"]')
    );
    if (!root || !trigger || !list) return;

    const openIcon = trigger.querySelector(".sm-fab-menu__icon-open");
    const closeIcon = trigger.querySelector(".sm-fab-menu__icon-close");
    const openLabel = trigger.getAttribute("data-sm-open-label") || "Open menu";
    const closeLabel = trigger.getAttribute("data-sm-close-label") || "Close menu";

    this._menu = attachMenuController({
      host: this,
      root,
      trigger,
      list,
      openClass: "sm-fab-menu--open",
      preferredVertical: "above",
      preferredAlign: "end",
      onOpenChange: (open) => {
        if (openIcon instanceof HTMLElement) openIcon.hidden = open;
        if (closeIcon instanceof HTMLElement) closeIcon.hidden = !open;
        trigger.setAttribute("aria-label", open ? closeLabel : openLabel);
      },
      signal,
      again,
    });
  }

  contentChanged() {
    this._menu?.restoreFocus();
  }
}

let sliderUid = 0;
/** The value and `aria-valuetext` that the server wrote, by input. */
const sliderServerText = new WeakMap();

/**
 * `<surface-slider>`: Syncs floating `<output>` bubble and discrete stops.
 *
 * `aria-valuetext` must match the value (issue 509). With
 * `data-sm-value-format` it is the format at each value. Without, the text of
 * the server stays at the value of the server only. The listener is on the host
 * in the capture phase, so it writes before the listeners of the application,
 * and their text is kept.
 */
export class SurfaceSliderElement extends SurfaceElement {
  static parts = [
    ".sm-slider",
    "input.sm-slider__input",
    ".sm-slider__bubble",
    "[data-sm-stop-value]",
  ];

  mount(signal) {
    const root = this.querySelector(".sm-slider");
    const input = /** @type {HTMLInputElement | null} */ (
      this.querySelector("input.sm-slider__input")
    );
    if (!root || !input) return;

    const bubble = this.querySelector(".sm-slider__bubble");
    const stops = Array.from(this.querySelectorAll("[data-sm-stop-value]"));
    const format = input.getAttribute("data-sm-value-format");
    const template = format && format.includes("{value}") ? format : null;
    // Read once: a second mount would read what this script wrote.
    let server = sliderServerText.get(input);
    if (!server) {
      server = { value: Number(input.defaultValue), text: input.getAttribute("aria-valuetext") };
      sliderServerText.set(input, server);
    }

    // The fill goes through a constructable stylesheet, not an inline style, so
    // a strict style-src CSP allows it.
    const scope = root.getRootNode();
    const canAdopt =
      typeof CSSStyleSheet === "function" &&
      "replaceSync" in CSSStyleSheet.prototype &&
      scope && Array.isArray(scope.adoptedStyleSheets);
    const uid = `s${++sliderUid}`;
    const fillSheet = canAdopt ? new CSSStyleSheet() : null;
    if (fillSheet) {
      root.setAttribute("data-sm-slider-uid", uid);
      scope.adoptedStyleSheets = [...scope.adoptedStyleSheets, fillSheet];
      signal.addEventListener(
        "abort",
        () => {
          scope.adoptedStyleSheets = scope.adoptedStyleSheets.filter((x) => x !== fillSheet);
        },
        { once: true }
      );
    }
    // The fill of the track, and the place of the bubble as a number.
    const setFill = (ratio) => {
      const clamped = Math.min(1, Math.max(0, ratio));
      if (fillSheet) {
        fillSheet.replaceSync(
          `[data-sm-slider-uid="${uid}"]{--sm-slider-fill:${clamped * 100}%;--sm-slider-ratio:${clamped}}`
        );
      }
    };

    // The bubble says what a screen reader hears.
    const show = () => {
      if (bubble) bubble.textContent = input.getAttribute("aria-valuetext") ?? input.value;
    };
    const speak = () => {
      let text = null;
      if (template) text = template.split("{value}").join(input.value);
      else if (server.text !== null && Number(input.value) === server.value) text = server.text;
      if (text === null) input.removeAttribute("aria-valuetext");
      else input.setAttribute("aria-valuetext", text);
      show();
    };

    const sync = () => {
      speak();
      const num = Number.parseFloat(input.value);
      const lo = Number.parseFloat(input.min || "0");
      const hi = Number.parseFloat(input.max || "100");
      if (Number.isFinite(num) && hi > lo) {
        setFill((num - lo) / (hi - lo));
      }
      for (const stop of stops) {
        const sv = Number.parseFloat(stop.getAttribute("data-sm-stop-value") || "0");
        stop.classList.toggle("sm-slider__stop--active", Number.isFinite(num) && sv <= num);
      }
    };

    this.addEventListener(
      "input",
      (event) => {
        if (event.target === input) sync();
      },
      { capture: true, signal }
    );
    // Text that the application writes, at any time.
    const written = new MutationObserver(show);
    written.observe(input, { attributeFilter: ["aria-valuetext"] });
    signal.addEventListener("abort", () => written.disconnect(), { once: true });
    // The value changes after the event, and only if nobody stops it. The
    // form may be outside the element.
    input.getRootNode().addEventListener(
      "reset",
      (event) => {
        if (event.target !== input.form) return;
        setTimeout(() => {
          if (!event.defaultPrevented && !signal.aborted) sync();
        });
      },
      { capture: true, signal }
    );
    input.addEventListener(
      "pointerdown",
      () => root.classList.add("sm-slider--active"),
      { signal }
    );
    const deactivate = () => root.classList.remove("sm-slider--active");
    input.addEventListener("pointerup", deactivate, { signal });
    input.addEventListener("pointercancel", deactivate, { signal });
    input.addEventListener("blur", deactivate, { signal });
    sync();
  }
}

/** A scroll has settled after this long with no scroll event and no finger. */
const SCROLL_SETTLE_MS = 150;
/** A pointer that moves less than this on each axis presses; more drags. */
const PRESS_SLOP_PX = 6;

/**
 * A scroll snap column that shows one row in its middle and picks the row that
 * a scroll of the user leaves there. A scroll of a script picks nothing.
 *
 * It does not use `scrollend`, which some browsers do not have: a scroll has
 * settled when no scroll event came for `SCROLL_SETTLE_MS` and no finger or
 * mouse holds the column.
 *
 * @param {HTMLElement} column The box that scrolls; its children are the rows.
 * @param {object} options
 * @param {AbortSignal} options.signal
 * @param {() => number} options.selected Index of the row to show, or -1 to stay.
 * @param {() => boolean} options.isLocked The user may not pick.
 * @param {(index: number) => void} options.pick The user left this row in the middle.
 */
function attachScrollColumn(column, { signal, selected, isLocked, pick }) {
  // The user asked to scroll, and the column then moved.
  let intent = false;
  let byUser = false;
  let fingers = false;
  /** @type {{ id: number, y: number, top: number, moved: boolean } | null} */
  let drag = null;
  let timer = 0;

  /** The scroll position that puts the row in the middle. */
  const topOf = (row) => row.offsetTop + row.offsetHeight / 2 - column.clientHeight / 2;
  const behaviorOf = (behavior) => (prefersReducedMotion() ? "instant" : behavior);
  const scrollToRow = (row, behavior) => {
    const top = topOf(row);
    if (Math.abs(column.scrollTop - top) > 1) {
      column.scrollTo({ top, behavior: behaviorOf(behavior) });
    }
  };
  const middle = () => {
    const rows = column.children;
    if (rows.length < 2) return 0;
    const first = topOf(rows[0]);
    const pitch = (topOf(rows[rows.length - 1]) - first) / (rows.length - 1);
    if (!(pitch > 0)) return -1;
    return Math.min(rows.length - 1, Math.max(0, Math.round((column.scrollTop - first) / pitch)));
  };

  /** Put the selected row in the middle. A column with no size waits. */
  const show = (behavior = "instant") => {
    intent = false;
    byUser = false;
    clearTimeout(timer);
    const row = column.children[selected()];
    if (row && column.clientHeight) scrollToRow(row, behavior);
  };

  const settle = () => {
    if (fingers || drag) return;
    if (!byUser || isLocked()) {
      show();
      return;
    }
    intent = false;
    byUser = false;
    const index = middle();
    if (index >= 0 && column.clientHeight) pick(index);
  };
  const settleLater = () => {
    clearTimeout(timer);
    timer = setTimeout(settle, SCROLL_SETTLE_MS);
  };
  signal.addEventListener("abort", () => clearTimeout(timer), { once: true });

  column.addEventListener(
    "scroll",
    () => {
      if (intent) byUser = true;
      settleLater();
    },
    { signal, passive: true }
  );
  column.addEventListener(
    "wheel",
    (event) => {
      // With Ctrl the wheel zooms.
      if (!event.ctrlKey && event.deltaY) intent = true;
    },
    { signal, passive: true }
  );
  column.addEventListener("touchstart", () => (fingers = true), { signal, passive: true });
  column.addEventListener("touchmove", () => (intent = true), { signal, passive: true });
  const lift = (event) => {
    if (event.touches.length) return;
    fingers = false;
    settleLater();
  };
  column.addEventListener("touchend", lift, { signal, passive: true });
  column.addEventListener("touchcancel", lift, { signal, passive: true });

  // The column takes no focus: the field keeps it, and with it the keys.
  column.addEventListener("mousedown", (event) => event.preventDefault(), { signal });

  // A mouse drags the column as a finger does. The capture of a drag also sends
  // its click to the column, so the click picks no row.
  column.addEventListener(
    "pointerdown",
    (event) => {
      if (event.pointerType !== "mouse" || event.button !== 0 || isLocked()) return;
      drag = { id: event.pointerId, y: event.clientY, top: column.scrollTop, moved: false };
    },
    { signal }
  );
  column.addEventListener(
    "pointermove",
    (event) => {
      if (!drag || event.pointerId !== drag.id) return;
      // The button came up where this column did not see it.
      if (!(event.buttons & 1)) {
        drop(event);
        return;
      }
      const dy = event.clientY - drag.y;
      if (!drag.moved) {
        if (Math.abs(dy) < PRESS_SLOP_PX) return;
        drag.moved = true;
        column.setPointerCapture?.(event.pointerId);
        column.classList.add("sm-scroll-field__wheel--dragging");
      }
      intent = true;
      column.scrollTop = drag.top - dy;
    },
    { signal }
  );
  const drop = (event) => {
    if (!drag || event.pointerId !== drag.id) return;
    const { moved } = drag;
    drag = null;
    if (!moved) return;
    column.classList.remove("sm-scroll-field__wheel--dragging");
    const row = column.children[middle()];
    if (row) scrollToRow(row, "smooth");
    settleLater();
  };
  column.addEventListener("pointerup", drop, { signal });
  // A press near an edge can leave the column before it is a drag. The capture
  // waits until then: at the press it would take the click from the row.
  column.addEventListener(
    "pointerleave",
    (event) => {
      if (drag && !drag.moved && event.pointerId === drag.id) {
        column.setPointerCapture?.(event.pointerId);
      }
    },
    { signal }
  );
  column.addEventListener("pointercancel", drop, { signal });
  // A field in a closed dialog or a hidden panel has no size yet.
  if (typeof ResizeObserver === "function") {
    const observer = new ResizeObserver(() => {
      // A column that is hidden while it scrolls picks nothing later.
      if (!column.clientHeight) intent = byUser = false;
      else if (!byUser) show();
    });
    observer.observe(column);
    signal.addEventListener("abort", () => observer.disconnect(), { once: true });
  } else {
    show();
  }

  /** The user scrolls it now, and the row that comes to rest will be picked. */
  const isScrolling = () => byUser || fingers || Boolean(drag?.moved);

  return { show, isScrolling };
}

/** The objects that `watchWrites` puts between an element and its prototype. */
const watchLayers = new WeakSet();

/**
 * The setters that `watchWrites` puts on an element itself, with the one below.
 * @type {WeakMap<Function, Function>}
 */
const watchSetters = new WeakMap();

/**
 * A property that calls `after` after each write or call.
 * @param {PropertyDescriptor} found
 * @param {() => void} after
 * @returns {PropertyDescriptor}
 */
function watchedProperty(found, after) {
  const { get, set, value: method, enumerable } = found;
  if (set) {
    const watched = function (/** @type {unknown} */ value) {
      set.call(this, value);
      after();
    };
    watchSetters.set(watched, set);
    return {
      configurable: true,
      enumerable,
      get() {
        return get?.call(this);
      },
      set: watched,
    };
  }
  return {
    configurable: true,
    enumerable,
    writable: true,
    value(/** @type {unknown[]} */ ...args) {
      const result = method.apply(this, args);
      after();
      return result;
    },
  };
}

/**
 * Call `after` when a script writes the property or calls the method of this
 * one element: neither fires an event. A frozen element, or an own property
 * that cannot be redefined, stays as it is: its writes are not seen.
 *
 * The element itself gets no property, because React then leaves its own one
 * out and hears each change twice. React puts it there when it takes over the
 * HTML of the server. That one is watched once the attribute is written or the
 * user comes to the control.
 */
function watchWrites(el, name, signal, after) {
  const run = () => {
    if (!signal.aborted) after();
  };
  const watchable = (/** @type {PropertyDescriptor | undefined} */ found) =>
    found && (found.set || typeof found.value === "function");

  /** @type {Function | undefined} */
  let mine;
  const watchOwn = () => {
    const own = Object.getOwnPropertyDescriptor(el, name);
    if (!own || !watchable(own)) return;
    // Another watcher may have wrapped this one.
    for (let set = own.set && /** @type {Function | undefined} */ (own.set); set; set = watchSetters.get(set)) {
      if (set === mine) return;
    }
    const watched = watchedProperty(own, run);
    try {
      Object.defineProperty(el, name, watched);
    } catch (_error) {
      return;
    }
    mine = watched.set;
    signal.addEventListener(
      "abort",
      () => {
        const now = Object.getOwnPropertyDescriptor(el, name);
        // Another script may have wrapped this one since.
        if (now && now.set === watched.set && now.value === watched.value) Object.defineProperty(el, name, own);
      },
      { once: true }
    );
  };

  if (Object.hasOwn(el, name)) {
    watchOwn();
    return;
  }
  const base = Object.getPrototypeOf(el);
  let found;
  for (let from = base; from && !found; from = Object.getPrototypeOf(from)) {
    found = Object.getOwnPropertyDescriptor(from, name);
  }
  if (!found || !watchable(found)) return;
  const layer = Object.create(base, { [name]: watchedProperty(found, run) });
  try {
    Object.setPrototypeOf(el, layer);
  } catch (_error) {
    return;
  }
  watchLayers.add(layer);
  signal.addEventListener(
    "abort",
    () => {
      delete layer[name];
      // One below another goes when that one goes.
      for (
        let top = Object.getPrototypeOf(el);
        watchLayers.has(top) && !Reflect.ownKeys(top).length;
        top = Object.getPrototypeOf(el)
      ) {
        Object.setPrototypeOf(el, Object.getPrototypeOf(top));
      }
    },
    { once: true }
  );
  if (!found.set) return;
  for (const type of ["focusin", "pointerdown"]) {
    el.addEventListener(type, watchOwn, { signal, capture: true });
  }
  followHost(el, signal, { attributeFilter: ["value", "checked"] }, watchOwn);
}

/**
 * Write what the user picked, with the setter of the browser. A framework such
 * as React defines `value` on the node and reports a change only when the value
 * differs from what its own setter saw last. The caller fires the event.
 *
 * @param {HTMLInputElement | HTMLSelectElement} control
 * @param {string | number} value
 * @param {"value" | "selectedIndex"} [name]
 */
function writeForUser(control, value, name = "value") {
  // The prototype of the element class: a customized built-in has more in its
  // chain, and these setters take an element of another window too.
  const proto = control.localName === "select" ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(proto, name).set.call(control, value);
}

/** A column of more values than this is not drawn, as in the Rust builder. */
const SCROLL_COLUMN_MAX_VALUES = 201;
/** PageUp and PageDown move this many steps or choices. */
const SCROLL_PAGE_STEPS = 10;

/**
 * `<surface-scroll-field>`: the column, the step buttons and the keys of a
 * scroll field. The input or select stays the one control and the form value.
 */
export class SurfaceScrollFieldElement extends SurfaceElement {
  mount(signal) {
    const root = this.querySelector(".sm-scroll-field");
    const input = /** @type {HTMLInputElement | null} */ (
      root?.querySelector("input.sm-scroll-field__input") ?? null
    );
    const select = /** @type {HTMLSelectElement | null} */ (
      root?.querySelector("select.sm-scroll-field__select") ?? null
    );
    const control = input || select;
    const wheel = /** @type {HTMLElement | null} */ (
      root?.querySelector(".sm-scroll-field__wheel") ?? null
    );

    // A server may render new content into the same element.
    if (typeof MutationObserver === "function") {
      const replaced = new MutationObserver(() => {
        const now = this.querySelector(".sm-scroll-field");
        const stale =
          now !== root ||
          (control && !root.contains(control)) ||
          (wheel && !root.contains(wheel));
        if (stale) this.connectedCallback();
      });
      replaced.observe(this, { childList: true, subtree: true });
      signal.addEventListener("abort", () => replaced.disconnect(), { once: true });
    }
    if (!root || !control) return;

    const looping = root.getAttribute("data-sm-looping") === "true";
    const isLocked = () => control.matches(":disabled") || Boolean(input?.readOnly);
    /** The range of a number field. Parts that are missing are not finite. */
    const range = () => {
      const min = Number.parseFloat(input.min);
      const max = Number.parseFloat(input.max);
      const rawStep = Number.parseFloat(input.step);
      const step = Number.isFinite(rawStep) && rawStep > 0 ? rawStep : 1;
      // Round to the step's decimals so 0.1 steps do not drift.
      const decimals = Math.max(
        (String(step).split(".")[1] || "").length,
        (String(min).split(".")[1] || "").length
      );
      return { min, max, step, round: (value) => Number(value.toFixed(decimals)) };
    };

    const rows = () => (wheel ? Array.from(wheel.children) : []);
    const valueOf = (row) => row.getAttribute("data-sm-scroll-value") ?? "";
    /** Whether the row is the value of the field. */
    const isValue = (row, index) => {
      if (select) return index === select.selectedIndex;
      return input.value !== "" && Number(valueOf(row)) === Number(input.value);
    };
    /** The row to show: the value, else the nearest one. */
    const shownRow = () => {
      if (select) return select.selectedIndex;
      const value = Number.parseFloat(input.value);
      if (!Number.isFinite(value)) return -1;
      let best = -1;
      let away = Infinity;
      rows().forEach((row, index) => {
        const distance = Math.abs(Number(valueOf(row)) - value);
        if (distance < away) [best, away] = [index, distance];
      });
      return best;
    };
    const mark = () => {
      rows().forEach((row, index) => {
        row.classList.toggle("sm-scroll-field__option--active", isValue(row, index));
      });
      if (!input) return;
      if (input.value === "") input.removeAttribute("aria-valuenow");
      else input.setAttribute("aria-valuenow", input.value);
    };

    let column = null;
    const sync = (behavior) => {
      mark();
      column?.show(behavior);
    };

    // What the user commits: one `input`, then one `change`. A number field
    // takes a number; a select takes the place of a choice, since two choices
    // may have the same value.
    let committing = false;
    const commit = (to) => {
      const same = select
        ? select.selectedIndex === to
        : input.value !== "" && Number(input.value) === to;
      if (same) return;
      committing = true;
      if (select) writeForUser(select, to, "selectedIndex");
      else writeForUser(input, String(to));
      mark();
      control.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
      control.dispatchEvent(new Event("change", { bubbles: true }));
      committing = false;
    };
    /** Commit from a press or a key: the column moves to the value. */
    const choose = (to) => {
      commit(to);
      sync("smooth");
    };
    const chooseRow = (row) => {
      if (row) choose(select ? rows().indexOf(row) : Number(valueOf(row)));
    };

    const stepBy = (delta) => {
      if (isLocked()) return;
      if (input) {
        const { min, max, step, round } = range();
        const parsed = Number.parseFloat(input.value);
        // 0 is a value, not a missing one. Without a value, start at min or 0.
        const cur = Number.isFinite(parsed) ? parsed : Number.isFinite(min) ? min : 0;
        let next = round(cur + delta * step);
        if (next > max) next = looping && Number.isFinite(min) ? min : max;
        if (next < min) next = looping && Number.isFinite(max) ? max : min;
        choose(next);
      } else if (select.options.length > 0) {
        const len = select.options.length;
        let next = select.selectedIndex + delta;
        if (next >= len) next = looping ? 0 : len - 1;
        if (next < 0) next = looping ? len - 1 : 0;
        choose(next);
      }
    };

    /** PageUp, PageDown, and Home and End of a select. It stops at the ends. */
    const jump = (key) => {
      if (select) {
        const last = select.options.length - 1;
        if (last < 0) return;
        const to = {
          Home: 0,
          End: last,
          PageUp: select.selectedIndex - SCROLL_PAGE_STEPS,
          PageDown: select.selectedIndex + SCROLL_PAGE_STEPS,
        }[key];
        choose(Math.min(last, Math.max(0, to)));
        return;
      }
      const { min, max, step, round } = range();
      const base = Number.isFinite(min) ? min : 0;
      const parsed = Number.parseFloat(input.value);
      // In steps from the base. A value between steps counts from its neighbor.
      const at = Number.isFinite(parsed) ? round((parsed - base) / step) : 0;
      let steps =
        key === "PageUp"
          ? Math.floor(at + 1e-7) + SCROLL_PAGE_STEPS
          : Math.ceil(at - 1e-7) - SCROLL_PAGE_STEPS;
      if (Number.isFinite(max)) steps = Math.min(steps, Math.floor((max - base) / step + 1e-7));
      if (Number.isFinite(min)) steps = Math.max(steps, 0);
      choose(round(base + steps * step));
    };

    control.addEventListener(
      "keydown",
      (event) => {
        if (event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey) return;
        // An input method that composes owns its keys.
        if (event.isComposing || event.keyCode === 229) return;
        // Home and End move the caret of a number field.
        const ours =
          event.key === "PageUp" ||
          event.key === "PageDown" ||
          (select && (event.key === "Home" || event.key === "End"));
        if (!ours || control.matches(":disabled")) return;
        event.preventDefault();
        if (!isLocked()) jump(event.key);
      },
      { signal }
    );

    root.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const stepBtn = target.closest("[data-sm-scroll-step]");
        if (stepBtn && !isDisabledEl(stepBtn)) {
          const dir = Number.parseInt(stepBtn.getAttribute("data-sm-step-dir") || "0", 10);
          if (dir !== 0) stepBy(dir);
          return;
        }
        const row = target.closest(".sm-scroll-field__option");
        if (row && !isLocked()) chooseRow(row);
      },
      { signal }
    );

    for (const type of ["input", "change"]) {
      control.addEventListener(
        type,
        () => {
          if (!committing) sync();
        },
        { signal }
      );
    }
    // A script writes the value without an event. The column reads the layout,
    // so it follows once after all writes of a task.
    let written = false;
    const followWrites = () => {
      // A write during a commit is followed by the commit.
      if (written || committing) return;
      written = true;
      queueMicrotask(() => {
        written = false;
        if (!signal.aborted) sync();
      });
    };
    for (const name of input
      ? ["value", "valueAsNumber", "stepUp", "stepDown"]
      : ["value", "selectedIndex"]) {
      watchWrites(control, name, signal, followWrites);
    }
    // The value changes after the event, and only if nobody stops it. The
    // form may be outside the element.
    control.getRootNode().addEventListener(
      "reset",
      (event) => {
        if (event.target !== control.form) return;
        setTimeout(() => {
          if (!event.defaultPrevented && !signal.aborted) sync();
        });
      },
      { capture: true, signal }
    );

    /** The rows of the range or the choices that the field has now. */
    const rebuild = () => {
      if (!wheel) return;
      let wanted;
      if (select) {
        wanted = Array.from(select.options, (option) => [option.value, option.label]);
      } else {
        const { min, max, step, round } = range();
        if (!Number.isFinite(min) || !Number.isFinite(max) || max <= min) return;
        const count = Math.floor((max - min) / step + 1e-7) + 1;
        wheel.hidden = count > SCROLL_COLUMN_MAX_VALUES;
        wanted = wheel.hidden
          ? []
          : Array.from({ length: count }, (_, i) => {
              const value = String(round(min + i * step));
              return [value, value];
            });
      }
      const now = rows();
      if (
        now.length === wanted.length &&
        now.every((row, i) => valueOf(row) === wanted[i][0] && row.textContent === wanted[i][1])
      ) {
        return;
      }
      wheel.replaceChildren(
        ...wanted.map(([value, label]) => {
          const row = document.createElement("li");
          row.className = "sm-scroll-field__option";
          row.setAttribute("data-sm-scroll-value", value);
          row.textContent = label;
          return row;
        })
      );
    };

    // Changes of the application and of a re-render of the server.
    if (typeof MutationObserver === "function") {
      const changed = new MutationObserver((records) => {
        const domain = records.some(
          (record) =>
            record.type === "childList" ||
            ["min", "max", "step", "label"].includes(record.attributeName) ||
            (select && record.attributeName === "value")
        );
        if (domain) rebuild();
        sync();
      });
      changed.observe(control, {
        attributeFilter: ["min", "max", "step", "value", "selected", "label"],
        childList: Boolean(select),
        subtree: Boolean(select),
      });
      signal.addEventListener("abort", () => changed.disconnect(), { once: true });
    }

    if (wheel) {
      column = attachScrollColumn(wheel, {
        signal,
        selected: shownRow,
        isLocked,
        pick: (index) => chooseRow(wheel.children[index]),
      });
    }
    mark();
  }
}

/**
 * `<surface-search>`: WAI-ARIA combobox filtering, active descendant navigation,
 * clear button, and two-stage Escape layer isolation.
 */
export class SurfaceSearchElement extends SurfaceElement {
  static parts = [".sm-search", ".sm-search__input", "[data-sm-search-clear]", '[role="listbox"]'];

  mount(signal, again) {
    const root = this.querySelector(".sm-search");
    const input = /** @type {HTMLInputElement | null} */ (
      this.querySelector(".sm-search__input")
    );
    if (!root || !input) return;

    const clearBtn = /** @type {HTMLElement | null} */ (
      this.querySelector("[data-sm-search-clear]")
    );
    const list = /** @type {HTMLElement | null} */ (
      this.querySelector('[role="listbox"]')
    );
    let activeIdx = -1;
    let suppressOpenOnFocus = false;

    // The input is the one Tab stop of the combobox. Without the script, Tab
    // reaches the link or button of each suggestion.
    if (list) {
      const skipSuggestions = () => {
        for (const el of list.querySelectorAll('[role="option"] :is(a, button)')) {
          claimTabIndex(el, "-1");
        }
      };
      skipSuggestions();
      const observer = new MutationObserver(skipSuggestions);
      observer.observe(list, { subtree: true, childList: true });
      signal.addEventListener("abort", () => observer.disconnect(), { once: true });
    }

    const visibleOptions = () =>
      list
        ? /** @type {HTMLElement[]} */ (
            Array.from(list.querySelectorAll('[role="option"]')).filter(
              (el) => el instanceof HTMLElement && !el.hidden
            )
          )
        : [];

    const setListOpen = (open) => {
      // An old listener may still close after a new start: it speaks for the
      // input that is there now, and not for a list that is gone.
      if (!list || (signal.aborted && !this.contains(list))) return;
      const field = this.querySelector(".sm-search__input") || input;
      const opts = visibleOptions();
      const shouldOpen = open && opts.length > 0;
      list.hidden = !shouldOpen;
      root.classList.toggle("sm-search--open", shouldOpen);
      field.setAttribute("aria-expanded", shouldOpen ? "true" : "false");
      if (!shouldOpen) {
        activeIdx = -1;
        field.removeAttribute("aria-activedescendant");
        for (const el of list.querySelectorAll(".sm-search__option--active")) {
          el.classList.remove("sm-search__option--active");
          el.setAttribute("aria-selected", "false");
        }
      }
    };

    const setActive = (idx) => {
      const opts = visibleOptions();
      if (opts.length === 0) return;
      activeIdx = ((idx % opts.length) + opts.length) % opts.length;
      for (let i = 0; i < opts.length; i += 1) {
        const isAct = i === activeIdx;
        opts[i].classList.toggle("sm-search__option--active", isAct);
        opts[i].setAttribute("aria-selected", isAct ? "true" : "false");
      }
      const activeEl = opts[activeIdx];
      if (activeEl.id) {
        input.setAttribute("aria-activedescendant", activeEl.id);
      }
    };

    // Only one part may be new; the others follow the list. A list that
    // stayed open keeps its active suggestion.
    if (again && list) {
      const open = !list.hidden;
      root.classList.toggle("sm-search--open", open);
      input.setAttribute("aria-expanded", open ? "true" : "false");
      const active =
        open && list === this._list
          ? visibleOptions().findIndex((el) => el.classList.contains("sm-search__option--active"))
          : -1;
      if (active >= 0) setActive(active);
      else input.removeAttribute("aria-activedescendant");
    }
    this._list = list;

    const syncClear = () => {
      if (clearBtn) {
        clearBtn.hidden = input.value.length === 0;
      }
    };

    const filterOptions = () => {
      if (!list) return;
      const q = input.value.trim().toLowerCase();
      for (const opt of list.querySelectorAll('[role="option"]')) {
        if (!(opt instanceof HTMLElement)) continue;
        const text = (
          (opt.getAttribute("data-sm-search-value") || "") +
          " " +
          (opt.textContent || "")
        ).toLowerCase();
        opt.hidden = q.length > 0 && !text.includes(q);
      }
      activeIdx = -1;
      input.removeAttribute("aria-activedescendant");
    };

    const activateOption = (opt) => {
      const link = opt.querySelector("a[href]");
      if (link instanceof HTMLElement) {
        link.click();
        setListOpen(false);
        return;
      }
      const btn = opt.querySelector("button");
      if (btn instanceof HTMLElement) {
        btn.click();
        setListOpen(false);
        return;
      }
      const val = opt.getAttribute("data-sm-search-value") || opt.textContent || "";
      writeForUser(input, val.trim());
      syncClear();
      setListOpen(false);
      input.dispatchEvent(new Event("change", { bubbles: true }));
      input.focus();
    };

    input.addEventListener(
      "input",
      () => {
        syncClear();
        filterOptions();
        setListOpen(true);
      },
      { signal }
    );

    input.addEventListener(
      "focus",
      () => {
        if (suppressOpenOnFocus) return;
        if (list) {
          filterOptions();
          setListOpen(true);
        }
      },
      { signal }
    );

    input.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "ArrowDown" && list) {
          event.preventDefault();
          if (list.hidden) setListOpen(true);
          setActive(activeIdx < 0 ? 0 : activeIdx + 1);
        } else if (event.key === "ArrowUp" && list) {
          event.preventDefault();
          if (list.hidden) setListOpen(true);
          const opts = visibleOptions();
          setActive(activeIdx < 0 ? opts.length - 1 : activeIdx - 1);
        } else if (event.key === "Enter" && list && !list.hidden && activeIdx >= 0) {
          const opts = visibleOptions();
          if (opts[activeIdx]) {
            event.preventDefault();
            activateOption(opts[activeIdx]);
          }
        } else if (event.key === "Escape") {
          if ((!list || list.hidden) && input.value.length > 0) {
            event.preventDefault();
            event.stopPropagation();
            writeForUser(input, "");
            syncClear();
            filterOptions();
            input.dispatchEvent(new Event("input", { bubbles: true }));
          }
        }
      },
      { signal }
    );

    // Handle open-listbox Escape on `root` so pressing Escape while focus is
    // on a sibling inside `.sm-search--open` (such as the clear button) closes
    // the listbox, restores focus to `input`, and isolates outer modals.
    root.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape" && list && !list.hidden && !event.defaultPrevented) {
          event.preventDefault();
          event.stopPropagation();
          if (document.activeElement !== input) {
            suppressOpenOnFocus = true;
            input.focus();
            suppressOpenOnFocus = false;
          }
          setListOpen(false);
        }
      },
      { signal }
    );

    if (list) {
      list.addEventListener(
        "click",
        (event) => {
          const target = event.target instanceof Element ? event.target : null;
          const opt = target ? target.closest('[role="option"]') : null;
          if (!(opt instanceof HTMLElement)) return;
          // The user clicked the option's own link or button: its native
          // activation already runs. Calling `.click()` again would run a
          // command or submit twice.
          const native = target ? target.closest("a[href], button") : null;
          if (native && opt.contains(native)) {
            setListOpen(false);
            return;
          }
          activateOption(opt);
        },
        { signal }
      );
    }

    // Tabbing out leaves no stale `.sm-search--open` behind, so an outer
    // dialog, sheet or drawer still closes on Escape.
    closeOnFocusOut(this, () => setListOpen(false), signal);

    if (clearBtn) {
      clearBtn.addEventListener(
        "click",
        () => {
          writeForUser(input, "");
          syncClear();
          filterOptions();
          setListOpen(false);
          input.dispatchEvent(new Event("input", { bubbles: true }));
          input.dispatchEvent(new Event("change", { bubbles: true }));
          input.focus();
        },
        { signal }
      );
    }

    document.addEventListener(
      "click",
      (event) => {
        if (list && !list.hidden && event.target instanceof Node && !this.contains(event.target)) {
          setListOpen(false);
        }
      },
      { signal }
    );

    syncClear();
  }
}

// The handle button of a bottom sheet (issue 509).
const SHEET_HANDLE = "button.sm-sheet__handle-wrap";
// A release further down than this closes the sheet.
const SHEET_DRAG_CLOSE_PX = 56;
// Under this on each axis a pointer is a press, not a drag: the `SLOP` of the
// canvas (`surface-app/src/drag_motion.rs`).
const SHEET_DRAG_SLOP_PX = 6;

/**
 * Drag the handle of a modal bottom sheet down, with a finger, a mouse or a pen.
 * @param {Element} host
 * @param {Element} dialog
 * @param {AbortSignal} signal
 * @param {() => void} close Called for a release far enough down.
 */
function attachSheetDrag(host, dialog, signal, close) {
  /** @type {{ id: number, handle: Element, x: number, y: number, moved: boolean, offset: number } | null} */
  let drag = null;
  /** @type {Animation | null} */
  let back = null;
  // The click that follows a drag is no press of the button.
  let dragged = false;

  // While it is dragged, and while it slides back.
  const DRAGGED = "sm-sheet--dragged";
  const DRAGGING = "sm-sheet__handle-wrap--dragging";
  const surfaceOf = () =>
    /** @type {HTMLElement | null} */ (dialog.querySelector(".sm-sheet__surface"));
  // Through CSSOM, which a strict style-src CSP allows.
  const place = (/** @type {number | null} */ offset) => {
    const surface = surfaceOf();
    if (!surface) return;
    if (offset !== null) {
      surface.style.setProperty("--sm-sheet-drag", `${offset}px`);
      return;
    }
    surface.style.removeProperty("--sm-sheet-drag");
    if (!surface.getAttribute("style")) surface.removeAttribute("style");
  };
  const release = () => {
    drag?.handle.classList.remove(DRAGGING);
    drag = null;
  };
  const reset = () => {
    release();
    back?.cancel();
    back = null;
    place(null);
    dialog.classList.remove(DRAGGED);
  };
  const goBack = (/** @type {number} */ offset) => {
    const surface = surfaceOf();
    if (!offset || !surface?.animate || prefersReducedMotion()) {
      reset();
      return;
    }
    // Without the class of the handle the animation has the surface; the dialog
    // stays without a scroll box.
    release();
    back = surface.animate(
      [{ translate: `0 ${offset}px` }, { translate: "0 0" }],
      { duration: 200, easing: "cubic-bezier(0.2, 0, 0, 1)" }
    );
    // A new drag cancels it, and `finished` then rejects.
    back.finished.then(reset, () => {});
  };
  const moved = (
    /** @type {PointerEvent} */ event,
    /** @type {{ x: number, y: number }} */ from
  ) =>
    Math.max(Math.abs(event.clientX - from.x), Math.abs(event.clientY - from.y)) >=
    SHEET_DRAG_SLOP_PX;
  signal.addEventListener("abort", reset, { once: true });

  host.addEventListener(
    "pointerdown",
    (event) => {
      const down = /** @type {PointerEvent} */ (event);
      // A second finger or button does nothing.
      if (!down.isPrimary || down.button !== 0) return;
      if (drag?.handle.isConnected) return;
      const handle = /** @type {Element} */ (down.target).closest(SHEET_HANDLE);
      if (!handle || handle.closest(".sm-sheet") !== dialog) return;
      reset();
      dragged = false;
      try {
        handle.setPointerCapture(down.pointerId);
      } catch {
        // A pointer that is already gone, or an event that a script made.
        return;
      }
      drag = { id: down.pointerId, handle, x: down.clientX, y: down.clientY, moved: false, offset: 0 };
    },
    { signal }
  );

  host.addEventListener(
    "pointermove",
    (event) => {
      const move = /** @type {PointerEvent} */ (event);
      if (drag?.id !== move.pointerId) return;
      drag.moved ||= moved(move, drag);
      if (!drag.moved) return;
      drag.handle.classList.add(DRAGGING);
      dialog.classList.add(DRAGGED);
      drag.offset = Math.max(0, move.clientY - drag.y);
      place(drag.offset);
    },
    { signal }
  );

  host.addEventListener(
    "pointerup",
    (event) => {
      const up = /** @type {PointerEvent} */ (event);
      if (drag?.id !== up.pointerId) return;
      dragged = drag.moved || moved(up, drag);
      const distance = up.clientY - drag.y;
      if (!dragged) {
        reset();
      } else if (distance > SHEET_DRAG_CLOSE_PX) {
        reset();
        close();
      } else {
        goBack(Math.max(0, distance));
      }
    },
    { signal }
  );

  // A cancelled pointer goes back. After `pointerup` there is no drag left.
  for (const type of ["pointercancel", "lostpointercapture"]) {
    host.addEventListener(
      type,
      (event) => {
        if (drag?.id !== /** @type {PointerEvent} */ (event).pointerId) return;
        goBack(drag.offset);
      },
      { signal }
    );
  }

  return {
    reset,
    /** True once for the click that ends a drag. A key sends `detail` 0. */
    takeClick(/** @type {MouseEvent} */ event) {
      const taken = dragged && event.detail > 0;
      dragged = false;
      return taken;
    },
  };
}

/**
 * `<surface-sheet>`: Bottom & Side sheet controller with modal focus trap,
 * Escape layer isolation, backdrop close, and focus restoration. The handle
 * button of a bottom sheet closes it on a press and on a drag down.
 */
export class SurfaceSheetElement extends SurfaceElement {
  static parts = [".sm-sheet", ".sm-sheet__surface"];

  constructor() {
    super();
    /** @type {HTMLElement | null} */
    this._returnFocus = null;
    /** @type {FollowedLink | null} */
    this._followed = null;
  }

  mount(signal) {
    const sheet = this.querySelector(".sm-sheet");
    if (!sheet) return;

    followFocus(this, signal);
    const sheetId = this.getAttribute("data-sm-sheet-id") || sheet.id;
    const isModal = sheet.tagName === "DIALOG";
    const surface = sheet.querySelector(".sm-sheet__surface");

    const openSheet = (trigger) => {
      this._returnFocus = trigger instanceof HTMLElement ? trigger : null;
      this._followed = null;
      if (isModal) {
        const dlg = /** @type {HTMLDialogElement} */ (sheet);
        if (dlg.hasAttribute("open")) return;
        sheet.classList.add("sm-sheet--open");
        if (typeof dlg.showModal === "function") {
          readScrollLock();
          dlg.showModal();
          focusDialogStart(dlg);
        } else {
          dlg.setAttribute("open", "");
        }
      } else {
        openedByHost.delete(this);
        markStandard(true);
      }
    };

    const markStandard = (/** @type {boolean} */ open) => {
      if (sheet instanceof HTMLElement) sheet.hidden = !open;
      sheet.classList.toggle("sm-sheet--open", open);
      sheet.setAttribute("data-sm-open", open ? "true" : "false");
      ownWrites?.(open);
    };

    // The application opens or closes a standard sheet. The focus moves only out
    // of a sheet that closed.
    const before = isModal ? null : focusBefore(sheet, signal);
    const ownWrites = !before
      ? null
      : followStandard(sheet, signal, ["class", "data-sm-open", "hidden"], "sm-sheet--open", (open) => {
          const inside = sheet.contains(document.activeElement);
          if (open) {
            this._returnFocus = before();
            this._followed = null;
            openedByHost.add(this);
          }
          markStandard(open);
          if (open) return;
          sheet.dispatchEvent(new Event("close"));
          returnFocusOf(this, inside);
        });

    const closeSheet = (reason) => {
      if (isModal) {
        const dlg = /** @type {HTMLDialogElement} */ (sheet);
        if (!dlg.hasAttribute("open")) return;
        sheet.classList.remove("sm-sheet--open");
        if (typeof dlg.close === "function") {
          dlg.close(reason);
        } else {
          dlg.removeAttribute("open");
          dlg.dispatchEvent(new Event("close"));
        }
      } else {
        const move = !openedByHost.has(this) || !focusOutside(sheet);
        markStandard(false);
        sheet.dispatchEvent(new Event("close"));
        // After a link: once the click is done, as for a modal sheet.
        if (this._followed) setTimeout(() => returnFocusOf(this, move));
        else returnFocusOf(this, move);
      }
    };

    if (sheetId) {
      document.addEventListener(
        "click",
        (event) => {
          const target = event.target;
          if (!(target instanceof Element)) return;
          const opener = target.closest(
            `[data-sm-sheet-open="${escapeAttrValue(sheetId)}"]`
          );
          if (!opener || isDisabledEl(opener)) return;
          event.preventDefault();
          openSheet(opener);
        },
        { signal }
      );
    }

    const drag = isModal
      ? attachSheetDrag(this, sheet, signal, () => closeSheet("drag"))
      : null;

    this.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const handle = target.closest(SHEET_HANDLE);
        if (drag && handle && handle.closest(".sm-sheet") === sheet) {
          if (!drag.takeClick(event)) closeSheet("dismiss");
          return;
        }
        if (ownCloser(this, event, "data-sm-sheet-close", SurfaceSheetElement)) {
          closeByControl(this, event, () => closeSheet("dismiss"));
          return;
        }
        if (
          isModal &&
          event.target === sheet &&
          sheet.getAttribute("data-sm-close-on-backdrop") !== "false"
        ) {
          if (surface) {
            const rect = surface.getBoundingClientRect();
            const inside =
              event.clientX >= rect.left &&
              event.clientX <= rect.right &&
              event.clientY >= rect.top &&
              event.clientY <= rect.bottom;
            if (inside) return;
          }
          closeSheet("backdrop");
        }
      },
      { signal }
    );

    if (isModal) {
      const dlg = /** @type {HTMLDialogElement} */ (sheet);
      readScrollLockAtUpgrade();
      const show = () => {
        sheet.classList.add("sm-sheet--open");
        readScrollLock();
        dlg.showModal();
        focusDialogStart(dlg);
      };
      followWrittenOpen(this, dlg, signal, show);
      makeServerOpenModal(dlg, signal, show, () => focusDialogStart(dlg));
      sheet.addEventListener(
        "cancel",
        (event) => closeInnerOverlayOnCancel(sheet, event),
        { signal }
      );
      sheet.addEventListener(
        "keydown",
        (event) => {
          if (event.key === "Escape" && sheet.hasAttribute("open")) {
            if (event.defaultPrevented || hasOpenInnerOverlay(sheet)) return;
            event.preventDefault();
            closeSheet("escape");
          }
        },
        { signal }
      );
      sheet.addEventListener(
        "close",
        () => {
          // Closed in the middle of a drag: it opens again at its place.
          drag?.reset();
          // Opened again before this event arrived.
          if (dlg.open) return;
          sheet.classList.remove("sm-sheet--open");
          returnFocusOf(this);
        },
        { signal }
      );
      // `close()` sends its event later; the sheet may be gone from the host then.
      this._settle = () => {
        if (dlg.open) return;
        sheet.classList.remove("sm-sheet--open");
        returnFocusOf(this);
      };
    }
  }

  _replaced() {
    this._settle?.();
    this._settle = null;
  }

  contentChanged() {
    restoreOverlayFocus(this, ".sm-sheet");
  }
}

/**
 * `<surface-carousel>`: Roving tabindex across slides, RTL arrows, scroll-snap nav.
 */
export class SurfaceCarouselElement extends SurfaceElement {
  static parts = [
    ".sm-carousel",
    ".sm-carousel__track",
    "[data-sm-carousel-prev]",
    "[data-sm-carousel-next]",
  ];

  mount(signal) {
    this._follow = null;
    const root = this.querySelector(".sm-carousel");
    const track = this.querySelector(".sm-carousel__track");
    if (!root || !track) return;

    const prevBtn = /** @type {HTMLButtonElement | null} */ (
      root.querySelector("[data-sm-carousel-prev]")
    );
    const nextBtn = /** @type {HTMLButtonElement | null} */ (
      root.querySelector("[data-sm-carousel-next]")
    );
    const slides = () =>
      /** @type {HTMLElement[]} */ (
        Array.from(track.querySelectorAll(".sm-carousel__item"))
      );
    // The track may stay when a button is replaced.
    let activeIdx = Math.max(0, slides().findIndex((el) => ownTabIndex(el) === "0"));

    const syncButtons = () => {
      const items = slides();
      if (prevBtn) prevBtn.disabled = activeIdx <= 0;
      if (nextBtn) nextBtn.disabled = activeIdx >= items.length - 1;
    };

    const goTo = (idx, shouldFocus) => {
      const items = slides();
      if (items.length === 0) return;
      activeIdx = Math.max(0, Math.min(items.length - 1, idx));
      applyRovingTabindex(items, activeIdx, shouldFocus);
      const target = items[activeIdx];
      if (typeof target.scrollIntoView === "function") {
        target.scrollIntoView({
          behavior: prefersReducedMotion() ? "auto" : "smooth",
          inline: "start",
          block: "nearest",
        });
      }
      syncButtons();
    };

    if (prevBtn) {
      prevBtn.addEventListener("click", () => goTo(activeIdx - 1, false), { signal });
    }
    if (nextBtn) {
      nextBtn.addEventListener("click", () => goTo(activeIdx + 1, false), { signal });
    }

    // A manual scroll or swipe moves the active slide too, so the buttons
    // step from where the user is, not from a stale index.
    /** @type {ReturnType<typeof setTimeout> | null} */
    let scrollTimer = null;
    const syncFromScroll = () => {
      scrollTimer = null;
      const items = slides();
      if (items.length === 0) return;
      const rtl = isRtl(track);
      const trackRect = track.getBoundingClientRect();
      let nearest = activeIdx;
      let best = Number.POSITIVE_INFINITY;
      for (let i = 0; i < items.length; i += 1) {
        const rect = items[i].getBoundingClientRect();
        const distance = rtl
          ? Math.abs(trackRect.right - rect.right)
          : Math.abs(rect.left - trackRect.left);
        if (distance < best) {
          best = distance;
          nearest = i;
        }
      }
      if (nearest !== activeIdx) {
        activeIdx = nearest;
        applyRovingTabindex(items, activeIdx, false);
        syncButtons();
      }
    };
    track.addEventListener(
      "scroll",
      () => {
        if (scrollTimer !== null) clearTimeout(scrollTimer);
        scrollTimer = setTimeout(syncFromScroll, 120);
      },
      { signal, passive: true }
    );
    signal.addEventListener("abort", () => {
      if (scrollTimer !== null) clearTimeout(scrollTimer);
    });

    track.addEventListener(
      "keydown",
      (event) => {
        const items = slides();
        if (items.length === 0) return;
        const rtl = isRtl(track);
        if (event.key === "ArrowRight") {
          event.preventDefault();
          goTo(rtl ? activeIdx - 1 : activeIdx + 1, true);
        } else if (event.key === "ArrowLeft") {
          event.preventDefault();
          goTo(rtl ? activeIdx + 1 : activeIdx - 1, true);
        } else if (event.key === "Home") {
          event.preventDefault();
          goTo(0, true);
        } else if (event.key === "End") {
          event.preventDefault();
          goTo(items.length - 1, true);
        } else if (event.key === "PageDown") {
          event.preventDefault();
          goTo(activeIdx + 2, true);
        } else if (event.key === "PageUp") {
          event.preventDefault();
          goTo(activeIdx - 2, true);
        }
      },
      { signal }
    );

    let known = slides();
    this._follow = () => {
      const items = slides();
      if (items.length === known.length && items.every((el, i) => el === known[i])) return;
      const fresh = !items.some((el) => known.includes(el));
      known = items;
      const marked = items.findIndex((el) => ownTabIndex(el) === "0");
      activeIdx = marked >= 0 ? marked : Math.max(0, Math.min(items.length - 1, activeIdx));
      if (items.length) applyRovingTabindex(items, activeIdx, false);
      syncButtons();
      // All slides are new and the track still stands where the old ones were.
      // Slides that were added leave the position of the user.
      if (!fresh || !items.length) return;
      const current = items[activeIdx];
      // The track only: `scrollIntoView` would move the page too.
      const toMarked = () => {
        if (signal.aborted || !current.isConnected) return;
        if (scrollTimer !== null) clearTimeout(scrollTimer);
        scrollTimer = null;
        const to = current.getBoundingClientRect();
        const from = track.getBoundingClientRect();
        const by = isRtl(track) ? to.right - from.right : to.left - from.left;
        track.scrollTo({ left: track.scrollLeft + by, behavior: "instant" });
      };
      toMarked();
      // A smooth scroll that still ran can move the track once more.
      requestAnimationFrame(() => requestAnimationFrame(toMarked));
    };

    syncButtons();
  }

  contentChanged() {
    this._follow?.();
  }
}

/**
 * `<surface-list>`: Roving tabindex, selection toggle, and disclosure expansion.
 */
export class SurfaceListElement extends SurfaceElement {
  static parts = [".sm-list"];

  mount(signal) {
    const ul = this.querySelector(".sm-list");
    if (!ul) return;

    const selection = this.getAttribute("data-sm-selection") || "none";
    // A row is its action, else the option itself.
    const ROW_SELECTOR = ".sm-list__item[tabindex], .sm-list__action";
    const allRows = () =>
      /** @type {HTMLElement[]} */ (Array.from(ul.querySelectorAll(ROW_SELECTOR)));
    const focusableRows = () => allRows().filter((el) => canTakeStop(el, ul));
    // A list inside a row of another list shares the stop of that list.
    if (!this.parentElement?.closest(".sm-list")) {
      keepOneTabStop(ul, allRows, signal, (usable) =>
        usable.find((el) =>
          el.closest(".sm-list__item")?.matches('.sm-list__item--selected, [aria-selected="true"]')
        )
      );
    }

    const toggleSelect = (li) => {
      if (selection === "none" || li.classList.contains("sm-list__item--disabled")) {
        return;
      }
      if (selection === "single") {
        for (const item of ul.querySelectorAll(".sm-list__item")) {
          const sel = item === li;
          item.classList.toggle("sm-list__item--selected", sel);
          item.setAttribute("aria-selected", sel ? "true" : "false");
        }
      } else {
        const next = li.getAttribute("aria-selected") !== "true";
        li.classList.toggle("sm-list__item--selected", next);
        li.setAttribute("aria-selected", next ? "true" : "false");
      }
      ul.dispatchEvent(new Event("change", { bubbles: true }));
    };

    ul.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const li = target.closest(".sm-list__item");
        if (li && ul.contains(li)) {
          // A click on an inner action control (button, link, checkbox,
          // disclosure) runs that control only, not the row selection.
          const interactive = target.closest(INTERACTIVE_SELECTOR);
          if (interactive && interactive !== li && li.contains(interactive)) {
            return;
          }
          toggleSelect(li);
        }
      },
      { signal }
    );

    ul.addEventListener(
      "keydown",
      (event) => {
        const rows = focusableRows();
        if (rows.length === 0) return;
        const current = /** @type {HTMLElement | null} */ (
          event.target instanceof Element
            ? event.target.closest(ROW_SELECTOR)
            : null
        );
        if (!current) return;
        const idx = rows.indexOf(current);
        if (idx < 0) return;

        if (event.key === "ArrowDown") {
          event.preventDefault();
          applyRovingTabindex(rows, Math.min(rows.length - 1, idx + 1), true);
        } else if (event.key === "ArrowUp") {
          event.preventDefault();
          applyRovingTabindex(rows, Math.max(0, idx - 1), true);
        } else if (event.key === "Home") {
          event.preventDefault();
          applyRovingTabindex(rows, 0, true);
        } else if (event.key === "End") {
          event.preventDefault();
          applyRovingTabindex(rows, rows.length - 1, true);
        } else if (
          (event.key === "Enter" || event.key === " ") &&
          selection !== "none" &&
          current.classList.contains("sm-list__item")
        ) {
          event.preventDefault();
          toggleSelect(current);
        } else if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
          const li = current.closest(".sm-list__item");
          const details = li ? li.querySelector("details.sm-list__disclosure") : null;
          if (details instanceof HTMLDetailsElement) {
            event.preventDefault();
            details.open = event.key === (isRtl(current) ? "ArrowLeft" : "ArrowRight");
          }
        }
      },
      { signal }
    );
  }
}

/**
 * `<surface-tooltip>`: Hover delay (500ms, hover: hover), immediate focus-visible,
 * hoverable Rich tooltip, viewport flip, and isolated Escape dismissal.
 */
export class SurfaceTooltipElement extends SurfaceElement {
  static parts = [
    ".sm-tooltip",
    "[data-sm-tooltip-trigger]",
    `[data-sm-tooltip-trigger] :is(${TOOLTIP_CONTROL})`,
    '[role="tooltip"]',
  ];

  constructor() {
    super();
    /** @type {ReturnType<typeof setTimeout> | null} */
    this._showTimer = null;
    /** @type {ReturnType<typeof setTimeout> | null} */
    this._hideTimer = null;
    /** The popup that this element opened. @type {HTMLElement | null} */
    this._shown = null;
  }

  mount(signal, again) {
    const root = this.querySelector(".sm-tooltip");
    const trigger = this.querySelector("[data-sm-tooltip-trigger]");
    const popup = /** @type {HTMLElement | null} */ (
      this.querySelector('[role="tooltip"]')
    );
    if (!root || !trigger || !popup) return;

    const isRich = root.classList.contains("sm-tooltip--rich");

    // Link aria-describedby directly onto inner focusable control when present.
    const innerControl = trigger.querySelector(TOOLTIP_CONTROL);
    if (innerControl && popup.id) {
      const existing = innerControl.getAttribute("aria-describedby") || "";
      if (!existing.split(/\s+/).includes(popup.id)) {
        innerControl.setAttribute(
          "aria-describedby",
          existing ? `${existing} ${popup.id}` : popup.id
        );
      }
    }

    const clearTimers = () => {
      if (this._showTimer !== null) {
        clearTimeout(this._showTimer);
        this._showTimer = null;
      }
      if (this._hideTimer !== null) {
        clearTimeout(this._hideTimer);
        this._hideTimer = null;
      }
    };

    // A style sheet only for a popup that has to move.
    /** @type {((left: number | null, more?: string) => void) | null} */
    let shift = null;

    /** Screen px for each CSS px here, under zoom or a transform. */
    const scaleOf = () => {
      const width = parseFloat(getComputedStyle(root).width);
      return width ? root.getBoundingClientRect().width / width : 1;
    };

    // A `top` or `bottom` popup stays 8 px inside the window, and inside the
    // box that would cut it off. The centre of the box does not change under
    // the enter animation, which scales it.
    const keepInside = () => {
      const style = getComputedStyle(popup);
      const width = parseFloat(style.width);
      const scale = scaleOf();
      // No box yet, for example in a closed dialog.
      if (!width || !scale) return;
      let min = VIEWPORT_SAFE_INSET;
      let max = document.documentElement.clientWidth - VIEWPORT_SAFE_INSET;
      const box = tooltipClipBox(root);
      if (box) {
        // Scaled too while a dialog opens, like the rects.
        const left = box.getBoundingClientRect().left + box.clientLeft * scale;
        min = Math.max(min, left);
        max = Math.min(max, left + box.clientWidth * scale);
        // A box outside the window has no room to give.
        if (max <= min) return;
      }
      const rect = popup.getBoundingClientRect();
      const from = rect.left + rect.width / 2 - (width * scale) / 2;
      // A popup wider than the room wraps. A rich one has a minimum width; if
      // that is still too wide, the start of the text stays inside.
      const room = Math.min(width * scale, max - min);
      const used = Math.max(room, (parseFloat(style.minWidth) || 0) * scale);
      const to = isRtl(root)
        ? Math.min(max - used, Math.max(from, min))
        : Math.max(min, Math.min(from, max - used));
      if (Math.abs(to - from) < 0.5 && used > width * scale - 0.5) return;
      shift ||= createPopupShift(popup, root, signal);
      // `translate` would leave the box before the move outside the window.
      const left = parseFloat(style.left) - width / 2 + (to - from) / scale;
      shift(left, `;translate:none;inline-size:${room / scale}px`);
    };

    const flipPlacement = () => {
      if (typeof window === "undefined") return;
      shift?.(null);
      const preferred = preferredPlacement(root, "top");
      writePlacement(root, preferred);
      const trigRect = trigger.getBoundingClientRect();
      const vw = window.innerWidth || 0;
      const vh = window.innerHeight || 0;
      if (vw === 0 || vh === 0) return;

      let next = preferred;
      // `start` and `end` are logical: in RTL, start is the right side.
      const rtl = isRtl(root);
      const box = tooltipClipBox(root)?.getBoundingClientRect();
      const boxLeft = box ? Math.max(0, box.left) : 0;
      const boxRight = box ? Math.min(vw, box.right) : vw;
      const spaceStart = rtl ? boxRight - trigRect.right : trigRect.left - boxLeft;
      const spaceEnd = rtl ? trigRect.left - boxLeft : boxRight - trigRect.right;
      const minTop = box ? Math.max(box.top, VIEWPORT_SAFE_INSET) : VIEWPORT_SAFE_INSET;
      const maxBottom = box
        ? Math.min(box.bottom, vh - VIEWPORT_SAFE_INSET)
        : vh - VIEWPORT_SAFE_INSET;
      // `start` and `end` flip to the other side; with no room there, the
      // popup goes above, else below. The width without the enter animation.
      if (next === "start" || next === "end") {
        const need = popup.offsetWidth * scaleOf() + VIEWPORT_SAFE_INSET;
        const other = next === "start" ? "end" : "start";
        const space = { start: spaceStart, end: spaceEnd };
        if (space[next] < need) {
          if (space[other] >= need) next = other;
          else next = trigRect.top - popup.offsetHeight < minTop ? "bottom" : "top";
        }
        writePlacement(root, next);
        if (next === "start" || next === "end") return;
      }
      keepInside();
      // Without the enter animation, which starts at 0.8 of the size.
      const height = popup.offsetHeight * scaleOf();
      const side = next;
      if (next === "top" && trigRect.top - height < minTop) {
        next = "bottom";
      } else if (next === "bottom" && trigRect.bottom + height > maxBottom) {
        next = "top";
      }
      writePlacement(root, next);
      if (next !== side) {
        // A popup on the other side can have given its box a scroll bar, which
        // moved the trigger.
        shift?.(null);
        keepInside();
      }
    };

    const show = () => {
      clearTimers();
      popup.hidden = false;
      this._shown = popup;
      root.classList.add("sm-tooltip--open");
      flipPlacement();
    };

    const hide = () => {
      clearTimers();
      popup.hidden = true;
      root.classList.remove("sm-tooltip--open");
    };

    const scheduleShow = () => {
      if (!supportsHover()) return;
      clearTimers();
      this._showTimer = setTimeout(show, 500);
    };

    const scheduleHide = () => {
      clearTimers();
      this._hideTimer = setTimeout(hide, isRich ? 150 : 50);
    };

    const place = () => {
      // A frame asked for before the element left the document does nothing.
      if (!signal.aborted && !popup.hidden) flipPlacement();
    };
    // After the layout settled: a dialog around the tooltip measures itself
    // first.
    const placeLater = () => requestAnimationFrame(() => requestAnimationFrame(place));
    window.addEventListener("resize", placeLater, { signal });
    // The enter animation of a dialog or sheet around the tooltip has ended.
    document.addEventListener(
      "animationend",
      (event) => {
        if (event.target instanceof Node && event.target.contains(root)) place();
      },
      { signal }
    );
    if (again) {
      // It was open for a trigger that is gone, or the new popup is closed.
      const inUse = [trigger, popup].some(
        (el) => el.matches(":hover") || el.contains(activeIn(this))
      );
      if (popup === this._shown && !inUse) popup.hidden = true;
      root.classList.toggle("sm-tooltip--open", !popup.hidden);
      // It waited for a pointer that may still be there.
      if (this._waited && popup.hidden) {
        this._showTimer = setTimeout(() => {
          if (trigger.matches(":hover")) show();
        }, 500);
      }
    }
    // A popup that the server rendered open: at the upgrade, and when it gets a
    // box or another size.
    place();
    if (typeof ResizeObserver === "function") {
      // In the next frame: `place` may change the size of the observed box.
      const observer = new ResizeObserver(() => requestAnimationFrame(place));
      observer.observe(popup);
      signal.addEventListener("abort", () => observer.disconnect(), { once: true });
    }

    trigger.addEventListener("pointerenter", scheduleShow, { signal });
    trigger.addEventListener("pointerleave", scheduleHide, { signal });
    // Show on keyboard focus only. A mouse or touch press also focuses the
    // control, and must not open the tooltip.
    trigger.addEventListener(
      "focusin",
      (event) => {
        if (isFocusVisible(event.target)) show();
      },
      { signal }
    );
    trigger.addEventListener("focusout", scheduleHide, { signal });

    if (isRich) {
      popup.addEventListener("pointerenter", clearTimers, { signal });
      popup.addEventListener("pointerleave", scheduleHide, { signal });
      popup.addEventListener("focusin", clearTimers, { signal });
      popup.addEventListener("focusout", scheduleHide, { signal });
    }

    // Capture phase: a visible tooltip takes the first Escape, before an
    // outer dialog, sheet or drawer sees it (WCAG 1.4.13 dismissable).
    document.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape" && !popup.hidden && !event.defaultPrevented) {
          event.preventDefault();
          event.stopPropagation();
          hide();
        }
      },
      { signal, capture: true }
    );
  }

  unmount() {
    this._waited = this._showTimer !== null;
    if (this._showTimer !== null) clearTimeout(this._showTimer);
    if (this._hideTimer !== null) clearTimeout(this._hideTimer);
    this._showTimer = null;
    this._hideTimer = null;
  }
}

/**
 * `<surface-toolbar>`: WAI-ARIA Toolbar roving tabindex navigation.
 */
export class SurfaceToolbarElement extends SurfaceElement {
  static parts = ['[role="toolbar"]'];

  mount(signal) {
    const bar = this.querySelector('[role="toolbar"]');
    if (!bar) return;

    const isVertical = bar.getAttribute("aria-orientation") === "vertical";
    const CONTROL_SELECTOR = "button, a[href], input, select, textarea";
    // A nested composite (segmented button, button group, radio group, tab
    // list) keeps its own arrow keys and counts as one toolbar stop.
    const COMPOSITE_SELECTOR =
      '.sm-segmented, .sm-button-group, [role="radiogroup"], [role="tablist"], [role="listbox"]';
    const isHidden = (el) =>
      (el instanceof HTMLInputElement && el.type === "hidden") ||
      el.closest("[hidden]") !== null;
    const compositeOf = (el) => {
      const composite = el.parentElement ? el.parentElement.closest(COMPOSITE_SELECTOR) : null;
      return composite && bar.contains(composite) && composite !== bar ? composite : null;
    };
    /** @type {WeakMap<Element, HTMLElement>} */
    const lastCompositeStop = new WeakMap();
    const allControls = () =>
      /** @type {HTMLElement[]} */ (
        Array.from(bar.querySelectorAll(CONTROL_SELECTOR)).filter(
          (el) =>
            !el.closest('[role="menu"]') &&
            !(el instanceof HTMLInputElement && el.type === "hidden")
        )
      );
    const controls = () => {
      /** @type {HTMLElement[]} */
      const stops = [];
      /** @type {Set<Element>} */
      const seen = new Set();
      const all = allControls().filter((el) => !isDisabledEl(el) && !isHidden(el));
      for (const el of all) {
        const composite = compositeOf(el);
        if (!composite) {
          stops.push(el);
          continue;
        }
        if (seen.has(composite)) continue;
        seen.add(composite);
        const members = all.filter((m) => compositeOf(m) === composite);
        const saved = lastCompositeStop.get(composite);
        const stop =
          members.find((m) => m.getAttribute("tabindex") === "0") ||
          (saved && members.includes(saved) ? saved : null) ||
          members.find(
            (m) =>
              m.getAttribute("aria-checked") === "true" ||
              m.getAttribute("aria-pressed") === "true" ||
              m.getAttribute("aria-selected") === "true"
          ) ||
          members[0];
        lastCompositeStop.set(composite, stop);
        stops.push(stop);
      }
      return stops;
    };

    // Every control, so that the items of a nested group get no stop of their own.
    keepOneTabStop(bar, allControls, signal, () => controls()[0]);

    bar.addEventListener(
      "focusin",
      (event) => {
        const target = event.target instanceof Element ? event.target : null;
        const current = /** @type {HTMLElement | null} */ (
          target ? target.closest(CONTROL_SELECTOR) : null
        );
        if (!current) return;
        const composite = compositeOf(current);
        if (composite) {
          lastCompositeStop.set(composite, current);
        }
      },
      { signal }
    );

    bar.addEventListener(
      "keydown",
      (event) => {
        // A nested control already handled the key.
        if (event.defaultPrevented) return;
        if (event.target instanceof Element && event.target.closest('[role="menu"]')) {
          return;
        }
        const target = event.target instanceof Element ? event.target : null;
        const current = /** @type {HTMLElement | null} */ (
          target ? target.closest(CONTROL_SELECTOR) : null
        );
        if (!current) return;
        // Text entry keeps its caret keys.
        if (isTextEntry(current)) return;
        const items = controls();
        if (items.length === 0) return;
        const composite = compositeOf(current);
        const idx = composite
          ? items.findIndex((el) => compositeOf(el) === composite)
          : items.indexOf(current);
        if (idx < 0) return;

        const rtl = isRtl(bar);
        let next = -1;
        if (isVertical) {
          if (event.key === "ArrowDown") next = (idx + 1) % items.length;
          else if (event.key === "ArrowUp") next = (idx - 1 + items.length) % items.length;
        } else {
          if (event.key === "ArrowRight") {
            next = rtl
              ? (idx - 1 + items.length) % items.length
              : (idx + 1) % items.length;
          } else if (event.key === "ArrowLeft") {
            next = rtl
              ? (idx + 1) % items.length
              : (idx - 1 + items.length) % items.length;
          }
        }
        if (event.key === "Home") next = 0;
        else if (event.key === "End") next = items.length - 1;

        if (next >= 0) {
          event.preventDefault();
          applyRovingTabindex(items, next, true);
        }
      },
      { signal }
    );
  }
}

/**
 * `<surface-date-picker>`: 2D calendar grid keyboard navigation (±1d, ±7d,
 * Home/End, PageUp/PageDown month/year), a mark for the browser's today, a
 * year grid behind the month title, single & range selection, docked
 * viewport flip, modal focus trap, Escape isolation & focus restoration.
 */
export class SurfaceDatePickerElement extends SurfaceElement {
  mount(signal) {
    const root = this.querySelector(".sm-date-picker");
    const toggle = /** @type {HTMLElement | null} */ (
      this.querySelector("[data-sm-date-toggle]")
    );
    const panel = /** @type {HTMLElement | null} */ (
      this.querySelector(".sm-date-picker__panel, .sm-date-picker__dialog")
    );
    // The days come before the years in the panel.
    const grid = panel?.querySelector('[role="grid"]');
    const input = this.querySelector("[data-sm-date-input], [data-sm-date-start]");
    const monthLabel = panel?.querySelector(".sm-date-picker__month-label");
    const titleButton = /** @type {HTMLButtonElement | null} */ (
      panel?.querySelector("[data-sm-date-years]") ?? null
    );
    const navGroup = /** @type {HTMLElement | null} */ (
      panel?.querySelector(".sm-date-picker__nav-group") ?? null
    );
    // The parts of `confirm`.
    const confirmButton = /** @type {HTMLButtonElement | null} */ (
      panel?.querySelector("[data-sm-date-confirm]") ?? null
    );
    const fieldsBox = /** @type {HTMLElement | null} */ (
      panel?.querySelector(".sm-date-picker__fields") ?? null
    );
    this._endInput = this.querySelector("[data-sm-date-end]");

    // A server may render new content into the same element.
    if (typeof MutationObserver === "function") {
      const replaced = new MutationObserver(() => {
        const moved = [
          [".sm-date-picker", root],
          ["[data-sm-date-toggle]", toggle],
          [".sm-date-picker__panel, .sm-date-picker__dialog", panel],
          ["[data-sm-date-input], [data-sm-date-start]", input],
          [".sm-date-picker__panel [role='grid'], .sm-date-picker__dialog [role='grid']", grid],
          [".sm-date-picker__month-label", monthLabel],
          ["[data-sm-date-confirm]", confirmButton],
          [".sm-date-picker__fields", fieldsBox],
          // With `confirm` the draft is compared with both inputs.
          ...(confirmButton ? [["[data-sm-date-end]", this._endInput]] : []),
        ].some(([selector, node]) => this.querySelector(selector) !== (node ?? null));
        // This mounts again: all that `mount` holds is lost. The draft of
        // `confirm` lives on the element, in `_draft`.
        if (moved) this.connectedCallback();
      });
      replaced.observe(this, { childList: true, subtree: true });
      signal.addEventListener("abort", () => replaced.disconnect(), { once: true });
    }
    if (!root || !toggle || !panel) return;

    const mode = this.getAttribute("data-sm-picker-mode") || "docked";
    const isModal = panel.tagName === "DIALOG";
    const singleInput = /** @type {HTMLInputElement | null} */ (
      this.querySelector("[data-sm-date-input]")
    );
    const startInput = /** @type {HTMLInputElement | null} */ (
      this.querySelector("[data-sm-date-start]")
    );
    const endInput = /** @type {HTMLInputElement | null} */ (
      this.querySelector("[data-sm-date-end]")
    );
    const firstDay = Number.parseInt(this.getAttribute("data-sm-first-day") || "0", 10) || 0;

    const MONTH_NAMES = [
      "January", "February", "March", "April", "May", "June",
      "July", "August", "September", "October", "November", "December",
    ];
    const WEEKDAY_NAMES = [
      "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
    ];
    // With an explicit `lang` on the picker or an ancestor, month titles and
    // day names follow that locale. Without one they stay English, the same
    // as the server-rendered grid.
    const langHost = this.closest("[lang]");
    const locale = langHost ? langHost.getAttribute("lang") || "" : "";
    const makeFormat = (options) => {
      if (!locale || typeof Intl === "undefined") return null;
      try {
        return new Intl.DateTimeFormat(locale, { ...options, timeZone: "UTC" });
      } catch (_error) {
        return null;
      }
    };
    const titleFormat = makeFormat({ month: "long", year: "numeric" });
    const dayFormat = makeFormat({
      weekday: "long",
      month: "long",
      day: "numeric",
      year: "numeric",
    });
    const monthTitle = (y, m) =>
      titleFormat
        ? titleFormat.format(new Date(Date.UTC(y, m - 1, 1)))
        : `${MONTH_NAMES[m - 1]} ${y}`;
    const dayName = (y, m, d) => {
      const date = new Date(Date.UTC(y, m - 1, d));
      return dayFormat
        ? dayFormat.format(date)
        : `${WEEKDAY_NAMES[date.getUTCDay()]}, ${MONTH_NAMES[m - 1]} ${d}, ${y}`;
    };

    // The shown month is on the label, so a server may change it in place.
    let viewYear = 2026;
    let viewMonth = 12;
    const readView = () => {
      viewYear = Number.parseInt(monthLabel?.getAttribute("data-sm-year") || String(viewYear), 10);
      viewMonth = Number.parseInt(monthLabel?.getAttribute("data-sm-month") || String(viewMonth), 10);
    };
    readView();
    let awaitingEnd = false;

    // With `confirm`, a day press and the fields change a draft on the
    // element; only OK writes the inputs.
    const inputs = /** @type {HTMLInputElement[]} */ (
      (mode === "range" ? [startInput, endInput] : [singleInput]).filter(Boolean)
    );
    const confirms = Boolean(confirmButton) && inputs.length > 0;
    if (!confirms) this._draft = null;
    const committed = () => inputs.map((field) => field.value);
    const draft = () => (confirms ? this._draft : null);

    const isOpen = () => (isModal ? panel.hasAttribute("open") : !panel.hidden);

    const enabledDays = () =>
      /** @type {HTMLButtonElement[]} */ (
        Array.from(panel.querySelectorAll(".sm-date-picker__day:not(:disabled)"))
      );

    const formatIso = (y, m, d) =>
      `${String(y).padStart(4, "0")}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;

    /** The one place that reads the clock: the date of the browser. */
    const todayIso = () => {
      const now = new Date();
      return formatIso(now.getFullYear(), now.getMonth() + 1, now.getDate());
    };
    const markToday = () => {
      const iso = todayIso();
      for (const day of panel.querySelectorAll(".sm-date-picker__day")) {
        const on = day.getAttribute("data-sm-date") === iso;
        day.classList.toggle("sm-date-picker__day--today", on);
        if (on) day.setAttribute("aria-current", "date");
        else day.removeAttribute("aria-current");
      }
    };
    /** The Tab stop: the selected day, else today, else the first enabled day. */
    const setStop = () => {
      const days = enabledDays();
      const stop =
        days.find((day) => day.classList.contains("sm-date-picker__day--selected")) ||
        days.find((day) => day.getAttribute("aria-current") === "date") ||
        days[0];
      for (const day of days) day.setAttribute("tabindex", day === stop ? "0" : "-1");
    };
    /** No value and no `display_month`: the picker shows the month of today. */
    const followsToday = () =>
      Boolean(monthLabel?.hasAttribute("data-sm-follows-today")) &&
      !(singleInput || startInput)?.value &&
      !endInput?.value;
    /** The user chose a month: it stays. */
    const keepMonth = () => monthLabel?.removeAttribute("data-sm-follows-today");

    const rebuildMonth = (focusDayNumber) => {
      if (!grid) return;
      const tbody = grid.querySelector("tbody");
      if (!tbody) return;

      const title = monthTitle(viewYear, viewMonth);
      if (monthLabel) {
        monthLabel.textContent = title;
        monthLabel.setAttribute("data-sm-year", String(viewYear));
        monthLabel.setAttribute("data-sm-month", String(viewMonth));
      }
      grid.setAttribute("aria-label", title);

      while (tbody.firstChild) {
        tbody.removeChild(tbody.firstChild);
      }

      const daysInMonth = new Date(Date.UTC(viewYear, viewMonth, 0)).getUTCDate();
      const firstWd = new Date(Date.UTC(viewYear, viewMonth - 1, 1)).getUTCDay();
      const blanks = (firstWd + 7 - firstDay) % 7;
      const minVal = (singleInput || startInput)?.min || "";
      const maxVal = (singleInput || endInput)?.max || "";
      const [selStart, selEnd = ""] = draft()?.values ?? [
        mode === "range" ? startInput?.value || "" : singleInput?.value || "",
        mode === "range" ? endInput?.value || "" : "",
      ];
      const shown = draft();
      if (shown) shown.view = [viewYear, viewMonth];

      const rows = Math.ceil((blanks + daysInMonth) / 7);
      let d = 1;
      const isOut = (day) => {
        const iso = formatIso(viewYear, viewMonth, day);
        return Boolean((minVal && iso < minVal) || (maxVal && iso > maxVal));
      };
      // The tab stop must be an enabled day, the same fallback as SSR: the
      // requested day, else the nearest enabled day, else none.
      let targetDay = Math.max(1, Math.min(daysInMonth, focusDayNumber || 1));
      if (isOut(targetDay)) {
        let best = 0;
        for (let day = 1; day <= daysInMonth; day += 1) {
          if (!isOut(day) && (best === 0 || Math.abs(day - targetDay) < Math.abs(best - targetDay))) {
            best = day;
          }
        }
        targetDay = best;
      }

      for (let r = 0; r < rows; r += 1) {
        const tr = document.createElement("tr");
        for (let c = 0; c < 7; c += 1) {
          const td = document.createElement("td");
          const cellIdx = r * 7 + c;
          if (cellIdx < blanks || d > daysInMonth) {
            td.className = "sm-date-picker__cell sm-date-picker__cell--empty";
          } else {
            td.className = "sm-date-picker__cell";
            td.setAttribute("role", "gridcell");
            const iso = formatIso(viewYear, viewMonth, d);
            const btn = document.createElement("button");
            btn.type = "button";
            btn.className = "sm-date-picker__day";
            btn.setAttribute("data-sm-date", iso);
            btn.setAttribute("aria-label", dayName(viewYear, viewMonth, d));
            btn.textContent = String(d);

            const isSel = iso === selStart || (selEnd && iso === selEnd);
            const inRange = selStart && selEnd && iso > selStart && iso < selEnd;
            if (isSel) btn.classList.add("sm-date-picker__day--selected");
            else if (inRange) btn.classList.add("sm-date-picker__day--in-range");
            td.setAttribute("aria-selected", isSel ? "true" : "false");

            if (isOut(d)) btn.disabled = true;
            btn.setAttribute("tabindex", d === targetDay ? "0" : "-1");

            td.appendChild(btn);
            d += 1;
          }
          tr.appendChild(td);
        }
        tbody.appendChild(tr);
      }
      markToday();

      if (typeof focusDayNumber !== "number") {
        setStop();
      } else {
        const focusBtn = tbody.querySelector('.sm-date-picker__day[tabindex="0"]:not(:disabled)');
        if (focusBtn instanceof HTMLElement) {
          focusBtn.focus();
        } else {
          // Every day of this month is out of range. Keep focus inside the
          // panel (on a month button) so Escape and Tab still work.
          const nav = panel.querySelector(
            "[data-sm-date-prev]:not(:disabled), [data-sm-date-next]:not(:disabled)"
          );
          if (nav instanceof HTMLElement) nav.focus();
        }
      }
    };

    const shiftMonth = (deltaMonths, focusDay) => {
      readView();
      keepMonth();
      const total = viewYear * 12 + (viewMonth - 1) + deltaMonths;
      viewYear = Math.floor(total / 12);
      viewMonth = ((total % 12) + 12) % 12 + 1;
      rebuildMonth(focusDay);
    };

    const yearsBox = () => panel.querySelector(".sm-date-picker__years");
    const closeYears = () => {
      const box = yearsBox();
      if (!box && titleButton?.getAttribute("aria-expanded") !== "true") return;
      box?.remove();
      titleButton?.setAttribute("aria-expanded", "false");
      if (navGroup) navGroup.hidden = false;
    };
    /** The first and last month that `min` and `max` allow, as `[year, month]`. */
    const bounds = () =>
      [(singleInput || startInput)?.min, (singleInput || endInput)?.max].map((iso) =>
        iso ? [Number.parseInt(iso, 10), Number.parseInt(iso.slice(-5, -3), 10)] : null
      );
    /** Focus a year and scroll the years only, not the dialog or the page. */
    const focusYear = (button, centered) => {
      const box = yearsBox();
      if (!box) return;
      for (const year of box.querySelectorAll(".sm-date-picker__year")) {
        year.setAttribute("tabindex", year === button ? "0" : "-1");
      }
      button.focus({ preventScroll: true });
      const outer = box.getBoundingClientRect();
      const inner = button.getBoundingClientRect();
      // Room for the focus ring.
      const ring = 6;
      if (centered) {
        box.scrollTop += inner.top - outer.top - (outer.height - inner.height) / 2;
      } else if (inner.top - ring < outer.top) {
        box.scrollTop -= outer.top - inner.top + ring;
      } else if (inner.bottom + ring > outer.bottom) {
        box.scrollTop += inner.bottom + ring - outer.bottom;
      }
    };
    const openYears = () => {
      if (!grid?.parentElement || !titleButton) return;
      readView();
      const [min, max] = bounds();
      // The years of `min` to `max`, else 1900 to 2100, and at least up to
      // the bound that is given.
      let first = min ? min[0] : 1900;
      let last = max ? max[0] : 2100;
      if (!max && first > last) last = first + 100;
      if (!min && last < first) first = last - 100;
      const current = Math.min(last, Math.max(first, viewYear));

      const box = document.createElement("div");
      box.className = "sm-date-picker__years";
      const table = document.createElement("table");
      table.className = "sm-date-picker__year-grid";
      table.setAttribute("role", "grid");
      // The grid is named "year", in the language of the picker: the browser
      // has the word. Without it, the month title names the grid.
      let name = "";
      try {
        name = new Intl.DisplayNames(locale || "en", { type: "dateTimeField" }).of("year") || "";
      } catch (_error) {
        // An old browser, or a `lang` that is no locale.
      }
      if (name) {
        table.setAttribute("aria-label", name);
      } else {
        titleButton.id ||= `${panel.id}-title`;
        table.setAttribute("aria-labelledby", titleButton.id);
      }
      const body = document.createElement("tbody");
      let row = null;
      let target = null;
      for (let year = first; year <= last; year += 1) {
        if ((year - first) % 3 === 0) row = body.appendChild(document.createElement("tr"));
        const cell = row.appendChild(document.createElement("td"));
        cell.setAttribute("role", "gridcell");
        cell.setAttribute("aria-selected", year === viewYear ? "true" : "false");
        const button = cell.appendChild(document.createElement("button"));
        button.type = "button";
        button.className = "sm-date-picker__year";
        if (year === viewYear) button.classList.add("sm-date-picker__year--selected");
        button.textContent = String(year);
        button.setAttribute("tabindex", "-1");
        if (year === current) target = button;
      }
      table.appendChild(body);
      box.appendChild(table);
      grid.parentElement.appendChild(box);
      titleButton.setAttribute("aria-expanded", "true");
      if (navGroup) navGroup.hidden = true;
      if (target) focusYear(target, true);
    };
    /** Show the same month of `year`, inside `min` and `max`. */
    const pickYear = (year) => {
      const stop = panel.querySelector('.sm-date-picker__day[tabindex="0"]');
      const day = Number.parseInt(stop?.getAttribute("data-sm-date")?.slice(-2) || "1", 10);
      readView();
      const [min, max] = bounds();
      let month = viewMonth;
      if (min && year === min[0] && month < min[1]) month = min[1];
      if (max && year === max[0] && month > max[1]) month = max[1];
      closeYears();
      keepMonth();
      viewYear = year;
      viewMonth = month;
      rebuildMonth(day);
    };
    const yearKey = (event, button) => {
      const all = Array.from(yearsBox()?.querySelectorAll(".sm-date-picker__year") ?? []);
      const at = all.indexOf(button);
      const side = isRtl(panel) ? -1 : 1;
      const to = {
        ArrowRight: at + side,
        ArrowLeft: at - side,
        ArrowDown: at + 3,
        ArrowUp: at - 3,
        // Five rows.
        PageDown: Math.min(all.length - 1, at + 15),
        PageUp: Math.max(0, at - 15),
        Home: 0,
        End: all.length - 1,
      }[event.key];
      if (to === undefined) return;
      event.preventDefault();
      const next = all[to];
      if (next instanceof HTMLElement) focusYear(next, false);
    };
    signal.addEventListener("abort", closeYears, { once: true });

    /**
     * The month of today, or the nearest one with a day inside `min` and
     * `max`, as `[year, month]`.
     */
    const monthOfToday = () => {
      const now = todayIso().split("-").map(Number).slice(0, 2);
      const [min, max] = bounds();
      const at = ([year, month]) => year * 12 + month;
      if (min && at(now) < at(min)) return min;
      if (max && at(now) > at(max)) return max;
      return now;
    };

    /**
     * Each opening shows the days, marks the day it is now and puts the Tab
     * stop. A picker that follows today moves to the month of a new day.
     */
    const refresh = () => {
      closeYears();
      readView();
      const [year, month] = monthOfToday();
      if (followsToday() && (year !== viewYear || month !== viewMonth)) {
        viewYear = year;
        viewMonth = month;
        rebuildMonth();
      } else {
        markToday();
        setStop();
      }
    };
    // `confirm`: the draft, OK and the input mode.
    const modeButton = panel.querySelector("[data-sm-date-mode]");
    const cancelButton = /** @type {HTMLElement | null} */ (
      panel.querySelector("[data-sm-date-close]")
    );
    const heading = /** @type {HTMLElement | null} */ (
      panel.querySelector(".sm-date-picker__heading")
    );
    const inputTitle = /** @type {HTMLElement | null} */ (
      panel.querySelector(".sm-date-picker__input-title")
    );
    const fields = /** @type {HTMLInputElement[]} */ (
      Array.from(fieldsBox?.querySelectorAll("[data-sm-date-field]") ?? [])
    );
    const errorText = fieldsBox?.querySelector(".sm-date-picker__field-error");
    const errorDate = makeFormat({ month: "long", day: "numeric", year: "numeric" });

    /** A date before another: a longer year is a later one. */
    const before = (a, b) => a.length - b.length < 0 || (a.length === b.length && a < b);
    /** `max`, and never over 9999: a form and a server take four digits. */
    const lastDay = (at) => {
      const { max } = inputs[at];
      return max && before(max, "9999-12-31") ? max : "9999-12-31";
    };
    /** Why the draft of one field cannot be confirmed, or "". */
    const problem = (values, at) => {
      const value = values[at];
      const { min } = inputs[at];
      if (fields[at]?.validity.badInput) return "incomplete";
      if (!value) return "empty";
      if (min && before(value, min)) return "min";
      if (before(lastDay(at), value)) return "max";
      return at === 1 && values[0] && before(value, values[0]) ? "order" : "";
    };
    const message = (kind, at) => {
      const text = fieldsBox?.getAttribute(`data-sm-error-${kind}`) || "";
      const iso = kind === "min" ? inputs[at].min : kind === "max" ? lastDay(at) : "";
      if (!iso) return text;
      const [y, m, d] = iso.split("-").map(Number);
      const date = errorDate
        ? errorDate.format(new Date(Date.UTC(y, m - 1, d)))
        : `${MONTH_NAMES[m - 1]} ${d}, ${y}`;
      return text.replace("{date}", () => date);
    };
    /** OK, and the errors of the fields that the user has left. */
    const check = () => {
      const state = draft();
      if (!state || !confirmButton) return false;
      const problems = state.values.map((_value, at) => problem(state.values, at));
      const complete = problems.every((kind) => !kind);
      // A disabled button drops its focus to the page.
      if (!complete && document.activeElement === confirmButton) cancelButton?.focus();
      confirmButton.disabled = !complete;
      let text = "";
      for (const [at, field] of fields.entries()) {
        // The order is about both fields.
        const left = state.touched[at] || (problems[at] === "order" && state.touched.some(Boolean));
        const kind = left ? problems[at] : "";
        if (kind) {
          field.setAttribute("aria-invalid", "true");
          if (errorText) field.setAttribute("aria-describedby", errorText.id);
          text ||= message(kind, at);
        } else {
          field.removeAttribute("aria-invalid");
          field.removeAttribute("aria-describedby");
        }
      }
      // Written only when it changes, or a screen reader says it again.
      if (errorText && errorText.textContent !== text) errorText.textContent = text;
      return complete;
    };
    /** The classes of the days, also on rows that a server wrote. */
    const markDraft = () => {
      const state = draft();
      if (!state) return;
      const [start, end = ""] = state.values;
      for (const day of panel.querySelectorAll(".sm-date-picker__day")) {
        const iso = day.getAttribute("data-sm-date") || "";
        const on = iso === start || iso === end;
        day.classList.toggle("sm-date-picker__day--selected", on);
        day.classList.toggle("sm-date-picker__day--in-range", !on && Boolean(start && end) && iso > start && iso < end);
        day.closest("td")?.setAttribute("aria-selected", on ? "true" : "false");
      }
    };
    const fillFields = () => {
      const state = draft();
      if (!state) return;
      for (const [at, field] of fields.entries()) {
        field.min = inputs[at].min;
        field.max = lastDay(at);
        // A partly typed date reads as "" and stays.
        if (field.value !== state.values[at]) field.value = state.values[at];
      }
    };
    /** The days, or the fields. */
    const showMode = () => {
      if (!modeButton || !fieldsBox) return;
      const typing = Boolean(draft()?.input);
      if (grid instanceof HTMLElement) grid.hidden = typing;
      fieldsBox.hidden = !typing;
      if (heading) heading.hidden = typing;
      if (inputTitle) inputTitle.hidden = !typing;
      if (navGroup) navGroup.hidden = typing || Boolean(yearsBox());
      modeButton.setAttribute("data-sm-mode", typing ? "input" : "calendar");
      modeButton.setAttribute(
        "aria-label",
        modeButton.getAttribute(typing ? "data-sm-label-calendar" : "data-sm-label-input") || ""
      );
    };
    /** Show the month of the draft, when it has a date. */
    const viewDraft = () => {
      const iso = draft()?.values.find(
        (value) => value && Number.parseInt(value, 10) >= 100 && Number.parseInt(value, 10) <= 9999
      );
      if (!iso) return;
      viewYear = Number.parseInt(iso, 10);
      viewMonth = Number.parseInt(iso.slice(-5, -3), 10);
    };
    /** An input no longer holds what the draft started from. */
    const stale = () => committed().some((value, at) => value !== draft()?.base[at]);
    // `stepUp`, or the setter of the prototype, changes an input and nothing
    // reports it. So the inputs are compared while a draft is open.
    let watching = 0;
    const watchDraft = () => {
      watching ||= setInterval(() => {
        if (!draft()) {
          clearInterval(watching);
          watching = 0;
        } else if (stale()) {
          follow();
        }
      }, 100);
    };
    signal.addEventListener("abort", () => clearInterval(watching), { once: true });
    /** Draw all that the draft says. The focus stays in the grid. */
    const paint = () => {
      watchDraft();
      const stop = grid?.contains(document.activeElement)
        ? Number.parseInt(document.activeElement?.getAttribute("data-sm-date")?.slice(-2) || "1", 10)
        : undefined;
      rebuildMonth(stop);
      fillFields();
      showMode();
      check();
    };
    /** A draft of what the inputs hold now. */
    const seed = (showMonth) => {
      const values = committed();
      const typing = Boolean(this._draft?.input);
      this._draft = { base: values, values: [...values], view: null, input: typing, touched: values.map(() => false) };
      // Also a partly typed date goes.
      for (const field of fields) field.value = "";
      if (showMonth) viewDraft();
      else readView();
      paint();
    };
    /** The inputs changed under an open draft: the application wins. */
    const follow = () => {
      const state = draft();
      if (!state) return;
      if (stale()) {
        closeYears();
        seed(true);
      } else {
        // `min` or `max` may have changed.
        paint();
      }
    };
    /** OK: write the inputs that differ, one `input` and one `change` each. */
    const accept = () => {
      const state = draft();
      if (!state) return;
      // A write since the last comparison: show it first.
      if (stale()) {
        follow();
        return;
      }
      state.touched.fill(true);
      if (!check()) return;
      this._draft = null;
      const changed = inputs.filter((field, at) => {
        if (field.value === state.values[at]) return false;
        writeForUser(field, state.values[at]);
        return true;
      });
      for (const field of changed) {
        field.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
        field.dispatchEvent(new Event("change", { bubbles: true }));
      }
      setOpen(false, true);
    };
    /** A day press marks the draft. */
    const pickDraft = (iso) => {
      const state = draft();
      if (!state) return;
      const [start, end] = state.values;
      if (mode !== "range") state.values = [iso];
      else state.values = !start || end || iso < start ? [iso, ""] : [start, iso];
      state.touched.fill(false);
      for (const field of fields) field.value = "";
      rebuildMonth(Number.parseInt(iso.slice(-2), 10));
      fillFields();
      check();
    };
    const toggleMode = () => {
      const state = draft();
      if (!state) return;
      closeYears();
      state.input = !state.input;
      if (!state.input) {
        viewDraft();
        rebuildMonth();
      }
      showMode();
      check();
      if (state.input) fields[0]?.focus();
    };

    // The month of an open draft; `refresh` may draw another one first.
    const kept = draft()?.view;
    refresh();
    if (confirms) {
      const state = this._draft;
      if (!isOpen()) {
        this._draft = null;
      } else if (!state) {
        seed(false);
      } else if (stale()) {
        seed(true);
      } else {
        // The element was moved or written again: the draft stays.
        if (kept) [viewYear, viewMonth] = kept;
        paint();
      }
      for (const field of inputs) {
        for (const name of ["value", "valueAsDate", "valueAsNumber"]) {
          watchWrites(field, name, signal, follow);
        }
        if (typeof MutationObserver === "function") {
          const written = new MutationObserver(follow);
          written.observe(field, { attributeFilter: ["value", "min", "max"] });
          signal.addEventListener("abort", () => written.disconnect(), { once: true });
        }
      }
      document.addEventListener(
        "reset",
        (event) => {
          if (!inputs.some((field) => field.form === event.target)) return;
          // The values change after the event.
          setTimeout(() => {
            if (signal.aborted || event.defaultPrevented || !draft()) return;
            closeYears();
            seed(true);
          });
        },
        { signal }
      );
      for (const [at, field] of fields.entries()) {
        // The draft is not the value: nothing outside hears of it.
        for (const type of ["input", "change"]) {
          field.addEventListener(
            type,
            (event) => {
              event.stopPropagation();
              const state = draft();
              if (!state) return;
              state.values[at] = field.value;
              check();
            },
            { signal }
          );
        }
        // A partly typed date fires no `input`.
        field.addEventListener("keyup", () => check(), { signal });
        field.addEventListener(
          "focusout",
          () => {
            const state = draft();
            if (!state || !isOpen()) return;
            state.touched[at] = true;
            check();
          },
          { signal }
        );
        field.addEventListener(
          "keydown",
          (event) => {
            if (event.key !== "Enter" || event.isComposing) return;
            event.preventDefault();
            // A held key: the press that opened the fields must not confirm.
            if (!event.repeat) accept();
          },
          { signal }
        );
      }
    }
    // Rows that a server writes again while the picker is open.
    if (grid && typeof MutationObserver === "function") {
      const rows = new MutationObserver(() => {
        markToday();
        markDraft();
      });
      rows.observe(grid, { childList: true, subtree: true });
      signal.addEventListener("abort", () => rows.disconnect(), { once: true });
    }

    const shiftPanel = isModal ? () => {} : createPopupShift(panel, root, signal);
    const showModal = () => {
      const dlg = /** @type {HTMLDialogElement} */ (panel);
      root.classList.add("sm-date-picker--open");
      if (typeof dlg.showModal === "function") {
        readScrollLock();
        dlg.showModal();
      } else {
        dlg.setAttribute("open", "");
      }
    };
    const focusDay = () => {
      if (draft()?.input) {
        fields[0]?.focus();
        return;
      }
      const target =
        panel.querySelector('.sm-date-picker__day[tabindex="0"]:not(:disabled)') ||
        enabledDays()[0];
      if (target instanceof HTMLElement) target.focus();
    };
    const setOpen = (next, restoreFocus) => {
      // Closing drops the draft; each opening starts from the inputs.
      this._draft = null;
      if (next) refresh();
      else closeYears();
      if (next && confirms) seed(true);
      if (isModal) {
        const dlg = /** @type {HTMLDialogElement} */ (panel);
        if (next && !dlg.hasAttribute("open")) {
          showModal();
        } else if (!next && dlg.hasAttribute("open")) {
          root.classList.remove("sm-date-picker--open");
          if (typeof dlg.close === "function") dlg.close("dismiss");
          else dlg.removeAttribute("open");
        }
      } else {
        panel.hidden = !next;
        root.classList.toggle("sm-date-picker--open", next);
        if (next) {
          applyViewportFlip(toggle, panel, root, "below", "start", shiftPanel);
        }
      }
      toggle.setAttribute("aria-expanded", next ? "true" : "false");
      if (next) {
        focusDay();
      } else if (restoreFocus && toggle.isConnected) {
        toggle.focus();
      }
    };

    if (isModal) {
      const dlg = /** @type {HTMLDialogElement} */ (panel);
      readScrollLockAtUpgrade();
      // No records: the server rendered it open in a place that was hidden.
      followOpen(dlg, signal, ["open"], (records) => {
        if (records.length) closeIfOpenIsRemoved(dlg);
        else openFromServer();
      });
      // Opened without `setOpen`: by `showModal()` or `open` of the application.
      if (confirms && typeof MutationObserver === "function") {
        const opened = new MutationObserver(() => {
          if (!dlg.open || this._draft) return;
          refresh();
          seed(true);
        });
        opened.observe(dlg, { attributes: true, attributeFilter: ["open"] });
        signal.addEventListener("abort", () => opened.disconnect(), { once: true });
      }
      // Closed without `setOpen`: by the browser, or by the removal of `open`.
      dlg.addEventListener(
        "close",
        () => {
          if (dlg.open) return;
          this._draft = null;
          closeYears();
          root.classList.remove("sm-date-picker--open");
          toggle.setAttribute("aria-expanded", "false");
          const focused = document.activeElement;
          if (!focused || focused === document.body || dlg.contains(focused)) toggle.focus();
        },
        { signal }
      );
      const openFromServer = () =>
        makeServerOpenModal(dlg, signal, showModal, () => {
          focusDay();
          // Every day is out of range: the first control.
          if (!dlg.contains(document.activeElement) || document.activeElement === dlg) {
            focusDialogStart(dlg);
          }
        });
      openFromServer();
    }

    toggle.addEventListener(
      "click",
      (event) => {
        if (isDisabledEl(toggle)) return;
        event.preventDefault();
        setOpen(!isOpen(), true);
      },
      { signal }
    );

    panel.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        if (target.closest("[data-sm-date-years]")) {
          if (yearsBox()) closeYears();
          else openYears();
          return;
        }
        const yearButton = target.closest(".sm-date-picker__year");
        if (yearButton) {
          pickYear(Number.parseInt(yearButton.textContent || "", 10));
          return;
        }
        if (target.closest("[data-sm-date-prev]")) {
          shiftMonth(-1);
          return;
        }
        if (target.closest("[data-sm-date-next]")) {
          shiftMonth(1);
          return;
        }
        if (target.closest("[data-sm-date-close]")) {
          setOpen(false, true);
          return;
        }
        if (target.closest("[data-sm-date-confirm]")) {
          accept();
          return;
        }
        if (target.closest("[data-sm-date-mode]")) {
          toggleMode();
          return;
        }
        const dayBtn = target.closest(".sm-date-picker__day");
        if (dayBtn instanceof HTMLButtonElement && !dayBtn.disabled) {
          const iso = dayBtn.getAttribute("data-sm-date");
          if (!iso) return;
          if (confirms) {
            pickDraft(iso);
          } else if (mode === "range" && startInput && endInput) {
            if (!awaitingEnd || !startInput.value || iso < startInput.value) {
              writeForUser(startInput, iso);
              // Not a pick of the user: a framework must see this one, or
              // the same last day again is no change for it.
              endInput.value = "";
              awaitingEnd = true;
              rebuildMonth(Number.parseInt(iso.slice(8, 10), 10));
            } else {
              writeForUser(endInput, iso);
              awaitingEnd = false;
              endInput.dispatchEvent(new Event("change", { bubbles: true }));
              rebuildMonth(Number.parseInt(iso.slice(8, 10), 10));
              setOpen(false, true);
            }
          } else if (singleInput) {
            writeForUser(singleInput, iso);
            singleInput.dispatchEvent(new Event("change", { bubbles: true }));
            rebuildMonth(Number.parseInt(iso.slice(8, 10), 10));
            setOpen(false, true);
          }
        }
      },
      { signal }
    );

    if (confirms && isModal) {
      // The backdrop cancels: a press and a release outside the dialog.
      const outside = (event) => {
        const box = panel.getBoundingClientRect();
        return event.target === panel &&
          (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom);
      };
      let pressed = false;
      panel.addEventListener("pointerdown", (event) => (pressed = outside(event)), { signal });
      panel.addEventListener(
        "click",
        (event) => {
          if (pressed && outside(event)) setOpen(false, true);
          pressed = false;
        },
        { signal }
      );
    }

    // Handle Escape on `root` so any focused control inside `.sm-date-picker--open`
    // (day button, month nav, toggle button, or date input) closes the picker
    // first and isolates enclosing dialogs/sheets/drawers.
    root.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape" && isOpen() && !event.defaultPrevented) {
          event.preventDefault();
          event.stopPropagation();
          // The years close first.
          if (yearsBox()) {
            closeYears();
            titleButton?.focus();
          } else {
            setOpen(false, true);
          }
        }
      },
      { signal }
    );

    panel.addEventListener(
      "keydown",
      (event) => {
        const yearButton = event.target instanceof Element
          ? event.target.closest(".sm-date-picker__year")
          : null;
        if (yearButton) {
          yearKey(event, yearButton);
          return;
        }
        const dayBtn = event.target instanceof Element
          ? event.target.closest(".sm-date-picker__day")
          : null;
        if (!(dayBtn instanceof HTMLButtonElement)) return;
        const iso = dayBtn.getAttribute("data-sm-date");
        if (!iso) return;
        const curDay = Number.parseInt(iso.slice(8, 10), 10);
        const rtl = isRtl(panel);

        if (event.key === "ArrowRight") {
          event.preventDefault();
          moveDay(curDay + (rtl ? -1 : 1));
        } else if (event.key === "ArrowLeft") {
          event.preventDefault();
          moveDay(curDay + (rtl ? 1 : -1));
        } else if (event.key === "ArrowDown") {
          event.preventDefault();
          moveDay(curDay + 7);
        } else if (event.key === "ArrowUp") {
          event.preventDefault();
          moveDay(curDay - 7);
        } else if (event.key === "Home") {
          event.preventDefault();
          const cell = dayBtn.closest("td");
          const row = cell?.closest("tr");
          const firstInRow = row?.querySelector(".sm-date-picker__day:not(:disabled)");
          if (firstInRow instanceof HTMLButtonElement) {
            const days = enabledDays();
            applyRovingTabindex(days, days.indexOf(firstInRow), true);
          }
        } else if (event.key === "End") {
          event.preventDefault();
          const row = dayBtn.closest("tr");
          const rowDays = row
            ? Array.from(row.querySelectorAll(".sm-date-picker__day:not(:disabled)"))
            : [];
          const lastInRow = rowDays[rowDays.length - 1];
          if (lastInRow instanceof HTMLButtonElement) {
            const days = enabledDays();
            applyRovingTabindex(days, days.indexOf(lastInRow), true);
          }
        } else if (event.key === "PageDown") {
          event.preventDefault();
          shiftMonth(event.shiftKey ? 12 : 1, curDay);
        } else if (event.key === "PageUp") {
          event.preventDefault();
          shiftMonth(event.shiftKey ? -12 : -1, curDay);
        }
      },
      { signal }
    );

    const moveDay = (targetDay) => {
      const daysInMonth = new Date(Date.UTC(viewYear, viewMonth, 0)).getUTCDate();
      if (targetDay < 1) {
        const prevDays = new Date(Date.UTC(viewYear, viewMonth - 1, 0)).getUTCDate();
        shiftMonth(-1, Math.max(1, prevDays + targetDay));
        return;
      }
      if (targetDay > daysInMonth) {
        shiftMonth(1, targetDay - daysInMonth);
        return;
      }
      const nextIso = formatIso(viewYear, viewMonth, targetDay);
      const nextBtn = panel.querySelector(
        `.sm-date-picker__day[data-sm-date="${escapeAttrValue(nextIso)}"]:not(:disabled)`
      );
      if (nextBtn instanceof HTMLButtonElement) {
        const days = enabledDays();
        applyRovingTabindex(days, days.indexOf(nextBtn), true);
      }
    };

    if (!isModal) {
      // Tabbing out of the docked picker closes it, so no stale
      // `.sm-date-picker--open` blocks an outer layer's Escape.
      closeOnFocusOut(
        this,
        () => {
          if (isOpen()) setOpen(false, false);
        },
        signal
      );
    }

    document.addEventListener(
      "click",
      (event) => {
        // The path, not `contains`: a pressed year is gone by now.
        if (!isModal && isOpen() && !event.composedPath().includes(this)) {
          setOpen(false, false);
        }
      },
      { signal }
    );
  }
}

/** Over 0 while `checkValidity()` of a watched form or control runs. */
let quietChecks = 0;
/** @type {WeakSet<Element>} */
const QUIET_CHECKED = new WeakSet();
/**
 * Know a `checkValidity()` call of this form or control. It fires `invalid` as
 * a submit does, but it asks only: no focus may move and no message may show.
 * @param {HTMLFormElement | HTMLInputElement | null} el
 */
function markQuietChecks(el) {
  if (!el || QUIET_CHECKED.has(el)) return;
  const check = el.checkValidity;
  if (typeof check !== "function") return;
  try {
    Object.defineProperty(el, "checkValidity", {
      configurable: true,
      writable: true,
      value() {
        quietChecks += 1;
        try {
          return check.call(this);
        } finally {
          quietChecks -= 1;
        }
      },
    });
    QUIET_CHECKED.add(el);
  } catch (_error) {
    // A frozen node: its checks act as a submit.
  }
}

/**
 * `<surface-time-picker>`: the hour and minute fields, AM and PM and the dial.
 * The native `<input type="time">` stays the form value and is hidden to the
 * eye; the fields follow it.
 */
export class SurfaceTimePickerElement extends SurfaceElement {
  mount(signal) {
    const root = this.querySelector(".sm-time-picker");
    const dial = /** @type {HTMLElement | null} */ (
      this.querySelector(".sm-time-picker .sm-time-picker__dial")
    );
    const nativeInput = /** @type {HTMLInputElement | null} */ (
      this.querySelector("[data-sm-time-native]")
    );
    const hourInput = /** @type {HTMLInputElement | null} */ (
      this.querySelector("[data-sm-time-hour]")
    );
    const minuteInput = /** @type {HTMLInputElement | null} */ (
      this.querySelector("[data-sm-time-minute]")
    );
    // A server may render new content into the same element, and a script that
    // runs early finds no content yet.
    if (typeof MutationObserver === "function") {
      const parts = [
        [".sm-time-picker", root],
        ["[data-sm-time-native]", nativeInput],
        ["[data-sm-time-hour]", hourInput],
        ["[data-sm-time-minute]", minuteInput],
        [".sm-time-picker .sm-time-picker__dial", dial],
        ...["hour", "minute", "period"].map((name) => {
          const selector = `[data-sm-time-column="${name}"]`;
          return [selector, this.querySelector(selector)];
        }),
      ];
      const replaced = new MutationObserver(() => {
        if (parts.some(([selector, el]) => this.querySelector(selector) !== el)) {
          this.connectedCallback();
        }
      });
      replaced.observe(this, { childList: true, subtree: true });
      signal.addEventListener("abort", () => replaced.disconnect(), { once: true });
    }
    if (!root || !nativeInput || !hourInput || !minuteInput) return;

    const is12h = root.getAttribute("data-sm-time-format") === "12h";
    const lowest = is12h ? 1 : 0;
    const highest = is12h ? 12 : 23;
    const periods = () =>
      /** @type {HTMLElement[]} */ (Array.from(root.querySelectorAll("[data-sm-time-period]")));
    const chosenPeriod = () =>
      periods().find((el) => el.getAttribute("data-sm-time-period") === (pm ? "pm" : "am"));

    // What the fields show. `null` is a field with no value; the form has a
    // value only with an hour.
    /** @type {number | null} */
    let hour24 = null;
    /** @type {number | null} */
    let minute = null;
    let pm = false;
    /** The field with digits that are not committed. Its text is the user's. */
    let editing = null;

    const pad2 = (n) => String(n).padStart(2, "0");
    const formValue = () => (hour24 === null ? "" : `${pad2(hour24)}:${pad2(minute ?? 0)}`);
    /** The form has the time of the fields. It may have seconds too. */
    const inStep = () => nativeInput.value.slice(0, 5) === formValue();

    /** The digits of a field, also the full-width ones of an input method. */
    const digitsOf = (field) => field.value.normalize("NFKC").replace(/\D/g, "");
    const isBlank = (field) => field.value.trim() === "";

    const setField = (field, value) => {
      const text = value === null ? "" : pad2(value);
      if (field.value !== text && field !== editing) field.value = text;
      if (value === null) field.removeAttribute("aria-valuenow");
      else field.setAttribute("aria-valuenow", String(value));
    };

    /** What the clock face shows: the field that had the focus last. */
    let unit = dial?.getAttribute("data-sm-dial-unit") === "minute" ? "minute" : "hour";
    const drawDial = (shownHour) => {
      if (!dial) return;
      const hours = unit === "hour";
      const value = hours ? shownHour : minute;
      const first = hours ? lowest : 0;
      const last = hours ? highest : 59;
      const name = hours ? "Hour" : "Minute";
      const count = hours ? (is12h ? " of 12" : "") : " of 60";
      const set = (el, attrs) => {
        // Only what differs: the element watches these attributes.
        for (const attr in attrs) {
          const text = String(attrs[attr]);
          if (el && el.getAttribute(attr) !== text) el.setAttribute(attr, text);
        }
      };
      set(dial, {
        "data-sm-dial-unit": unit,
        "aria-label": name,
        "aria-valuemin": first,
        "aria-valuemax": last,
        "aria-valuenow": value ?? first,
        "aria-valuetext": value === null ? "No time" : `${name} ${value}${count}`,
      });
      dial.toggleAttribute("data-sm-dial-empty", value === null);
      for (const mark of dial.querySelectorAll(`[data-sm-dial-numbers="${unit}"] > [data-sm-dial-value]`)) {
        const active = value !== null && mark.getAttribute("data-sm-dial-value") === String(value);
        mark.classList.toggle("sm-time-picker__dial-mark--active", active);
      }
      if (value === null) return;
      // In percent of the square around the outer ring, as in the Rust builder.
      const radius = hours && !is12h && value >= 12 ? 32 : 50;
      const angle = (value / (hours ? 12 : 60)) * 2 * Math.PI;
      const x = `${(50 + radius * Math.sin(angle)).toFixed(2)}%`;
      const y = `${(50 - radius * Math.cos(angle)).toFixed(2)}%`;
      set(dial.querySelector(".sm-time-picker__dial-hand"), { x2: x, y2: y });
      for (const part of ["base", "handle", "clip"]) {
        set(dial.querySelector(`.sm-time-picker__dial-${part}`), { cx: x, cy: y });
      }
    };

    /** The columns of the scroll mode: name, box, and how to move them. */
    const columns = [];
    /** Mark the rows of the time, and move the columns whose row is new. */
    const drawColumns = (shownHour, behavior, defaulted) => {
      const values = { hour: shownHour, minute, period: pm ? "pm" : "am" };
      for (const column of columns) {
        const value = String(values[column.name]);
        const rows = Array.from(column.el.children);
        const index = rows.findIndex((row) => row.getAttribute("data-sm-scroll-value") === value);
        rows.forEach((row, i) => {
          row.classList.toggle("sm-scroll-field__option--active", i === index);
        });
        // The user may be scrolling another column than the one that changed.
        if (index === column.index) continue;
        column.index = index;
        // The 00 of the first hour: the user may be on the way to a minute.
        if (defaulted && column.name === "minute" && column.isScrolling()) continue;
        column.show(behavior);
      }
    };
    /** Draw the state. It writes nothing to the form. */
    const show = (behavior, defaulted = false) => {
      if (hour24 !== null) pm = hour24 >= 12;
      const shownHour = hour24 === null ? null : is12h ? hour24 % 12 || 12 : hour24;
      setField(hourInput, shownHour);
      setField(minuteInput, minute);
      if (hour24 !== null) {
        root.setAttribute("data-sm-hour", String(hour24));
        root.setAttribute("data-sm-minute", String(minute ?? 0));
      }
      const chosen = chosenPeriod();
      for (const btn of periods()) {
        btn.classList.toggle("sm-time-picker__period-btn--active", btn === chosen);
        btn.setAttribute("aria-pressed", btn === chosen ? "true" : "false");
      }
      if (chosen) applyRovingTabindex(periods(), periods().indexOf(chosen), false);
      drawDial(shownHour);
      drawColumns(shownHour, behavior, defaulted);
    };

    // The message of the browser, in the text under the fields.
    let support = /** @type {HTMLElement | null} */ (
      root.querySelector(".sm-time-picker__support")
    );
    /** What to put back when the time is valid again. */
    let undoMessage = null;
    const showMessage = () => {
      // A second try may have another reason.
      dropMessage();
      const made = !support;
      if (!support) {
        support = document.createElement("p");
        support.className = "sm-time-picker__support";
        support.id = `${root.id || nativeInput.id || "sm-time"}-support`;
        root.append(support);
      }
      const box = support;
      const text = box.textContent;
      const { validationMessage } = nativeInput;
      const hadError = root.classList.contains("sm-time-picker--error");
      for (const field of [hourInput, minuteInput]) {
        field.setAttribute("aria-invalid", "true");
        field.setAttribute("aria-describedby", box.id);
      }
      root.classList.add("sm-time-picker--error");
      box.textContent = validationMessage;
      undoMessage = () => {
        for (const field of [hourInput, minuteInput]) {
          if (!hadError) field.removeAttribute("aria-invalid");
          if (made) field.removeAttribute("aria-describedby");
        }
        if (!hadError) root.classList.remove("sm-time-picker--error");
        if (made) {
          box.remove();
          support = null;
        } else if (box.textContent === validationMessage) {
          // Else the application has written a new text.
          box.textContent = text;
        }
      };
    };
    const dropMessage = () => {
      undoMessage?.();
      undoMessage = null;
    };
    const checkMessage = () => {
      if (nativeInput.validity.valid) dropMessage();
    };
    signal.addEventListener("abort", dropMessage, { once: true });

    /**
     * The press on the clock face that is not released: what it put aside, and
     * the value under it.
     */
    let drag = null;
    // The value of the last commit. The form value itself is kept current on
    // every keystroke.
    let committed = nativeInput.value;
    const syncNative = () => {
      if (!inStep()) writeForUser(nativeInput, formValue());
      checkMessage();
    };
    /** The user is done with a value: draw it, and one `change` if it is new. */
    const commit = () => {
      editing = null;
      const defaulted = hour24 !== null && minute === null;
      if (defaulted) minute = 0;
      syncNative();
      show("smooth", defaulted);
      if (nativeInput.value === committed) return;
      committed = nativeInput.value;
      nativeInput.dispatchEvent(new Event("change", { bubbles: true }));
    };
    /**
     * Take what the native input holds. Digits that the user has not finished
     * stay, and the next commit writes them: a framework writes its old value
     * back at each render.
     */
    const follow = () => {
      // The release writes what the user picked on the clock face. A cancel
      // goes back to what the application wrote.
      if (drag) {
        if (!inStep()) drag.text = nativeInput.value;
        return;
      }
      const [h, m] = nativeInput.value.split(":").map((part) => Number.parseInt(part, 10));
      const some = Number.isFinite(h) && Number.isFinite(m);
      // Nothing was typed in an hour that had no time: it takes the new one.
      if (some && hour24 === null && editing === hourInput && isBlank(hourInput)) editing = null;
      const typed = editing && /\d/.test(digitsOf(editing)) ? editing : null;
      // Still no time: a minute that waits for its hour stays.
      const waits = !some && hour24 === null;
      if (typed !== hourInput) hour24 = some ? h : null;
      if (typed !== minuteInput && (some || (typed !== hourInput && !waits))) minute = some ? m : null;
      committed = nativeInput.value;
      show();
      checkMessage();
    };

    const setHour = (shown) => {
      hour24 = is12h ? (shown % 12) + (pm ? 12 : 0) : shown;
    };
    const setPeriod = (next) => {
      if (next === pm) return;
      pm = next;
      if (hour24 === null) {
        show();
        return;
      }
      hour24 = (hour24 % 12) + (pm ? 12 : 0);
      commit();
    };

    for (const el of root.querySelectorAll("[data-sm-time-column]")) {
      const name = el.getAttribute("data-sm-time-column");
      const pick = (index) => {
        const value = el.children[index]?.getAttribute("data-sm-scroll-value");
        if (!value) return;
        if (name === "period") {
          setPeriod(value === "pm");
          return;
        }
        if (name === "hour") setHour(Number(value));
        else minute = Number(value);
        commit();
        // The field with the focus is full now: the next digits replace it.
        for (const field of [hourInput, minuteInput]) {
          if (field === document.activeElement) field.select();
        }
      };
      const isLocked = () => nativeInput.matches(":disabled");
      const column = { name, el, index: -1 };
      const selected = () => column.index;
      Object.assign(
        column,
        attachScrollColumn(/** @type {HTMLElement} */ (el), { signal, selected, isLocked, pick })
      );
      columns.push(column);
      el.addEventListener(
        "click",
        (event) => {
          const row = event.target instanceof Element ? event.target.closest("li") : null;
          if (row && !isLocked()) pick(Array.from(el.children).indexOf(row));
        },
        { signal }
      );
    }

    const move = (to) => {
      to.focus();
      if (to instanceof HTMLInputElement) to.select();
    };
    const plain = (event) => !(event.shiftKey || event.ctrlKey || event.metaKey || event.altKey);
    hourInput.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "ArrowUp" || event.key === "ArrowDown") {
          const up = event.key === "ArrowUp";
          if (hour24 === null || isBlank(hourInput)) setHour(up ? lowest : highest);
          else hour24 = (hour24 + (up ? 1 : 23)) % 24;
          event.preventDefault();
          commit();
        } else if ((event.key === "Home" || event.key === "End") && plain(event)) {
          event.preventDefault();
          setHour(event.key === "Home" ? lowest : highest);
          commit();
        } else if (event.key === "ArrowRight") {
          event.preventDefault();
          move(minuteInput);
        }
      },
      { signal }
    );

    minuteInput.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "ArrowUp" || event.key === "ArrowDown") {
          const up = event.key === "ArrowUp";
          event.preventDefault();
          minute = minute === null || isBlank(minuteInput) ? (up ? 0 : 59) : (minute + (up ? 1 : 59)) % 60;
          commit();
        } else if ((event.key === "Home" || event.key === "End") && plain(event)) {
          event.preventDefault();
          minute = event.key === "Home" ? 0 : 59;
          commit();
        } else if (event.key === "ArrowLeft") {
          event.preventDefault();
          move(hourInput);
        } else if (event.key === "ArrowRight") {
          const period = chosenPeriod();
          if (!period) return;
          event.preventDefault();
          move(period);
        }
      },
      { signal }
    );

    root.addEventListener(
      "keydown",
      (event) => {
        const target = event.target instanceof Element ? event.target : null;
        const period = target?.closest("[data-sm-time-period]");
        if (!period || isDisabledEl(period)) return;
        if (event.key === "ArrowUp" || event.key === "ArrowDown") {
          event.preventDefault();
          setPeriod(period.getAttribute("data-sm-time-period") !== "pm");
          chosenPeriod()?.focus();
        } else if (event.key === "ArrowLeft") {
          event.preventDefault();
          move(minuteInput);
        }
      },
      { signal }
    );

    /** The value under a point of the clock face. A drag may leave the circle. */
    const valueAt = (event) => {
      const box = dial.getBoundingClientRect();
      const size = dial.offsetWidth;
      const scale = box.width / size || 1;
      const x = (event.clientX - box.x - box.width / 2) / scale;
      const y = (event.clientY - box.y - box.height / 2) / scale;
      const radius = Math.hypot(x, y);
      if (radius < 24 || (!drag && radius > size / 2)) return null;
      const count = unit === "hour" ? 12 : 60;
      const turn = Math.atan2(x, -y) / (2 * Math.PI) + 1;
      const slot = Math.round(turn * count) % count;
      if (unit === "minute") return slot;
      if (is12h) return slot || 12;
      // Half way between the two rings.
      return radius < (size / 2 - 28) * 0.82 ? slot + 12 : slot;
    };
    const tellInput = (before) => {
      if (formValue() !== before) nativeInput.dispatchEvent(new Event("input", { bubbles: true }));
    };
    const pick = (value) => {
      if (value === null || value === drag.value) return;
      drag.value = value;
      const before = formValue();
      if (unit === "hour") setHour(value);
      else minute = value;
      syncNative();
      show();
      tellInput(before);
    };
    const cancelDrag = () => {
      if (!drag) return;
      const { text } = drag;
      ({ hour24, minute } = drag);
      drag = null;
      const changed = nativeInput.value !== text;
      if (changed) writeForUser(nativeInput, text);
      follow();
      if (changed) nativeInput.dispatchEvent(new Event("input", { bubbles: true }));
    };
    dial?.addEventListener(
      "pointerdown",
      (event) => {
        if (drag || event.button !== 0 || !event.isPrimary || isDisabledEl(dial)) return;
        dial.classList.remove("sm-time-picker__dial--keys");
        const value = valueAt(event);
        if (value === null) return;
        // The field that had the focus is done before the press counts.
        dial.focus({ preventScroll: true, focusVisible: false });
        drag = { id: event.pointerId, hour24, minute, text: nativeInput.value, value: null };
        // An event that a script made has no pointer to capture.
        try {
          dial.setPointerCapture(event.pointerId);
        } catch (_error) {
          // The drag then ends at the edge of the face.
        }
        pick(value);
      },
      { signal }
    );
    dial?.addEventListener(
      "pointermove",
      (event) => {
        if (drag?.id === event.pointerId) pick(valueAt(event));
      },
      { signal }
    );
    dial?.addEventListener(
      "pointerup",
      (event) => {
        if (drag?.id !== event.pointerId) return;
        pick(valueAt(event));
        drag = null;
        unit = "minute";
        commit();
      },
      { signal }
    );
    for (const type of ["pointercancel", "lostpointercapture"]) {
      dial?.addEventListener(
        type,
        (event) => {
          if (drag?.id === event.pointerId) cancelDrag();
        },
        { signal }
      );
    }
    const DIAL_STEPS = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1, PageUp: 5, PageDown: -5 };
    dial?.addEventListener(
      "keydown",
      (event) => {
        const step = DIAL_STEPS[event.key];
        const edge = event.key === "Home" || event.key === "End";
        if (!(step || edge) || !plain(event) || isDisabledEl(dial)) return;
        event.preventDefault();
        // The browser does not show the ring for a focus that a press gave.
        dial.classList.add("sm-time-picker__dial--keys");
        const hours = unit === "hour";
        if (drag || (hours && Math.abs(step) === 5)) return;
        // From 0, also with 12 hours: 12 comes before 1, and AM or PM stays.
        const count = hours ? (is12h ? 12 : 24) : 60;
        const now = hours ? hour24 : minute;
        let next = event.key === "End" ? count - 1 : 0;
        if (step) {
          if (now !== null) next = ((now % count) + step + count) % count;
          else if (step < 0) next = count - 1;
        }
        if (hours) setHour(next);
        else minute = next;
        commit();
      },
      { signal }
    );
    for (const [field, name] of [
      [hourInput, "hour"],
      [minuteInput, "minute"],
    ]) {
      field.addEventListener(
        "focus",
        () => {
          // A press keeps the unit that it started with.
          if (drag) return;
          unit = name;
          show();
        },
        { signal }
      );
    }

    const typeHour = () => {
      editing = hourInput;
      const digits = digitsOf(hourInput);
      if (!digits) return;
      setHour(Math.max(lowest, Math.min(highest, Number.parseInt(digits, 10))));
      syncNative();
      if (digits.length >= 2) {
        commit();
        move(minuteInput);
      }
    };
    const typeMinute = () => {
      editing = minuteInput;
      const digits = digitsOf(minuteInput);
      if (!digits) return;
      minute = Math.min(59, Number.parseInt(digits, 10));
      syncNative();
      if (digits.length >= 2) commit();
    };
    for (const [field, type] of [
      [hourInput, typeHour],
      [minuteInput, typeMinute],
    ]) {
      // An input method is done at `compositionend`.
      field.addEventListener(
        "input",
        (event) => {
          if (!event.isComposing) type();
        },
        { signal }
      );
      field.addEventListener("compositionstart", () => (editing = field), { signal });
      field.addEventListener("compositionend", type, { signal });
      // The field takes two digits, so a click must not leave the caret in a
      // full one.
      field.addEventListener(
        "click",
        () => {
          // A click on selected text drops the selection after this event.
          setTimeout(() => {
            if (document.activeElement !== field) return;
            if (field.selectionStart === field.selectionEnd) field.select();
          });
        },
        { signal }
      );
    }

    // A single typed digit is a complete edit too. An emptied hour takes the
    // time back; an emptied minute gets its value again.
    const done = () => {
      if (hour24 !== null && isBlank(hourInput)) {
        hour24 = null;
        minute = null;
      }
      commit();
    };
    for (const field of [hourInput, minuteInput]) {
      field.addEventListener("change", done, { signal });
      field.addEventListener("blur", done, { signal });
    }
    // A minute without an hour is no time: it does not stay behind.
    const dropMinute = () => {
      if (hour24 !== null || minute === null) return;
      minute = null;
      show();
    };
    root.addEventListener(
      "keydown",
      (event) => {
        // Enter sends the form.
        if (event.key === "Enter" && !event.isComposing) {
          done();
          dropMinute();
        }
      },
      { signal }
    );
    this.addEventListener(
      "focusout",
      (event) => {
        const to = event.relatedTarget;
        if (!(to instanceof Node && this.contains(to))) dropMinute();
      },
      { signal }
    );
    // A column gives no focus, so the form may go without a `focusout`.
    nativeInput.getRootNode().addEventListener(
      "submit",
      (event) => {
        if (event.target === nativeInput.form) dropMinute();
      },
      { capture: true, signal }
    );

    for (const type of ["input", "change"]) nativeInput.addEventListener(type, follow, { signal });
    for (const name of ["value", "valueAsNumber", "valueAsDate", "stepUp", "stepDown"]) {
      watchWrites(nativeInput, name, signal, follow);
    }
    watchWrites(nativeInput, "setCustomValidity", signal, checkMessage);
    // The value changes after the event, and only if nobody stops it.
    nativeInput.getRootNode().addEventListener(
      "reset",
      (event) => {
        if (event.target !== nativeInput.form) return;
        setTimeout(() => {
          if (event.defaultPrevented || signal.aborted) return;
          editing = null;
          follow();
          dropMinute();
          dropMessage();
        });
      },
      { capture: true, signal }
    );

    /** What the application sets on the native input counts for the fields. */
    const copyState = () => {
      for (const el of root.querySelectorAll(
        "[data-sm-time-hour], [data-sm-time-minute], [data-sm-time-period]"
      )) {
        if (el.hasAttribute("disabled") !== nativeInput.disabled) {
          el.toggleAttribute("disabled", nativeInput.disabled);
        }
      }
      if (dial) {
        // A disabled `fieldset` counts too: the face is no form control.
        const off = nativeInput.matches(":disabled");
        if (off) cancelDrag();
        if (off && !isDisabledEl(dial)) dial.setAttribute("aria-disabled", "true");
        if (!off && isDisabledEl(dial)) dial.removeAttribute("aria-disabled");
        if (dial.hasAttribute("tabindex") === off) {
          if (off) dial.removeAttribute("tabindex");
          else dial.setAttribute("tabindex", "0");
        }
      }
      if (nativeInput.required) hourInput.setAttribute("aria-required", "true");
      else hourInput.removeAttribute("aria-required");
      markQuietChecks(nativeInput);
      markQuietChecks(nativeInput.form);
    };
    copyState();

    // `aria-hidden` hides it to the eye too, in the style sheet, so an input
    // that no script took over still shows. A server may write it again.
    const hide = () => {
      if (nativeInput.getAttribute("tabindex") !== "-1") nativeInput.setAttribute("tabindex", "-1");
      if (nativeInput.getAttribute("aria-hidden") !== "true") {
        nativeInput.setAttribute("aria-hidden", "true");
      }
    };
    hide();
    if (typeof MutationObserver === "function") {
      const observer = new MutationObserver(() => {
        hide();
        copyState();
        if (!inStep()) follow();
        else if (dial) show();
        checkMessage();
      });
      // A server may write its attributes again, and it knows only hours.
      if (dial) {
        observer.observe(dial, {
          attributeFilter: ["data-sm-dial-unit", "aria-valuenow", "aria-disabled", "tabindex"],
        });
      }
      observer.observe(nativeInput, {
        attributes: true,
        attributeFilter: [
          "value",
          "disabled",
          "required",
          "min",
          "max",
          "step",
          "form",
          "tabindex",
          "aria-hidden",
        ],
      });
      for (let set = root.closest("fieldset"); set; set = set.parentElement?.closest("fieldset")) {
        observer.observe(set, { attributeFilter: ["disabled"] });
      }
      signal.addEventListener("abort", () => observer.disconnect(), { once: true });
    }
    // The label, the application or the browser gives it the focus.
    nativeInput.addEventListener("focus", () => move(hourInput), { signal });
    root.addEventListener(
      "click",
      (event) => {
        const target = event.target instanceof Element ? event.target : null;
        const label = target?.closest("label");
        if (!label || label.control !== nativeInput) return;
        // On a phone the click of the label opens the browser's own picker.
        event.preventDefault();
        move(hourInput);
      },
      { signal }
    );
    nativeInput.addEventListener(
      "invalid",
      (event) => {
        if (quietChecks > 0) return;
        // Its bubble would point at nothing.
        event.preventDefault();
        showMessage();
        const first = Array.from(nativeInput.form?.elements ?? [nativeInput]).find(
          (el) => "validity" in el && el.willValidate && !el.validity.valid
        );
        if (first !== nativeInput) return;
        hourInput.focus();
        // The browser focuses a later control whose event was not stopped.
        setTimeout(() => {
          if (!signal.aborted && undoMessage) hourInput.focus();
        });
      },
      { signal }
    );

    root.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const periodBtn = target.closest("[data-sm-time-period]");
        if (periodBtn && !isDisabledEl(periodBtn)) {
          setPeriod(periodBtn.getAttribute("data-sm-time-period") === "pm");
        }
      },
      { signal }
    );

    follow();
  }
}

/**
 * Define all 25 registered Surface Light-DOM custom elements in the browser registry.
 */
export function defineSurfaceElements() {
  registerSurfaceElement("surface-button", SurfaceButtonElement);
  registerSurfaceElement("surface-text-field", SurfaceTextFieldElement);
  registerSurfaceElement("surface-card", SurfaceCardElement);
  registerSurfaceElement("surface-checkbox", SurfaceCheckboxElement);
  registerSurfaceElement("surface-dialog", SurfaceDialogElement);
  registerSurfaceElement("surface-menu", SurfaceMenuElement);
  registerSurfaceElement("surface-tabs", SurfaceTabsElement);
  registerSurfaceElement("surface-table", SurfaceTableElement);
  registerSurfaceElement("surface-drawer", SurfaceDrawerElement);
  registerSurfaceElement("surface-snackbar", SurfaceSnackbarElement);
  registerSurfaceElement("surface-icon-button", SurfaceIconButtonElement);
  registerSurfaceElement("surface-segmented-button", SurfaceSegmentedButtonElement);
  registerSurfaceElement("surface-button-group", SurfaceButtonGroupElement);
  registerSurfaceElement("surface-split-button", SurfaceSplitButtonElement);
  registerSurfaceElement("surface-fab-menu", SurfaceFabMenuElement);
  registerSurfaceElement("surface-slider", SurfaceSliderElement);
  registerSurfaceElement("surface-scroll-field", SurfaceScrollFieldElement);
  registerSurfaceElement("surface-search", SurfaceSearchElement);
  registerSurfaceElement("surface-sheet", SurfaceSheetElement);
  registerSurfaceElement("surface-carousel", SurfaceCarouselElement);
  registerSurfaceElement("surface-list", SurfaceListElement);
  registerSurfaceElement("surface-tooltip", SurfaceTooltipElement);
  registerSurfaceElement("surface-toolbar", SurfaceToolbarElement);
  registerSurfaceElement("surface-date-picker", SurfaceDatePickerElement);
  registerSurfaceElement("surface-time-picker", SurfaceTimePickerElement);
}

// Auto-define when loaded in a browser module graph.
defineSurfaceElements();
