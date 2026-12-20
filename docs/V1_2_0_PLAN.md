# Algraf 1.2.0 — Reasoning about graphics

Status: Implemented.

[Specification](V1_2_0_SPEC.md) · [Mathematical reference](ALGRAF_ALGEBRA.md)

## Must

Status: Implemented.

Keep the v1 grammar. Retain typed source positions through lowering. Implement
explanation, comparison, property verification, counterexample generation
and certified optimization in the native CLI with reusable library reports.
Separate conditional laws, measurements, counterexamples and unknown results.
Exercise the majority reversal and independently missing endpoint cases.

## Should

Status: Implemented.

Share glyph sizing and matching with the renderer. Support JSON reports,
explicit analytical requirements, reproducible witnesses and safe source output.
Check all gallery sources and keep the language and tooling guides aligned.

## Verification

- [CLI integration tests](../crates/algraf-cli/tests/reasoning.rs) check the
  status and exit code of each operation. They replay missing values, measure
  rendered SVG arcs, merge the counties, check key coverage and scale limits,
  and exercise optimization on complete and incomplete rows.
- All 195 gallery sources passed explanation, including individual chart
  selection for the four multi-chart documents. Seven single-chart programs
  simplified. In each case the original and simplified SVG bytes agreed.
- The [mathematical reference](ALGRAF_ALGEBRA.md) supplies editable
  election and measurement experiments. The demo build checks them against
  local WASM. The native CLI owns the reasoning commands.

## Deferred

No automatic inference of analytical intent, general theorem prover or global
optimum is promised. See the supported relations and proof boundaries in the spec.
