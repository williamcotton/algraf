# Algraf 1.0 work plan 10 — Compatibility and release verification

Status: Planned. Sequencing guidance for the 1.0 target.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_9_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-v1-design-targets)

## Purpose

Decide whether 1.0 can be shipped on evidence from the entire pipeline.
Use the same saved fixtures for source compatibility, mathematical
invariants, performance and rendering.

**Entry condition** — Collect evidence from plan 0 onward. Close only when plans 0–9 have test results and outstanding decisions are recorded.

**Affected boundaries** — All workspace crates, browser and editor hosts, templates, examples, README, spec and release metadata. See architecture §§4 and 8.

## Must

Status: Planned.

- Keep unversioned and supported 0.x programs on their established meanings
  during migration. Review any correctness-driven output or diagnostic
  differences by fixture. Require explicit opt-in before a valid chart can
  silently change band direction, mark multiplicity or series membership.
- Update CLI AST/IR, diagnostics, LSP, editor services, WASM, editor assets,
  examples, README and split reference templates in the same promotion as
  each implemented surface. Pin byte spans and UTF-16 ranges. Keep browser
  builds independent of native data engines.
- Exit when the migration table, diagnostics, parity tests and visual
  review are complete, all Must statuses cite evidence, and no unimplemented
  syntax is advertised by help, completion or generated references.
- Maintain a table of old input, new form, expected difference and
  migration advice. Retain reproducible failing seeds. Review and
  resolve every provisional rule in §39, including optional features.
- Audit public Rust types, diagnostic codes, JSON outputs and ABI versions
  separately from the source header and npm publication. Confirm
  version stamps only for the actual release.

## Should

Status: Proposed.

Measure many small partitions, a high-cardinality blend, nested glyphs and
shared-domain planning. Record row visits, plan counts and peak allocation
alongside elapsed time. Add paired tutorial examples for the weather and
city cases once their surfaces ship.

## Acceptance tests

1. Run C1–C12 in the applicable modes plus the algebraic laws and
   counterexamples. Verify the complete earlier example corpus, including
   nested glyphs and native-only formats on supported hosts.
2. Run the workspace checks and standalone WASM build. Exercise the
   browser with virtual files and the native CLI with the same portable
   inputs. Verify unsupported native formats remain diagnosed in WASM.
3. Verify VS Code and Monaco assets, LSP diagnostics and previews,
   generated references, source maps, byte/UTF-16 spans and examples.
4. Compare repeated renders, SVG, metadata, draw-list and raster geometry
   and manually inspect changed PNGs. Report timing, scans and memory
   against plan 0. Review expansion and recursion limits.

## Stopping point and deferrals

Move implemented rules into their normative sections, mark deferred work
explicitly and update the release table only when the evidence agrees.
This plan does not publish npm packages, modify downstream projects or
create release tags.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
