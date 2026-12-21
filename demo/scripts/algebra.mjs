import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Marked } from "marked";
import markedKatex from "marked-katex-extension";

export const guidePath = fileURLToPath(new URL("../../docs/ALGRAF_ALGEBRA.md", import.meta.url));

// Only the checked-in reference goes through this compiler. Edited source and
// CSV are passed straight to Algraf, never interpreted as Markdown or HTML.
export function readAlgebraGuide() {
  // Recognize inline math after a Markdown soft line break as well as a space.
  const md = new Marked(markedKatex({ nonStandard: true, throwOnError: true }));
  const tokens = md.lexer(readFileSync(guidePath, "utf8"));
  const chapters = [];
  let chapter;
  for (const token of tokens) {
    if (token.type === "heading" && token.depth === 2) {
      const id = token.text.toLowerCase().replace(/[^\w -]/g, "").replaceAll(" ", "-");
      if (chapters.some((entry) => entry.id === id)) throw new Error("Duplicate heading " + id);
      chapter = { id, title: token.text, before: [], after: [], files: {}, examples: [] };
      chapters.push(chapter);
    } else if (chapter) {
      if (token.type === "code" && token.lang?.startsWith("csv ")) {
        chapter.files[token.lang.slice(4)] = token.text + "\n";
      } else if (token.type === "code" && token.lang === "ag") {
        const label = token.text.match(/^\/\/ (.+)\n/)?.[1];
        if (!label) throw new Error("Missing example label in " + chapter.title);
        chapter.examples.push({ label, source: token.text + "\n" });
      } else {
        (chapter.examples.length ? chapter.after : chapter.before).push(token);
      }
    }
  }

  return chapters.map(({ before, after, ...chapter }) => ({
    ...chapter,
    before: md.parser(before),
    after: md.parser(after),
  }));
}

export function algebraPlugin() {
  const id = "virtual:algraf-algebra";
  return {
    name: "algraf-algebra",
    resolveId(source) {
      if (source === id) return "\0" + id;
    },
    // Markdown lives outside Vite's root. Reload the virtual module too,
    // otherwise a browser refresh can still serve the previous examples.
    handleHotUpdate({ file, server }) {
      if (file !== guidePath) return;
      const guide = server.moduleGraph.getModuleById("\0" + id);
      if (guide) return [guide];
    },
    load(source) {
      if (source !== "\0" + id) return;
      this.addWatchFile(guidePath);
      return "export default " + JSON.stringify(readAlgebraGuide());
    },
  };
}
