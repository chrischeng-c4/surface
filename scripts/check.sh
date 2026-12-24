#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS=2
cap cargo xtask provenance
cap cargo xtask coverage
cap cargo fmt --all --check
cap cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cap cargo test --locked --workspace --all-features
# The same text stack without the bundled fonts (`bundled-fonts` off).
cap cargo clippy --locked -p surface-wgpu -p surface-platform --no-default-features --all-targets -- -D warnings
cap cargo test --locked -p surface-wgpu -p surface-platform --no-default-features
cap cargo check --locked --target wasm32-unknown-unknown -p surface-showcase --no-default-features --lib
cap cargo check --locked --target wasm32-unknown-unknown -p surface-showcase -p surface-material-gallery --all-features --lib
cap cargo check --locked --target wasm32-unknown-unknown -p surface-docs-site --lib
# Jet builds ui-runtime for wasm32 with and without `debug`. The consumer
# contract test pins the surface and ui-runtime API that Jet and Core use.
cap cargo check --locked --target wasm32-unknown-unknown -p ui-runtime --all-features --lib --test consumer_contract
cap cargo check --locked --target wasm32-unknown-unknown -p ui-runtime --no-default-features --lib --test consumer_contract
cap cargo check --locked --target wasm32-unknown-unknown -p surface-element --lib
# The browser driver of the probes, with a stand-in for Chrome (issues #595,
# #603 and #608).
if command -v node >/dev/null; then
  node --test scripts/lib/cdp.test.mjs scripts/lib/docs-site-probe.test.mjs scripts/lib/stopped.test.mjs
else
  echo "cdp.test, docs-site-probe.test, stopped.test: did not run (no node)"
fi
# Browser checks for surface-elements.js and the HTML slider, wavy progress and
# time input (issue #446), and the HTML computed style check (issue #505).
# Needs Chrome: set CHROME, or install the macOS app.
chrome="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
if [ -x "$chrome" ]; then
  CHROME="$chrome" node scripts/elements-js-probe.mjs
  # The small copies (issue #569).
  CHROME="$chrome" node scripts/small-assets-probe.mjs
  CHROME="$chrome" node scripts/elements-js-probe.mjs \
    crates/surface-material-html/assets/js/surface-elements.min.js \
    crates/surface-material-html/assets/css/surface-material.min.css
  CHROME="$chrome" node --test scripts/material-style-probe.test.mjs
  cap cargo run --locked -p surface-material-html --example style_check -- artifacts/material-style
  # Two steps, each inside the time limit of one run of the runner.
  CHROME="$chrome" node scripts/material-style-probe.mjs artifacts/material-style --skip-family forced-colors
  cap cargo run --locked -p surface-material-html --example style_check -- artifacts/material-style-forced-colors
  CHROME="$chrome" node scripts/material-style-probe.mjs artifacts/material-style-forced-colors --family forced-colors
else
  echo "elements-js-probe: did not run (no Chrome; set CHROME)"
  echo "material-style-probe: did not run (no Chrome; set CHROME)"
fi
