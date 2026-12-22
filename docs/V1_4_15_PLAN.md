# Algraf 1.4.15 — Interval and path analysis

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Isolate interval constructors, orientation, caps and widths. Status: Implemented.
- Isolate step, jitter, vector and curve analysis while preserving pass-through columns. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

Keep the other transform families in the dispatcher until their behavior or ownership changes.

The demo build passed. Both cold and repeated signature help and
fractional binning passed in the rebuilt WASM. Passing two geometry columns
to `Smooth` and `StepVertices` preserved the full diagnostic JSON against
1.4.14 and 1.4.0, including both offending spans.

## Verification

The [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch) passed, including
1,132 workspace tests. Compared with the preceding release using `algraf ir
--json` and `algraf render` on 200 gallery programs, plus `algraf check --json`
on 15 malformed or invalid inputs. All matched, including the four programs
with multiple charts. Only the new inherited-theme SVG differed from v1.4.0,
as intended in [the first patch](V1_4_1_PLAN.md).
