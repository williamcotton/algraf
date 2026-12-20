import React from "react";
import { BookOpen, Database, RotateCcw } from "lucide-react";
import chapters, { type Chapter } from "virtual:algraf-algebra";
import "katex/dist/katex.min.css";
import "./algebra.css";
import { LiveExample } from "./LiveExample";

const markdown = "https://github.com/williamcotton/algraf/blob/main/docs/ALGRAF_ALGEBRA.md";

export default function AlgebraGuide(): React.ReactElement {
  // The initial fragment can arrive before the lazy guide has mounted.
  React.useEffect(() => {
    const goToFragment = () => document.getElementById(location.hash.slice(1))?.scrollIntoView();
    goToFragment();
    window.addEventListener("hashchange", goToFragment);
    return () => window.removeEventListener("hashchange", goToFragment);
  }, []);

  return (
    <>
      <nav className="algebra-contents" aria-label="Algebra chapters">
        <select
          aria-label="Jump to a chapter"
          value=""
          onChange={(event) => {
            const id = event.currentTarget.value;
            location.hash = id;
            document.getElementById(id)?.focus({ preventScroll: true });
            document.getElementById(id)?.scrollIntoView();
          }}
        >
          <option disabled value="">Jump to a chapter</option>
          {chapters.map(({ id, title }) => <option key={id} value={id}>{title}</option>)}
        </select>
        <a href={markdown}><BookOpen aria-hidden size={16} /> Read on GitHub</a>
      </nav>
      {chapters.map((chapter) => (
        <section className="docs-topic-section algebra-chapter" id={chapter.id} key={chapter.id} tabIndex={-1}>
          <h2><a href={"#" + chapter.id}>{chapter.title}</a></h2>
          <div className="algebra-text" dangerouslySetInnerHTML={{ __html: chapter.before }} />
          {chapter.examples.length > 0 && <Experiment chapter={chapter} />}
          {chapter.after && <div className="algebra-text" dangerouslySetInnerHTML={{ __html: chapter.after }} />}
        </section>
      ))}
    </>
  );
}

function Experiment({ chapter }: { chapter: Chapter }): React.ReactElement {
  const [active, setActive] = React.useState(0);
  const [files, setFiles] = React.useState(chapter.files);
  const [drafts, setDrafts] = React.useState<Record<number, string>>({});
  const [showData, setShowData] = React.useState(false);
  const source = drafts[active] ?? chapter.examples[active].source;
  const dataId = chapter.id + "-data";
  const id = chapter.examples[active].label.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/-$/, "");

  return (
    <div className="algebra-experiment">
      <div className="algebra-controls">
        <div className="algebra-switch" role="group" aria-label={chapter.title}>
          {chapter.examples.map(({ label }, index) => (
            <button type="button" key={label} aria-pressed={active === index} onClick={() => setActive(index)}>
              {label}
            </button>
          ))}
        </div>
        <div className="algebra-tools">
          <button type="button" aria-expanded={showData} aria-controls={dataId} onClick={() => setShowData(!showData)}>
            <Database size={14} aria-hidden /> Data
          </button>
          <button
            type="button"
            title="Restore all programs and data in this experiment"
            onClick={() => { setFiles(chapter.files); setDrafts({}); }}
          >
            <RotateCcw size={14} aria-hidden /> Reset
          </button>
        </div>
      </div>
      <div className="algebra-data" id={dataId} hidden={!showData}>
        {Object.entries(files).map(([name, csv]) => (
          <label key={name}>
            {name}
            <textarea
              rows={Math.min(9, chapter.files[name].trimEnd().split("\n").length + 1)}
              value={csv}
              spellCheck={false}
              onChange={(event) => setFiles({ ...files, [name]: event.currentTarget.value })}
            />
          </label>
        ))}
      </div>
      <LiveExample
        id={id}
        modelId={chapter.id}
        files={files}
        source={source}
        onEdit={(value) => {
          if (value !== source) setDrafts((previous) => ({ ...previous, [active]: value }));
        }}
      />
    </div>
  );
}
