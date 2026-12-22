# Algraf 1.4.13 — Bin, cut and summary analysis

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Isolate bin and cut analysis while sharing interval parsing and conflict checks with lowered histograms. Status: Implemented.
- Keep grouped summary schemas and reducer diagnostics together. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

Grid transforms follow in the next patch.

## Verification

The [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch) passed, including
1,132 workspace tests. Compared with the preceding release using `algraf ir
--json` and `algraf render` on 200 gallery programs, plus `algraf check --json`
on 15 malformed or invalid inputs. All matched, including the four programs
with multiple charts. Only the new inherited-theme SVG differed from v1.4.0,
as intended in [the first patch](V1_4_1_PLAN.md).
