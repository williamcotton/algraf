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
const chapters = readAlgebraGuide();
for (const chapter of chapters) {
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
  const { lessons: operators, lessonExample, measurementFiles } = await server.ssrLoadModule("/src/pages/docs/algebraLessons.ts");
  assert.deepEqual(operators.map(lesson => lesson.symbol), ["*", "+", "..", "->", "by", "/"]);
  let selections = 0;
  for (const lesson of operators) {
    assert.ok(lesson.variations.length >= 2);
    for (const variation of lesson.variations) {
      for (const key of new Set(lesson.table.rows.map(row => row[0]))) {
        const { source, files, trace, step } = lessonExample(lesson, variation, key);
        const name = lesson.name + " / " + variation.label + " / " + key;
        const result = render(name, source, files);
        assert.deepEqual(result.diagnostics, [], name);
        assert.ok(trace.includes(key), name);
        assert.equal(Boolean(step), variation.expression.includes(lesson.symbol), name);
        assert.match(result.svg, /#126a60/, name);
        assert.match(result.svg, /#a7b7c2/, name);
        if (lesson.symbol === "+") {
          const marks = JSON.parse(result.sidecar).marks;
          assert.equal(marks.length, 8);
          const positions = new Set(marks.map(mark => [mark.x_px, mark.y_px].join()));
          assert.equal(positions.size, variation.expression.includes("high") ? 8 : 4);
        }
        selections++;
      }
    }
  }

  // Removing the first follow-up must leave every other dot at the same
  // pixel. Retraining either axis would obscure the difference in validity.
  const paired = chapters.find(chapter => chapter.id === "when-identical-charts-disagree");
  const positions = missing => paired.examples.map(({ label, source }) => {
    const result = render(label, source, measurementFiles(paired.files, missing));
    return JSON.parse(result.sidecar).marks.map(mark => [mark.x_px, mark.y_px]);
  });
  const [independent, connected] = positions(false);
  assert.equal(independent.length, 6);
  assert.deepEqual(independent, connected);
  const [five, four] = positions(true);
  assert.deepEqual(five, [independent[0], ...independent.slice(2)]);
  assert.deepEqual(four, connected.slice(2));
  console.log(`Checked ${selections} operator selections and the 6/6 to 5/4 point comparison.`);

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
