# 0006: Live bindings in the HTML components

Status: Accepted (decided by the owner 2026-12-24)
Date: 2026-12-24
Issue: #576

A reactive host can bind its signals to the options of an HTML component. The
trait `Host` of `surface-material-html` gets two methods with a default. The
tree types `Node`, `Element` and `Value` do not change.

## Context

A builder writes a tree of fixed values. In an island of Weave, a change of
`disabled` or `error` then needs a new tree. The browser loses the focus and the
scroll position with the old one.

These facts limit the design:

- An `impl Host` outside this repository must keep compiling. Stable Rust has no
  defaults for associated types.
- `Node` is not `#[non_exhaustive]`, and `weave-surface` matches all its
  variants.
- `Value` is `#[non_exhaustive]`, but a host that does not know a variant skips
  the attribute without an error.
- One option changes several places. An error changes a class, `aria-invalid`
  and the support text, and a disabled field shows no error.
- `surface-elements.js` adds and removes state classes itself.

## Decision

1. **`Live<T>` is a function that gives the current value.** It has no host
   parameter. A builder can combine two of them, and a signal framework sees
   each read.
2. **`Host::bind_element` gets an element and its bindings.** The element
   already holds the first values. The default returns the element as it is.
3. **`Host::bind_text` gets a live text.** The default writes the first text.
4. **`ElementBinding` names what changes:** an attribute, a flag, one class, or
   the property `value` or `checked`. A class is bound alone, so that a class of
   the script stays. `value` and `checked` are properties, because a browser
   ignores their attributes after the user edited the control.
5. **Each live option has a new setter**, such as `live_disabled`. The old
   fields and setters keep their types. A live option wins over the fixed one.
6. **A part that can appear later is written at once, with `hidden`.** This
   applies only to a component with live options.

## Alternatives

| Option | Why not |
| --- | --- |
| Live variants of `Value` | A host that does not know them loses the attribute without an error. On `wasm32` the tree types are no longer `Send`. |
| A live variant of `Node` | `weave-surface` does not compile (E0004). |
| Associated types for live values | Each `impl Host` breaks (E0046). Surface cannot combine values of an unknown type. |
| No hidden part | A live error has no place to appear in a field that starts without a message. |

## Consequences

- `Plain` and each old host write the first values as fixed HTML. HTML without
  live options does not change.
- After a reactive host took an element, Surface code cannot look inside it.
- On `wasm32` a `Live` value is not `Send`, because signals there are not. The
  option structs with a live option are then not `Send` either. On native they
  stay `Send` and `Sync`.
- `surface-elements.js` follows only a part of the changes of a host. The
  [list](../material-web.md#limits-until-issue-577) is in the spec, and the rest
  is #577. The counter of a text field has no binding, because the script owns
  its text and its classes.
