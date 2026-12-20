---
name: algraf
description: Create, inspect, verify and render data visualizations with the Algraf compiler. Use for .ag charts, graphical encodings and Algraf diagnostics.
---

# Algraf

A chart contains spaces. Algebraic expressions construct positions from
data, geometries draw them, and glyphs embed charts within charts.

Use the installed compiler as the language reference. Start with a narrow
query and follow related topics as needed.

```sh
algraf describe
algraf describe --search "pie charts on a map"
algraf describe algebra.choice
algraf describe examples.election --write election-demo
```

Inspect the data and its units. Write a `.ag` file beginning with `Chart`.
Check column names and inferred types, then inspect how many observations
each row contributes. Ask `algraf describe verification` which requirements
match the analytical question.

```sh
algraf schema chart.ag --json
algraf check chart.ag
algraf explain chart.ag
algraf verify chart.ag --require dimensions=2
algraf render chart.ag --output chart.svg
```

Choose requirements for the actual task. Read the premises of conditional
results. Use `algraf describe E1101` with the reported code to diagnose a
failure. Compare alternatives with `algraf counterexample a.ag b.ag`.
Equal pictures can hide different missing-value behavior. Inspect the
rendered image and check that the encoding conveys the intended quantity.
