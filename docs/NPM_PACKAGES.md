# Algraf browser packages

[`algraf-wasm`](../packages/wasm) ships the compiler binary, loader and
TypeScript declarations. [`algraf-editor`](../editors/monaco) ships the
Monaco and React integration and the TextMate grammar. GitHub releases and
Pages deployments run separately from npm publication.

## Install in a browser app

Check the editor’s optional runtime peer before choosing versions. Installing
with `--save-exact` records the resolved versions in the app manifest.

```sh
npm view algraf-editor@latest peerDependencies.algraf-wasm
npm install --save-exact algraf-wasm@latest algraf-editor@latest
```

Use the package-local binary or copy `node_modules/algraf-wasm/dist/algraf.wasm`
to your public assets on each build. The Algraf demo instead builds its WASM
from Rust in the checkout. The binary determines which language features
are available. Check its version when diagnosing an old deployment.

```ts
import { loadAlgrafRuntime } from "algraf-wasm";

const runtime = await loadAlgrafRuntime({ wasmUrl: "/wasm/algraf.wasm" });
console.log(runtime.languageReference().version);
```

Vite apps also supply the Monaco worker factory and Onigasm WASM URL through
[the editor’s `setupOptions`](../editors/monaco/README.md).

## Prepare a release

Run these checks from the Algraf repository root before editing the package
manifests. Check which versions of each package are already on npm. A
[published name and version cannot be reused](https://docs.npmjs.com/cli/v11/commands/npm-publish/).

```sh
npm whoami
npm view algraf-wasm versions --json
npm view algraf-editor versions --json
```

Update both package manifests and lockfiles for the intended release.
Set the editor’s `algraf-wasm` peer to the compatible runtime version.
Keep app dependencies on published versions until the new packages are available.

```sh
(cd packages/wasm && npm ci && npm pack --dry-run && npm run pack:local)
(cd editors/monaco && npm ci && npm pack --dry-run && npm run pack:local)
```

Inspect each file list for JavaScript entry points and declarations. Check for
`dist/algraf.wasm` in the runtime and both JSON assets in the editor. Install
the two tarballs together in a test app. Type-check, build, and exercise
rendering, editor help and `describe` with the packaged binary.

## Publish the tested files

Publish the runtime first. Complete any verification in npm’s own prompt.
If a step fails, check which versions are already live before retrying.

```sh
wasm=$(node -p "require('./packages/wasm/package.json').version")
editor=$(node -p "require('./editors/monaco/package.json').version")
npm publish "./artifacts/algraf-wasm-$wasm.tgz" --access public &&
  npm view "algraf-wasm@$wasm" version &&
  npm publish "./artifacts/algraf-editor-$editor.tgz" --access public &&
  npm view "algraf-editor@$editor" version
```

After both versions resolve, update the consuming apps and their lockfiles.
Rebuild the apps so they serve the new compiler. Keep generated `dist/`
directories, tarballs and copied binaries out of Git.
