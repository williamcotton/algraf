# Algraf 1.4.9 — Statistical call consistency

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Derive kind from typed options in explicit and lowered calls. Status: Implemented.
- Use the effective kind for explanation, IR reporting and hover. Status: Implemented.
- Test stale compatibility fields and direct boxplot rendering. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

Removal of public fields and variants requires a separate compatibility decision.
