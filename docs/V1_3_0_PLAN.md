# Algraf 1.3.0 — Offline language discovery

Status: Implemented.

[CLI contract](ALGRAF_SPEC.md#2212-describe-command) · [Reasoning](V1_2_0_SPEC.md)

## Must

Status: Implemented.

- Give `algraf describe` a short index, linked topic pages, deterministic
  intent search and structured JSON. Let people find a chart from its
  purpose, a familiar name, a mathematical operator or a diagnostic code.
- Share compiler and editor metadata, including explicit verification
  requirements, with the catalog. Ship working examples with their data.
- Install a compact project skill with `algraf init --skill` while keeping
  the full reference available. Protect existing files.
- Update the workspace and repository contribution guides. Test registry
  coverage, links, search quality, executable examples and installation.

## Should

Status: Implemented.

Use the same catalog in the browser tooling guide. Exercise the two-county
map and independently missing measurements end to end. Keep discovery
local, versioned, bounded and free of query logging.

## Validation

The CLI tests export all 18 example bundles in a temporary project, check and
render them, and reproduce the missing-pair counterexample. Registry tests
cover topic links, aliases, diagnostic titles and typed example fragments.
The demo build renders the same bundles in WebAssembly.

## Deferred

Benchmarking model behavior, telemetry collection and model training are
separate experiments. This release adds no new chart syntax.
