# Material Symbols path data

The built-in icons of `surface_material::MaterialSymbol` come from
[google/material-design-icons](https://github.com/google/material-design-icons)
at commit `10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7`. Copyright Google LLC.
The path data uses the [Apache License 2.0](LICENSE-APACHE).

- The source files are the Material Symbols Outlined SVG files at 24 px,
  weight 400 and grade 0: `symbols/web/<name>/materialsymbolsoutlined/<name>_24px.svg`
  and its filled form `<name>_fill1_24px.svg`.
- [sources.json](sources.json) lists the SHA-256 of each source file.
- The [import script](../../scripts/import-material-symbols.py) holds the
  list of names. It copies the `d` attribute of each file, unchanged, into
  `crates/surface-material/src/material_symbols/data.rs` (the enum of the
  canvas crate) and `crates/surface-material-tokens/src/symbols/data.rs` (one
  constant for each symbol, see
  [decision 0009](../../docs/decisions/0009-icons-as-constants.md)). A filled
  file that equals its outlined file is stored once.
- Surface does not ship the SVG files or the Material Symbols font. It
  turns each path into a polygon when an app first uses the icon.

## Reproduce

Run from the Surface root with Python 3.10 or newer and rustfmt. The first
run downloads the pinned files into the scratch directory.

```sh
scratch=$(mktemp -d /tmp/surface-material-symbols.XXXXXXXX)
python3 -B scripts/import-material-symbols.py \
  --workdir "$scratch" --output "$scratch/data.rs" \
  --tokens-output "$scratch/tokens.rs"
cmp "$scratch/data.rs" crates/surface-material/src/material_symbols/data.rs
cmp "$scratch/tokens.rs" crates/surface-material-tokens/src/symbols/data.rs
```

## Add a symbol

Add its Material Symbols name to `SYMBOLS` in the import script. Keep the
list sorted. A symbol with a direction goes into `MIRRORED` too. Then run the
script with `--update-pins` and write the outputs to the two `data.rs` files
above. Each source file must
use the view box `0 -960 960 960` and hold one path. The crate tests check
that each path fits in one icon and fills the same with the even-odd rule
as with the non-zero rule.
