# 0007: `surface-elements.js` follows the changes of a host

Status: Accepted in part (decided by the owner 2026-12-24). Point 2 is open
Date: 2026-12-24
Issue: #577

A host may change an element in place after the script started. The script then
brings the control to the same state that a user action gives. Nothing of this
is implemented yet. The rules for each component are in
[the spec](../material-web.md#changes-of-a-host-issue-577-planned).

## Context

- With [decision 0006](0006-live-bindings-in-html-components.md) a host writes
  attributes, single classes and the properties `value` and `checked`. Other
  applications write the same without the live options.
- The script reads most of this only at the start and after a user action. The
  [list of limits](../material-web.md#limits-until-issue-577) names the gaps.
- A written `open` shows a `<dialog>`, but the browser does not make it modal.
  Only `showModal()` does.

## Decision

1. **Two dialogs stack.** The one written last is on top, also when both are
   written in the same task. A dialog inside another one goes above it. Escape
   closes only the top one. If the lower one closes first, the focus later goes
   to the control that opened the lower one.
2. **Open, waits for the owner: a written `open` becomes modal.** This is a
   proposal. The dialog or modal sheet gets the scrim, the focus, Escape and the
   page lock that a trigger gives today. An explicit `show()` stays in place, as
   today.
3. **The last change wins,** whoever made it. The host hears the user through
   `close`, `input` and `change`. A host that ignores them must go to `false`
   and back to open a dialog again.
4. **A standard sheet that a host closes fires `close` once.** A snackbar fires
   none when the host hides it.
5. **The focus does not move into a menu that a host shows.** The class,
   `aria-expanded` and the position follow.

A host change never fires `input` or `change`.

### What is open in point 2

A page whose application writes `open` after the start looks different with the
proposal: the page behind gets dark. So the owner decides with a board. It is
`project/html-app-opens-dialog.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
has not confirmed it yet. Tests and code start after that.

If the owner says no, points 1 and 2 need a new text. Dialogs that are not modal
have no stack and no Escape of their own.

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

- One observer for all dialogs must see the writes. The browser calls separate
  observers in the order in which they were made, not in the order of the
  writes. The last one written would then not always be on top.
- The script must know its own writes, or it would answer them and loop.
- HTML that never changes, and a host without live options, work as before.
- An observer ends with its element. A removed element leaves no listener and no
  modal layer.
