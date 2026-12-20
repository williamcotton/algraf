# algraf-wasm

Browser runtime loader and structural TypeScript ABI types for Algraf.

The package includes the Algraf 1.3.0 compiler in `dist/algraf.wasm`, along
with `dist/index.mjs`, `dist/index.cjs` and `dist/index.d.ts`. If you serve
the binary yourself, copy it to the host's public assets on each upgrade
and pass its URL explicitly.

```ts
import { loadAlgrafRuntime } from "algraf-wasm";

const runtime = await loadAlgrafRuntime({ wasmUrl: "/wasm/algraf.wasm" });
```

## Offline discovery

Use the same read-only catalog as `algraf describe`. A search returns
summaries. A runnable example includes the source and data for `render`.

```ts
type Search = { items: Array<{ id: string; summary: string }> };
type Example = { topic: { example: { source: string; files: Record<string, string> } } };

const hits = runtime.editorService<Search>("", {}, {
  kind: "describe", search: "pie charts on a map", limit: 5,
});
console.log(hits.result.items);

const page = runtime.editorService<Example>("", {}, {
  kind: "describe", topic: "examples.election",
});
const { source, files } = page.result.topic.example;
const chart = runtime.render(source, files);
```

## Rendering and inspection

`runtime.render(source, files, variables)` accepts an optional third argument
for invocation-time `$name` and `${name}` source-fragment variables.

`runtime.ast(source, variables)` parses source without loading data or rendering
and returns the same lossless parse-tree JSON shape as `algraf ast --json`:

```ts
const parsed = runtime.ast(source);
console.log(parsed.ast?.node);
```

`runtime.languageReference(options?)` returns Algraf reference Markdown embedded
in the WASM binary. With no options it returns the full composed reference for
compatibility with `0.86.x`; pass `part` to request only the language or
tooling source template:

```ts
const full = runtime.languageReference();
const languageOnly = runtime.languageReference({ part: "language" });
const toolingOnly = runtime.languageReference({ part: "tooling" });

console.log(full.version, full.part, full.sources);
console.log(languageOnly.markdown);
```

The language-only reference omits CLI commands, package usage, and agent setup
sections. It is intended for source-inspection tools and small LLM context
windows that only need syntax, declarations, geometries, properties, scales,
guides, enum values, data-source forms, and rendering semantics.

For package-surface validation, run `npm run build:wasm` and
`npm pack --dry-run`; the generated tarball includes the JavaScript entrypoints,
TypeScript declarations, and `dist/algraf.wasm`.
