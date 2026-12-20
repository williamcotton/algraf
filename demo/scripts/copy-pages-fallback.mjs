import { copyFile, mkdir, stat } from "node:fs/promises";

const distUrl = new URL("../dist/", import.meta.url);
const indexUrl = new URL("index.html", distUrl);
const fallbackUrl = new URL("404.html", distUrl);

await stat(indexUrl);
await copyFile(indexUrl, fallbackUrl);

// Shared routes should also work as direct Pages requests.
for (const route of ["docs", "docs/algebra", "docs/bars", "docs/facets", "docs/glyphs", "docs/stats", "docs/theming", "docs/tooling", "demos"]) {
  const directory = new URL(route + "/", distUrl);
  await mkdir(directory, { recursive: true });
  await copyFile(indexUrl, new URL("index.html", directory));
}

console.log("Copied dist/index.html to dist/404.html for static route fallback.");
