# Algraf 1.4.20 — Theme representation and public paths

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Give theme overrides, text styles and legend placement a focused IR module. Status: Implemented.
- Preserve public imports and clarify table and output schema documentation. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

Keep public fields and lexical font weights intact.

A standalone Rust client compiled and ran against the built library using both
`algraf_semantics::ThemeIr` and `algraf_semantics::ir::ThemeIr` with the same overrides.

## Verification

The [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch) passed, including
1,132 workspace tests. Compared with the preceding release using `algraf ir
--json` and `algraf render` on 200 gallery programs, plus `algraf check --json`
on 15 malformed or invalid inputs. All matched, including the four programs
with multiple charts. Only the new inherited-theme SVG differed from v1.4.0,
as intended in [the first patch](V1_4_1_PLAN.md).
