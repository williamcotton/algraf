import { defineConfig } from "vite";
import { algebraPlugin } from "./scripts/algebra.mjs";
import react from "@vitejs/plugin-react";

const base = process.env.VITE_BASE_PATH ?? "/";

export default defineConfig({
  base,
  server: { fs: { allow: [".", "../examples"] } },
  plugins: [react(), algebraPlugin()],
  resolve: {
    alias: {
      path: new URL("./src/pathBrowser.ts", import.meta.url).pathname,
    },
    dedupe: [
      "monaco-editor",
      "monaco-editor-textmate",
      "monaco-textmate",
      "onigasm",
      "react",
      "react-dom",
    ],
  },
});
