# 0009: A symbol carries its own paths

Status: Proposed (the owner accepts it with the merge)
Date: 2026-12-25
Issue: #640

`surface_material_tokens::MaterialSymbol` is a small `Copy` type that points to
the data of one icon: its name, its two paths and its direction. Each of the 109
symbols is an associated constant, such as `MaterialSymbol::Add`.

## Context

- `MaterialSymbol` was an enum. A path came from a table that the program
  indexes when it runs, so a WebAssembly file held the paths of all symbols,
  outlined and filled.
- Weave measured about 40 KB of the 370 KB file of one page (27,401 bytes
  outlined, 12,514 bytes filled), 9.6 KB of it with Brotli
  ([ADR 0035](https://github.com/chrischeng-c4/weave/pull/221)).
- The compiler puts the data of a constant into a program only when the program
  uses that constant.

## Decision

1. **One constant for each symbol.** `MaterialSymbol` holds one reference to
   the data of its icon, so it has the size of a reference. A file holds the
   data of the constants that its code uses, and no other.
2. **The data says the direction.** `mirrors_in_rtl` replaces the `match` over
   symbols in `surface-material-html`. A `match` that lists symbols would bring
   the data of each one into every page with an icon.
3. **The traits stay.** `Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`, `Hash`,
   `PartialOrd` and `Ord`. A constant can be a pattern in `match` and
   `matches!`, with two limits: not in a `const` context, because the pattern
   compares strings, and not against a reference. A pattern compares the data
   field by field, so each arm brings both paths of its symbol into the program.
   The order is the order of the names, as before, and `Debug` writes the name
   of the constant, such as `ArrowBack`.
4. **The lists stay, and who uses one pays for it.** `MaterialSymbol::ALL`,
   `MaterialSymbol::from_name` and the tables `symbols::OUTLINED` and
   `symbols::FILLED` bring the paths that they can reach: `ALL` and
   `from_name` bring all 109 icons with both paths.
5. **A symbol brings both its paths.** A page with `MaterialSymbol::Favorite`
   holds the filled path too, also when it draws only the outlined one. Of the
   109 symbols, 60 have a filled path of their own; these have 209 bytes on
   average. Two types, one for each form, would break
   `IconSource::SymbolFilled(MaterialSymbol::..)`.
6. **A component that only draws an outlined icon takes the outlined path
   alone,** where the symbol has a filled path of its own: the four icons of a
   banner and the icons of the date picker's toggles. Such an icon is taken as
   `IconSource::Path`, which has no direction; none of these mirrors.

## Code that changes

| Before | Now |
| --- | --- |
| `use MaterialSymbol::Add;` or `use MaterialSymbol::*;` | A constant of a type cannot be imported. Write `MaterialSymbol::Add`, or `use surface_material_tokens::MaterialSymbol as S;` and `S::Add` |
| `symbol as usize`, `as u8`, `as i32` or another cast | `symbol.index()`, then cast the `usize` |
| `match` or `matches!` in a `const fn` or the value of a `const` (error E0658) | Compare the index: `const ADD: usize = MaterialSymbol::Add.index();` and `match symbol.index() { ADD => .. }` |
| `match` or `matches!` on a `&MaterialSymbol`, as in `ALL.iter().filter(\|s\| matches!(s, MaterialSymbol::Add))` | A constant pattern does not look through a reference. Match the value: `matches!(*s, MaterialSymbol::Add)` |
| The same on an `Option<&MaterialSymbol>`, as in `matches!(found, Some(MaterialSymbol::Add))` | `matches!(found.copied(), Some(MaterialSymbol::Add))` |
| `std::mem::discriminant(&symbol)` | A lint that is deny by default refuses it: the type is not an enum. Use `symbol.index()` |
| `size_of::<MaterialSymbol>()` is 1 | It is the size of a reference |

`MaterialSymbol::Add`, a `match` on a value with a wildcard arm (needed before, too,
because the enum was `#[non_exhaustive]`), `icon_node`, `IconSource::Symbol`,
`IconSource::SymbolFilled`, `IconSource::custom_path`, `name`, `from_name` and
`ALL` compile as before.

An application that picks an icon at run time lists the icons that it can pick,
and brings only these:

```rust
const CHOICES: [MaterialSymbol; 2] = [MaterialSymbol::Home, MaterialSymbol::Search];
let picked = CHOICES.into_iter().find(|symbol| symbol.name() == name);
```

## A `match` of the application

A `match` on a symbol at run time holds the data of each symbol in its arms.
Measured with rustc 1.96.1 and the `wasm-release` profile: a module with a
`match` on an unknown symbol with arms for `Favorite` and `Home` held the
outlined and the filled path of both. The same `match` on `symbol.index()` held
no path. Where the size counts, compare the index.

## The canvas crate

`surface_material::MaterialSymbol` is an enum of its own, and its `icon()` and
`filled()` index the same kind of table. So a canvas application keeps all
paths too. This change does not touch it; it needs its own cache design and has
its own issue.

## Alternatives

- **A Cargo feature for each icon.** The application would keep a list by hand,
  and the features of all crates add up.
- **A value with the name and the paths in it.** No reference to follow, but
  each option struct with an icon would grow by several words.
- **Keep the enum and pass `IconSource::custom_path(symbol.outlined_path())`.**
  Each application would have to change, the filled form and the direction
  would be lost, and the components' own icons would still use the table.

## Test

`crates/surface-material-html/tests/size_640.rs` builds small WebAssembly
modules and looks for the paths in them: one button with one icon holds the path
of that icon and of no other.
