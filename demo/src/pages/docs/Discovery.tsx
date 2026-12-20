import React from "react";
import type { AlgrafEditorServiceResult } from "algraf-wasm";
import { LiveExample } from "./LiveExample";
import { useAlgrafRuntime } from "./useAlgrafRuntime";
import "./discovery.css";

interface Item {
  id: string;
  title: string;
  summary: string;
  symbol?: string;
}

interface Topic extends Item {
  sections: [string, string][];
  related: string[];
  example?: { filename: string; source: string; files: Record<string, string> };
}

interface Report {
  version: string;
  kind: "index" | "search" | "topic" | "error";
  items: Item[];
  total: number;
  topic?: Topic;
  error?: string;
}

interface Query {
  topic?: string;
  search?: string;
}

// The demo supplies the workspace WASM. The published loader forwards JSON
// requests, but its 0.92.1 declarations predate the describe request.
declare module "algraf-wasm" {
  interface AlgrafRuntime {
    editorService<T>(source: string, files: Record<string, string>,
      request: { kind: "describe" } & Query): AlgrafEditorServiceResult<T>;
  }
}

export default function Discovery(): React.ReactElement {
  const { runtime, error } = useAlgrafRuntime();
  const [text, setText] = React.useState("");
  const [history, setHistory] = React.useState<Query[]>([{}]);
  const query = history[history.length - 1];
  const heading = React.useRef<HTMLHeadingElement>(null);
  const result = React.useMemo(
    () => runtime?.editorService<Report>("", {}, { kind: "describe", ...query }),
    [runtime, query],
  );
  const report = result?.result;
  const topic = report?.topic;
  const example = topic?.example;
  const command = "algraf describe" + (query.topic ? " " + query.topic :
    query.search ? " --search " + JSON.stringify(query.search) : "");
  function navigate(next: Query[]) {
    setHistory(next);
    setText(next[next.length - 1].search ?? "");
    requestAnimationFrame(() => heading.current?.focus());
  }
  const open = (choice: Query) => navigate([...history, choice]);
  return (
    <div className="discovery">
      <form role="search" onSubmit={(event) => {
        event.preventDefault();
        const search = text.trim();
        if (search) open({ search });
      }}>
        <input type="search" aria-label="Search Algraf topics" placeholder="Try pie charts on a map"
          value={text} onChange={(event) => setText(event.currentTarget.value)} />
        <button disabled={!text.trim() || !runtime} type="submit">Search</button>
      </form>
      <div className="discovery-links">
        <button disabled={history.length < 2} onClick={() => navigate(history.slice(0, -1))}>Back</button>
        <button onClick={() => navigate([{}])}>All topics</button>
        <button onClick={() => open({ search: "pie charts on a map" })}>Pies on a map</button>
        <button onClick={() => open({ search: "before and after measurements" })}>Before and after</button>
      </div>
      <h3 ref={heading} tabIndex={-1}>{topic?.title ?? (query.search ? "Search results" : "Compiler topics")}</h3>
      <code className="discovery-command">{command}</code>
      <div aria-live="polite">
        {error ?? result?.error ?? report?.error ?? (!report ? "Loading the compiler…" :
          report.kind === "search" && !report.total ? "No matches. Try fewer words." : null)}
      </div>
      {topic && <>
        <p>{topic.summary}</p>
        <dl>{topic.sections.map(([label, body]) =>
          <React.Fragment key={label}><dt>{label}</dt><dd>{body}</dd></React.Fragment>)}</dl>
        {example && <LiveExample key={example.filename} id={"describe-" + example.filename.slice(0, -3)}
          source={example.source} files={example.files} />}
      </>}
      {report && report.items.length > 0 && <div className="discovery-results">
        {report.items.map((item) => (
          <button key={item.id} onClick={() => open({ topic: item.id })}>
            <code>{item.id}</code><span>{item.symbol && <strong>{item.symbol} </strong>}{item.summary}</span>
          </button>
        ))}
      </div>}
      {topic && topic.related.length > 0 && <div className="discovery-links">
        <strong>Related</strong>
        {topic.related.map((id) => <button key={id} onClick={() => open({ topic: id })}>{id}</button>)}
      </div>}
    </div>
  );
}
