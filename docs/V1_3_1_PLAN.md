# Algraf 1.3.1 — Documentation and discovery

Status: Implemented.

Help readers find a chart, understand its semantics and run it without
having to trace the history of each feature.

## Must

Status: Implemented.

- Organize the README, example gallery and browser guides around current
  workflows. Keep release history, compatibility rules and migration advice
  in their own sections of the [specification](ALGRAF_SPEC.md).
- Use the same descriptions in the registry, editor help, offline discovery
  and generated language references. Preserve the runnable examples.

## Should

Status: Implemented.

Keep the algebra demo runtime loaded while switching examples. Improve math
rendering and link styles. Allow the website to deploy independently of tags.

## Validation

Check local documentation links and example sources. Run the Rust suite,
exercise the generated references and discovery bundles, build the demo
and package the editor extension.

## Deferred

[Layout algebra](LAYOUT_ALGEBRA.md) is a design exploration. This patch
does not add chart syntax or change the meaning of existing charts.
