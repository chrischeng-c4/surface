# 0007: `surface-elements.js` follows the changes of a host

Status: Accepted (decided by the owner 2026-12-24)
Date: 2026-12-24
Issue: #577

A host may change an element in place after the script started. The script then
brings the control to the same state that a user action gives. The rules
for each component are in
[the spec](../material-web.md#changes-of-a-host-issue-577).

## Context

- With [decision 0006](0006-live-bindings-in-html-components.md) a host writes
  attributes, single classes and the properties `value` and `checked`. Other
  applications write the same without the live options.
- Before, the script read most of this only at the start and after a user action.
- A written `open` shows a `<dialog>`, but the browser does not make it modal.
  Only `showModal()` does.

## Decision

1. **Two dialogs stack.** The one written last is on top, also when both are
   written in the same task. A dialog inside another one goes above it. Escape
   closes only the top one. If the lower one closes first, the focus later goes
   to the control that opened the lower one.
2. **A written `open` becomes modal.** The dialog or modal sheet gets the scrim,
   the focus, Escape and the page lock that a trigger gives. An explicit `show()`
   stays in place, as before.
3. **The last change wins,** whoever made it. The host hears the user through
   `close`, `input` and `change`. A host that ignores them must go to `false`
   and back to open a dialog again.
4. **A standard sheet that a host closes fires `close` once.** A snackbar fires
   none when the host hides it.
5. **The focus does not move into a menu that a host shows.** The class,
   `aria-expanded` and the position follow.

A host change never fires `input` or `change`.

### The change of the look in point 2

A page whose application writes `open` after the start looks different: the page
behind gets dark. So the owner decided with a board. It is
`project/html-app-opens-dialog.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-24.

## Alternatives

| Option | Why not |
| --- | --- |
| The second dialog closes the first | A question over a form, such as "Discard changes?", loses the form. |
| The second dialog waits | The host says "open", and the user sees nothing. |
| `show()` becomes modal too | It changes pages that asked for a dialog in place. |
| The host always wins | A host that ignores `close` has a dialog that the user cannot close. |
| The snackbar fires `close` too | A page that shows its next message on `close` skips one. |
| The first item of a menu gets the focus | A page that shows a menu by script today loses its focus. |

## Consequences

- One observer sees the writes to all dialogs. The browser calls separate
  observers in the order in which they were made, not in the order of the
  writes. The last one written would then not always be on top.
- The script knows its own writes, so it does not answer them and loop.
- A property write, `show()` and `close()` send no record. The script puts an
  object between that one element and its prototype, and removes it when the
  element leaves the page. It sets no property on the element itself: React leaves
  its own one out then, and hears each change of the user twice.
- A modal in a hidden place would lock the page, and nobody would see it. So it
  waits for its place, and closes when its place is hidden. This also holds for a
  dialog that the server rendered open in a hidden place. Before, it locked the
  page at the start.
- A dialog in a dialog closes with it. Else the inner one would lock the page,
  and nobody would see it.
- HTML that never changes, and a host without live options, work as before.
- An observer ends with its element. A removed element leaves no listener and no
  modal layer.
