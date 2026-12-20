# algraf-editor

Monaco and React editor integration for Algraf 1.3.0. Pair it with the
matching `algraf-wasm` runtime to get the same operator help and offline
`describe` requests as the compiler. The grammar recognizes `Interval`,
`Arrow`, `..`, `->` and `by`.

The package owns editor wiring only: language registration, TextMate grammar
setup, the default light theme, marker conversion, Monaco providers, structural
editor-service runtime types, and a thin `<AlgrafEditor />` component. Hosts
keep runtime loading, render buttons, preview panels, routing, and application
state.

Published packages expose `dist/index.mjs`, `dist/index.cjs`, and
`dist/index.d.ts`, while static TextMate and language-configuration assets stay
available through package subpath exports. Use source mode during local
cross-repo development:

```ts
import { AlgrafEditor } from "algraf-editor";
import { loadAlgrafRuntime } from "algraf-wasm";
import EditorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";
import onigasmWasmUrl from "onigasm/lib/onigasm.wasm?url";

const runtime = await loadAlgrafRuntime({ wasmUrl: "/wasm/algraf.wasm" });

const setupOptions = {
  createEditorWorker: () => new EditorWorker(),
  onigasmWasmUrl,
};
```

The editor package keeps Vite-specific `?worker` and `?url` imports out of its
published `dist/` entrypoints. Vite hosts should import those assets in the app
and pass them through `setupOptions`; other bundlers can provide equivalent
worker factories and asset URLs.

Use packed mode before publishing by running `npm pack --dry-run` in
`packages/wasm` and `editors/monaco`, then inspecting the file lists for
`dist/`, declarations, README, package metadata, and editor assets.
