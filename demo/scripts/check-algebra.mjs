import { readFile } from "node:fs/promises";
import { strict as assert } from "node:assert";
import { createServer } from "vite";
import { loadAlgrafRuntime } from "algraf-wasm";
import { readAlgebraGuide } from "./algebra.mjs";

const publicDir = new URL("../public/", import.meta.url);
const wasmUrl = new URL("wasm/algraf.wasm", publicDir);
const runtime = await loadAlgrafRuntime({
  wasmUrl,
  fetcher: async () => new Response(await readFile(wasmUrl)),
});

function render(name, source, files) {
  const result = runtime.render(source, files);
  assert.equal(result.error, null, name + " " + result.error);
  assert.deepEqual(result.diagnostics.filter((d) => d.severity === "error"), [], name);
  assert.match(result.svg, /algraf-geom-/, name);
  return result;
}

function describe(request) {
  const { result, diagnostics, error } = runtime.editorService("", {}, { kind: "describe", ...request });
  assert.equal(error, null);
  assert.deepEqual(diagnostics, []);
  assert.equal(result.error, undefined);
  return result;
}
const matches = describe({ search: "pie charts on a map" });
assert.equal(matches.items[0].id, "examples.election");
const examples = describe({ topic: "examples" }).items;
assert.ok(examples.length > 0);
for (const { id } of examples) {
  const { source, files } = describe({ topic: id }).topic.example;
  render(id, source, files);
}
console.log(`Rendered ${examples.length} discovery bundles from local WASM.`);

let count = 0;
for (const chapter of readAlgebraGuide()) {
  // KaTeX cannot report errors for math that the Markdown lexer skipped.
  for (const html of [chapter.before, chapter.after]) {
    const raw = html.match(/\$\$|\$[^$\n]+\$/);
    if (raw) assert.fail(`Unrendered math in ${chapter.title}: ${raw[0]}`);
  }
  for (const example of chapter.examples) {
    const name = chapter.id + " / " + example.label;
    const result = render(name, example.source, chapter.files);
    assert.deepEqual(result.diagnostics, [], name);
    count++;
  }
}
assert(count > 0, "The algebra guide needs live examples");

// Load the actual TSX, raw source imports and asset URLs through Vite so
// this check exercises the same programs as the browser.
const server = await createServer({
  base: "/",
  server: { middlewareMode: true, hmr: false },
  appType: "custom",
  optimizeDeps: { noDiscovery: true },
});
try {
  const { DOC_TOPICS } = await server.ssrLoadModule("/src/pages/docs/content.tsx");
  const { CHART_PRESETS, DATASETS } = await server.ssrLoadModule("/src/pages/presets.ts");
  let lessons = 0;
  for (const topic of DOC_TOPICS) {
    for (const { example } of topic.sections) {
      if (!example) continue;
      const files = { ...example.files };
      for (const [filename, path] of Object.entries(example.assets ?? {})) {
        files[filename] = await readFile(new URL(path, publicDir), "utf8");
      }
      render(example.id, example.source, files);
      lessons++;
    }
  }
  for (const preset of CHART_PRESETS) {
    const dataset = DATASETS[preset.dataset];
    const files = {};
    for (const { file, url } of [dataset, ...(dataset.auxiliaryFiles ?? [])]) {
      const path = url.startsWith("/@fs/") ? url.slice("/@fs".length) : new URL(url.slice(1), publicDir);
      files[file] = await readFile(path, "utf8");
    }
    render(preset.id, preset.source, files);
  }
  console.log(`Rendered ${count} algebra programs, ${lessons} lessons and ${CHART_PRESETS.length} demos with local WASM.`);
} finally {
  await server.close();
}
