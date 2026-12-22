# Algraf 1.4.21 — Theme test organization and release index

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Keep theme analysis and rendering tests under their existing integration targets. Status: Implemented.
- Index current and historical release plans without moving them. Status: Implemented.
- Record the compatibility boundaries, intentional changes and verification results. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

Remaining representation and repository changes depend on the triggers in section 8 of the refactoring specification.

## Test discovery and packaging

The two integration binaries kept their original test sets. Ignoring the
new `themes::` module prefix, all 264 analysis tests and 215 render tests
matched 1.4.20. The move grouped 29 analysis tests and seven render tests.
One local run measured 0.12 to 0.11 seconds for analysis and 0.23 to 0.27
seconds for rendering. These observations do not establish a speed change.

The demo and VS Code extension packaged successfully. In the rebuilt
WASM the three new examples and treemap matched the native SVGs byte for
byte. Repeated editor calls and bin rounding checks passed. The plan index
links all 145 plans in place. The separately published npm dependencies
remain pinned to the verified registry versions.

## Verification

The [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch) passed, including
1,132 workspace tests. Compared with the preceding release using `algraf ir
--json` and `algraf render` on 200 gallery programs, plus `algraf check --json`
on 15 malformed or invalid inputs. All matched, including the four programs
with multiple charts. Only the new inherited-theme SVG differed from v1.4.0,
as intended in [the first patch](V1_4_1_PLAN.md).
