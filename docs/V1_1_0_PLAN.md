# Algraf 1.1.0 — One structural language

Status: Implemented in v1.1.0.

[Release specification](V1_1_0_SPEC.md) · [Language reference](ALGRAF_SPEC.md#39-structural-algebra-in-10) · [Mathematics](ALGRAF_ALGEBRA.md) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Previous release](V1_0_10_PLAN.md)

## Purpose

Make structural algebra the only interpretation of a chart. Preserve the
ability to draw the existing gallery while retiring the old interpretation
of band order, alternative domains, inferred groups and missing cells.
The 1.0.x plans record the earlier opt-in rollout.

## Must

Status: Implemented.

- Share the same source rules between standalone charts, multi-chart files,
  keyed glyphs, CLI, LSP, WASM and generated references. Reject 0.x pins.
  Accept features alone in a header. Keep SQL gated.
- Use explicit series and family keys. Support two-key grid placement,
  grouped histogram placement and tagged density color scales. Check stack,
  dodge and overlay against the same grouped bin counts.
- Migrate all 190 existing gallery sources. Preserve the canonical astronauts
  overlay with a CLI regression against its checked-in SVG. Add a
  [horizontal grouped example](../examples/horizontal_dodged_histogram.ag).
- Write a mathematical reference and compile its experiments into the existing
  algebra route. Update Tooling, the home page and Demos. Validate the runnable
  programs in the production build.

## Should

Status: Implemented.

- Use gallery source files directly for the astronauts and temperature demos.
  Link Tooling to the astronauts chart. Retain direct links to documentation
  and demos on GitHub Pages.
- Let readers compare expressions without losing edits, change CSV data
  and reset each experiment. Support narrow screens and chapter navigation.

## Verification

- Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  and `cargo test --workspace`. Include the CLI snapshot, syntax diagnostics,
  analysis, renderer, editor and WASM tests.
- Run `./examples/generate.sh` and compare against 1.0.10. Two existing
  renderings intentionally change. The ribbon names its range axis and
  the temperature histograms compare noon readings in separate city panels.
  The other 188 programs retain their checked-in output.
- Run `npm run build` in `demo` with the Pages base path. The build renders
  21 mathematical programs, 16 other live lessons and 10 demo presets.
  Check editor packages, create the VSIX and verify direct routes in a browser.

## Deferred

Browser package publication is independent of the workspace release.
The formatter preserves source structure. Automated chart migration,
a placement alias and higher-dimensional drawing remain outside this release.
