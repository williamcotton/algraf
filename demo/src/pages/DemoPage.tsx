import React from "react";
import {
  AlertCircle,
  CheckCircle2,
  Code2,
  Database,
  LoaderCircle,
  RefreshCw,
} from "lucide-react";
import { AlgrafEditor } from "algraf-editor";
import {
  type AlgrafDiagnostic,
  type AlgrafRenderResult,
  type AlgrafRuntime,
  loadAlgrafRuntime,
} from "algraf-wasm";
import { AlgrafChart } from "../AlgrafChart";
import { algrafEditorSetupOptions } from "../editorSetup";
import { publicAssetUrl } from "../publicAssets";
import { CHART_PRESETS, DATASETS, type ChartPreset, type DemoDataFile, type DemoDataset } from "./presets";

const DEFAULT_PRESET = CHART_PRESETS[0];

type LoadState = "loading" | "ready" | "error";

interface PreviewStats {
  marks: number;
  groups: number;
}

interface RenderSnapshot {
  source: string;
  dataFile: string;
  filesSignature: string;
  result: AlgrafRenderResult;
}

export function DemoPage(): React.ReactElement {
  const [runtime, setRuntime] = React.useState<AlgrafRuntime | null>(null);
  const [selectedPreset, setSelectedPreset] = React.useState(
    () => CHART_PRESETS.find((preset) => preset.id === location.hash.slice(1)) ?? DEFAULT_PRESET,
  );
  const [source, setSource] = React.useState(selectedPreset.source);
  const [dataText, setDataText] = React.useState("");
  const [auxiliaryDataTexts, setAuxiliaryDataTexts] = React.useState<Record<string, string>>({});
  const [dataState, setDataState] = React.useState<LoadState>("loading");
  const [dataRevision, setDataRevision] = React.useState(0);
  const [renderSnapshot, setRenderSnapshot] = React.useState<RenderSnapshot | null>(null);
  const [rendering, setRendering] = React.useState(false);
  const [runtimeError, setRuntimeError] = React.useState<string | null>(null);
  const [dataError, setDataError] = React.useState<string | null>(null);
  const selectedDataset = DATASETS[selectedPreset.dataset] ?? DATASETS.penguins;

  React.useEffect(() => {
    let cancelled = false;
    loadAlgrafRuntime({ wasmUrl: publicAssetUrl("wasm/algraf.wasm") })
      .then((loaded) => {
        if (cancelled) return;
        setRuntime(loaded);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setRuntimeError(errorMessage(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  React.useEffect(() => {
    let cancelled = false;
    setDataState("loading");
    setDataError(null);
    setDataText("");
    setAuxiliaryDataTexts({});

    fetchDatasetFiles(selectedDataset)
      .then(({ auxiliaryTexts, primaryText }) => {
        if (cancelled) return;
        setDataText(primaryText);
        setAuxiliaryDataTexts(auxiliaryTexts);
        setDataState("ready");
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setAuxiliaryDataTexts({});
        setDataError(errorMessage(err));
        setDataState("error");
      });

    return () => {
      cancelled = true;
    };
  }, [dataRevision, selectedDataset]);

  const dataFiles = React.useMemo(
    () => ({
      [selectedDataset.file]: dataText,
      ...auxiliaryDataTexts,
    }),
    [auxiliaryDataTexts, dataText, selectedDataset.file],
  );
  const dataFilesSignature = React.useMemo(() => stableFilesSignature(dataFiles), [dataFiles]);

  const renderCurrent = React.useCallback(() => {
    if (!runtime || dataState !== "ready") {
      return;
    }

    const renderSource = source;
    const renderFiles = dataFiles;
    const renderFilesSignature = dataFilesSignature;
    setRendering(true);
    window.setTimeout(() => {
      try {
        setRenderSnapshot({
          source: renderSource,
          dataFile: selectedDataset.file,
          filesSignature: renderFilesSignature,
          result: runtime.render(renderSource, renderFiles),
        });
      } catch (err: unknown) {
        setRenderSnapshot({
          source: renderSource,
          dataFile: selectedDataset.file,
          filesSignature: renderFilesSignature,
          result: {
            svg: null,
            sidecar: null,
            diagnostics: [],
            error: errorMessage(err),
          },
        });
      } finally {
        setRendering(false);
      }
    }, 0);
  }, [dataFiles, dataFilesSignature, dataState, runtime, selectedDataset.file, source]);

  React.useEffect(() => {
    if (!runtime || dataState !== "ready") {
      return;
    }

    const timer = window.setTimeout(() => {
      renderCurrent();
    }, 260);

    return () => window.clearTimeout(timer);
  }, [dataState, renderCurrent, runtime]);

  const selectPreset = React.useCallback((preset: ChartPreset) => {
    history.replaceState(history.state, "", "#" + preset.id);
    setSelectedPreset(preset);
    setSource(preset.source);
    setRenderSnapshot(null);
    setDataRevision((revision) => revision + 1);
  }, []);

  React.useEffect(() => {
    const followPreset = () => {
      const preset = CHART_PRESETS.find((item) => item.id === location.hash.slice(1));
      if (preset) selectPreset(preset);
    };
    window.addEventListener("hashchange", followPreset);
    return () => window.removeEventListener("hashchange", followPreset);
  }, [selectPreset]);

  const result = renderSnapshot?.result ?? null;
  const diagnosticsAreCurrent = Boolean(
    renderSnapshot &&
      renderSnapshot.source === source &&
      renderSnapshot.filesSignature === dataFilesSignature &&
      renderSnapshot.dataFile === selectedDataset.file,
  );
  const diagnostics = diagnosticsAreCurrent ? (result?.diagnostics ?? []) : [];
  const currentError = diagnosticsAreCurrent ? (result?.error ?? null) : null;
  const hasErrors = diagnostics.some((diagnostic) => diagnostic.severity === "error") || Boolean(currentError);
  const stats = React.useMemo(() => previewStats(result?.sidecar), [result?.sidecar]);
  const dataRows = React.useMemo(() => estimateRows(dataText, selectedDataset.file), [dataText, selectedDataset.file]);
  const auxiliaryFileCount = selectedDataset.auxiliaryFiles?.length ?? 0;
  const dataDetail = `${dataRows ?? selectedDataset.rows} rows, ${selectedDataset.columns} cols, ${formatBytes(dataText.length)}${linkedFilesDetail(auxiliaryFileCount)}`;

  return (
    <div className="playground-shell">
      <section className="preset-strip" aria-label="Chart presets">
        {CHART_PRESETS.map((preset) => {
          const dataset = DATASETS[preset.dataset];
          const active = preset.id === selectedPreset.id;
          return (
            <button
              className={`preset-card ${active ? "preset-card-active" : ""}`}
              aria-pressed={active}
              key={preset.id}
              type="button"
              onClick={() => selectPreset(preset)}
            >
              <span className="preset-title">{preset.title}</span>
              <span className="preset-meta">
                {dataset.label} - {dataset.rows.toLocaleString()} rows
              </span>
              <span className="preset-summary">{preset.summary}</span>
            </button>
          );
        })}
      </section>

      <div className="preset-note">
        <span>Choose a chart, then edit its source or data. Choose it again to reset both.</span>
        <a href={publicAssetUrl("docs/algebra/")}>Explore the algebra →</a>
      </div>

      <section className="workspace-grid">
        <div className="pane editor-pane">
          <PaneHeader icon={<Code2 size={17} aria-hidden="true" />} title="Algraf" detail={formatBytes(new TextEncoder().encode(source).length)} />
          <AlgrafEditor
            diagnostics={diagnostics}
            files={dataFiles}
            onChange={setSource}
            runtime={runtime}
            setupOptions={algrafEditorSetupOptions}
            value={source}
          />
        </div>

        <div className="pane data-pane">
          <PaneHeader
            icon={<Database size={17} aria-hidden="true" />}
            title={selectedDataset.file}
            detail={dataDetail}
            action={
              <button className="compact-button" type="button" onClick={() => setDataRevision((revision) => revision + 1)}>
                <RefreshCw size={15} aria-hidden="true" />
                Reload
              </button>
            }
          />
          <textarea
            aria-label={`${selectedDataset.label} data`}
            className="data-input"
            spellCheck={false}
            value={dataText}
            onChange={(event) => setDataText(event.target.value)}
          />
        </div>

        <div className="pane preview-pane">
          <PaneHeader
            icon={rendering ? <LoaderCircle className="spin" size={17} aria-hidden="true" /> : <CheckCircle2 size={17} aria-hidden="true" />}
            title="Preview"
            detail={stats ? `${stats.marks} marks, ${stats.groups} groups` : "Awaiting render"}
          />
          <div className="preview-stage">
            {result?.svg ? (
              <div className="chart-output">
                <AlgrafChart sidecar={result.sidecar} svg={result.svg} />
              </div>
            ) : (
              <div className="empty-preview">
                <AlertCircle size={24} aria-hidden="true" />
                <span>{result?.error ?? runtimeError ?? dataError ?? "Loading runtime and data"}</span>
              </div>
            )}
          </div>
          <DiagnosticsPanel
            diagnostics={diagnostics}
            error={currentError}
            hasErrors={hasErrors}
            stale={Boolean(renderSnapshot && !diagnosticsAreCurrent)}
          />
        </div>
      </section>
    </div>
  );
}

function PaneHeader({
  icon,
  title,
  detail,
  action,
}: {
  icon: React.ReactNode;
  title: string;
  detail?: string;
  action?: React.ReactNode;
}): React.ReactElement {
  return (
    <div className="pane-header">
      <div className="pane-title">
        {icon}
        <span>{title}</span>
      </div>
      <div className="pane-detail">{detail}</div>
      {action}
    </div>
  );
}

function DiagnosticsPanel({
  diagnostics,
  error,
  hasErrors,
  stale,
}: {
  diagnostics: AlgrafDiagnostic[];
  error: string | null;
  hasErrors: boolean;
  stale: boolean;
}): React.ReactElement {
  if (stale) {
    return (
      <div className="diagnostics diagnostics-pending">
        <LoaderCircle className="spin" size={16} aria-hidden="true" />
        Diagnostics updating
      </div>
    );
  }

  if (!error && diagnostics.length === 0) {
    return (
      <div className="diagnostics diagnostics-ok">
        <CheckCircle2 size={16} aria-hidden="true" />
        No diagnostics
      </div>
    );
  }

  return (
    <div className={`diagnostics ${hasErrors ? "diagnostics-error" : "diagnostics-warning"}`}>
      {error ? (
        <div className="diagnostic-row">
          <AlertCircle size={16} aria-hidden="true" />
          <span className="diagnostic-code">Runtime</span>
          <span>{error}</span>
        </div>
      ) : null}
      {diagnostics.map((diagnostic, index) => (
        <div className="diagnostic-row" key={`${diagnostic.code}-${diagnostic.span.start}-${index}`}>
          <AlertCircle size={16} aria-hidden="true" />
          <span className="diagnostic-code">{diagnostic.code}</span>
          <span className="diagnostic-message">
            {diagnostic.message} <span className="diagnostic-span">[{diagnostic.span.start}, {diagnostic.span.end})</span>
            {diagnostic.help ? <span className="diagnostic-help">{diagnostic.help}</span> : null}
            {diagnostic.related?.map((related, relatedIndex) => (
              <span className="diagnostic-related" key={`${related.span.start}-${relatedIndex}`}>
                {related.message} <span className="diagnostic-span">[{related.span.start}, {related.span.end})</span>
              </span>
            ))}
          </span>
        </div>
      ))}
    </div>
  );
}

function previewStats(sidecar: string | null | undefined): PreviewStats | null {
  if (!sidecar) {
    return null;
  }
  try {
    const parsed = JSON.parse(sidecar) as {
      marks?: unknown[];
      groups?: Record<string, unknown[]>;
    };
    return {
      marks: parsed.marks?.length ?? 0,
      groups: parsed.groups ? Object.keys(parsed.groups).length : 0,
    };
  } catch {
    return null;
  }
}

async function fetchDatasetFiles(dataset: DemoDataset): Promise<{
  auxiliaryTexts: Record<string, string>;
  primaryText: string;
}> {
  const auxiliaryFiles = dataset.auxiliaryFiles ?? [];
  const [primaryText, ...auxiliaryTexts] = await Promise.all([
    fetchDataFile(dataset),
    ...auxiliaryFiles.map((file) => fetchDataFile(file)),
  ]);

  return {
    primaryText,
    auxiliaryTexts: Object.fromEntries(
      auxiliaryFiles.map((file, index) => [file.file, auxiliaryTexts[index] ?? ""]),
    ),
  };
}

async function fetchDataFile(file: DemoDataFile): Promise<string> {
  const response = await fetch(file.url);
  if (!response.ok) {
    throw new Error(`failed to fetch ${file.url}: ${response.status}`);
  }
  return response.text();
}

function stableFilesSignature(files: Record<string, string>): string {
  const sortedEntries = Object.entries(files).sort(([left], [right]) => {
    if (left < right) return -1;
    if (left > right) return 1;
    return 0;
  });
  return JSON.stringify(Object.fromEntries(sortedEntries));
}

function linkedFilesDetail(count: number): string {
  if (count === 0) {
    return "";
  }
  return `, +${count} linked file${count === 1 ? "" : "s"}`;
}

function estimateRows(text: string, file: string): number | null {
  if (!text.trim()) {
    return null;
  }

  if (file.endsWith(".json")) {
    try {
      const parsed = JSON.parse(text) as unknown;
      return Array.isArray(parsed) ? parsed.length : null;
    } catch {
      return null;
    }
  }

  const lines = text.split(/\r?\n/).filter((line) => line.trim().length > 0);
  if (lines.length === 0) {
    return null;
  }
  return Math.max(0, lines.length - 1);
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  if (bytes >= 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${bytes} B`;
}

function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}
