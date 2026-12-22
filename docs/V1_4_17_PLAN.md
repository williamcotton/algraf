# Algraf 1.4.17 — Coordinate and view validation

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Keep polar, projection, zoom and aspect checks with spatial mark restrictions. Status: Implemented.
- Retain the existing frame construction and scope ordering. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

Changes to legal coordinate combinations require their own specification.

## Verification

The [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch) passed, including
1,132 workspace tests. Compared with the preceding release using `algraf ir
--json` and `algraf render` on 200 gallery programs, plus `algraf check --json`
on 15 malformed or invalid inputs. All matched, including the four programs
with multiple charts. Only the new inherited-theme SVG differed from v1.4.0,
as intended in [the first patch](V1_4_1_PLAN.md).
