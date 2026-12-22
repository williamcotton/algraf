# Algraf 1.4.11 — Resolved execution counts

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Centralize integer conversion for bin, grid, density and contour requests. Status: Implemented.
- Preserve authored values and verify explicit and lowered rounding. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

New resource limits require a separate decision.

## Verification

The [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch) passed with
1,132 workspace tests. The demo build passed. Rendering both explicit
Bin and lowered Histogram through the compiled WASM matched 2.49 to 2,
2.5 to 3 and an unrepresentable 1e40 to the default of 30. The last case
deliberately avoids a saturated platform index. This is a fallback for
unrepresentable counts. Very large representable counts can still be costly.
