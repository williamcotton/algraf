import React from "react";
import { AlertCircle, CheckCircle2, Code2, LoaderCircle, Play } from "lucide-react";
import { AlgrafEditor, setupAlgrafMonaco } from "algraf-editor";
import { type AlgrafDiagnostic, type AlgrafRenderResult } from "algraf-wasm";

import { AlgrafChart } from "../../AlgrafChart";
import { algrafEditorSetupOptions } from "../../editorSetup";
import { publicAssetUrl } from "../../publicAssets";
import { type RuntimeState, useAlgrafRuntime } from "./useAlgrafRuntime";

// The editor creates its model from the initial value. Wait for shared setup
// so a switch during the grammar download uses the latest selection.
const ExampleEditor = React.lazy<typeof AlgrafEditor>(async () => {
  try {
    await setupAlgrafMonaco(algrafEditorSetupOptions);
    return { default: AlgrafEditor };
  } catch (err) {
    return { default: () => <div role="alert">Editor failed to load: {errorMessage(err)}</div> };
  }
});

export interface LiveExampleProps {
  id: string;
  // An experiment reuses one Monaco model across its named programs.
  modelId?: string;
  source: string;
  onEdit?: (source: string) => void;
  files: Record<string, string>;
  // Large bundled inputs (e.g. GeoJSON basemaps) are fetched from public assets
  // at render time instead of being inlined. Maps the filename referenced in the
  // source to its path under the demo's public directory.
  assets?: Record<string, string>;
}

export function LiveExample({ id, modelId = id, source, files, assets, onEdit }: LiveExampleProps): React.ReactElement {
  const { runtime, state: runtimeState, error: runtimeError } = useAlgrafRuntime();
  const [draft, setValue] = React.useState(source);
  const value = onEdit ? source : draft;
  const [result, setResult] = React.useState<AlgrafRenderResult | null>(null);
  const [rendering, setRendering] = React.useState(false);
  const renderTimer = React.useRef<number>();
  const lastRenderedId = React.useRef<string>();
  const [assetFiles, setAssetFiles] = React.useState<Record<string, string>>({});
  const [assetError, setAssetError] = React.useState<string | null>(null);

  const assetsKey = assets ? JSON.stringify(assets) : "";
  const assetsReady = !assets || Object.keys(assetFiles).length >= Object.keys(assets).length;

  React.useEffect(() => {
    if (!assets) {
      return;
    }
    let cancelled = false;
    setAssetError(null);
    Promise.all(
      Object.entries(assets).map(async ([name, path]) => {
        const response = await fetch(publicAssetUrl(path));
        if (!response.ok) {
          throw new Error(`failed to fetch ${path}: ${response.status}`);
        }
        return [name, await response.text()] as const;
      }),
    )
      .then((entries) => {
        if (cancelled) return;
        setAssetFiles(Object.fromEntries(entries));
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setAssetError(errorMessage(err));
      });
    return () => {
      cancelled = true;
    };
    // assetsKey captures the contents of `assets`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [assetsKey]);

  const renderFiles = React.useMemo(() => ({ ...files, ...assetFiles }), [files, assetFiles]);

  const scheduleRender = React.useCallback((delay: number) => {
    if (!runtime || !assetsReady) {
      return;
    }
    window.clearTimeout(renderTimer.current);
    setRendering(true);
    renderTimer.current = window.setTimeout(() => {
      lastRenderedId.current = id;
      try {
        setResult(runtime.render(value, renderFiles));
      } catch (err: unknown) {
        setResult({ svg: null, sidecar: null, diagnostics: [], error: errorMessage(err) });
      } finally {
        setRendering(false);
      }
    }, delay);
  }, [assetsReady, id, renderFiles, runtime, value]);

  React.useEffect(() => {
    // Debounce typing, but show a newly selected program immediately.
    scheduleRender(lastRenderedId.current === id ? 200 : 0);
    return () => window.clearTimeout(renderTimer.current);
  }, [id, scheduleRender]);

  const diagnostics = result?.diagnostics ?? [];
  const errorCount = diagnostics.filter((diagnostic) => diagnostic.severity === "error").length;
  const warningCount = diagnostics.length - errorCount;
  const pendingMessage = !assetsReady ? "Loading map data" : runtime ? "Rendering chart" : "Loading the browser runtime";
  const previewMessage = result?.error ?? runtimeError ?? assetError ?? diagnostics[0]?.message ?? pendingMessage;
  const failure = result?.error ?? runtimeError ?? assetError ?? diagnostics.find((d) => d.severity === "error")?.message;
  const hasError = Boolean(failure);

  return (
    <div className="tutorial-live-pair">
      <section className="tutorial-example-panel tutorial-example-editor-panel">
        <div className="mini-panel-header">
          <span>
            <Code2 size={16} aria-hidden="true" />
            {id}.ag
          </span>
          <button className="compact-button" type="button" disabled={!runtime || !assetsReady} onClick={() => scheduleRender(0)}>
            {rendering ? <LoaderCircle className="spin" size={15} aria-hidden="true" /> : <Play size={15} aria-hidden="true" />}
            Render
          </button>
        </div>
        <div className="tutorial-example-editor">
          <React.Suspense fallback={<div className="mini-empty-preview">Loading editor…</div>}>
            <ExampleEditor
              diagnostics={diagnosticsForEditor(diagnostics, result?.error ?? null)}
              files={renderFiles}
              modelUri={`inmemory://algraf/docs/${modelId}.ag`}
              onChange={onEdit ?? setValue}
              runtime={runtime}
              setupOptions={algrafEditorSetupOptions}
              value={value}
            />
          </React.Suspense>
        </div>
      </section>

      <section className="tutorial-example-panel tutorial-example-preview-panel">
        <div className="mini-panel-header">
          <span>
            {rendering ? <LoaderCircle className="spin" size={16} aria-hidden="true" /> : <CheckCircle2 size={16} aria-hidden="true" />}
            Rendered SVG
          </span>
          <DocsStatus state={runtimeState} />
        </div>
        <div className="tutorial-example-preview-stage">
          {result?.svg ? (
            <AlgrafChart sidecar={result.sidecar} svg={result.svg} />
          ) : (
            <div className="mini-empty-preview">{previewMessage}</div>
          )}
        </div>
        <div className={`tutorial-diagnostics ${hasError ? "tutorial-diagnostics-error" : ""}`}>
          {failure ? (
            <>
              <AlertCircle size={15} aria-hidden="true" />
              {failure}
            </>
          ) : (
            <>
              <CheckCircle2 size={15} aria-hidden="true" />
              {errorCount} errors, {warningCount} warnings
            </>
          )}
        </div>
      </section>
    </div>
  );
}

function DocsStatus({ state }: { state: RuntimeState }): React.ReactElement {
  const label = state === "ready" ? "ready" : state === "loading" ? "loading" : "error";
  return <span className={`mini-status mini-status-${state}`}>WASM {label}</span>;
}

function diagnosticsForEditor(diagnostics: AlgrafDiagnostic[], error: string | null): AlgrafDiagnostic[] {
  if (!error) {
    return diagnostics;
  }
  return [
    ...diagnostics,
    { code: "Runtime", severity: "error", message: error, span: { start: 0, end: 0 } },
  ];
}

function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}
