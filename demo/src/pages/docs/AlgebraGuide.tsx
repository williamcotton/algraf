import React from "react";
import { BookOpen, ChevronDown, Database, RotateCcw } from "lucide-react";
import chapters, { type Chapter } from "virtual:algraf-algebra";
import "katex/dist/katex.min.css";
import "./algebra.css";
import { LiveExample } from "./LiveExample";
import { OperatorExplorer } from "./OperatorExplorer";
import { MeasurementComparison } from "./MeasurementComparison";

const markdown = "https://github.com/williamcotton/algraf/blob/main/docs/ALGRAF_ALGEBRA.md";
const parts = [
  ["four-readings-of-one-row", "What does a row mean?"],
  ["operators", "The six operators"],
  ["composing-expressions", "Composing expressions"],
  ["observations-to-graphics", "From observations to graphics"],
  ["reasoning", "Reasoning about graphics"],
  ["formal-reference", "Formal mathematical reference"],
];

function chapterById(id: string) {
  const chapter = chapters.find(entry => entry.id === id);
  if (!chapter) throw new Error("Missing algebra chapter " + id);
  return chapter;
}

function Heading({ index }: { index: number }) {
  const [id, title] = parts[index];
  return (
    <h2 id={id} tabIndex={-1} className="algebra-part">
      <a href={"#" + id}><span>{index + 1}</span>{title}</a>
    </h2>
  );
}

function Reference({ title, html }: { title: string; html: string }) {
  return (
    <details className="algebra-detail">
      <summary><ChevronDown size={16} aria-hidden />{title}</summary>
      <div className="algebra-text" dangerouslySetInnerHTML={{ __html: html }} />
    </details>
  );
}

function LessonChapter({ id, math, children }: React.PropsWithChildren<{ id: string; math: string }>) {
  const chapter = chapterById(id);
  return (
    <section className="algebra-chapter" id={id} tabIndex={-1}>
      <h3><a href={"#" + id}>{chapter.title}</a></h3>
      <div className="algebra-text" dangerouslySetInnerHTML={{ __html: chapter.before }} />
      <Experiment chapter={chapter} />
      <div className="algebra-text">{children}</div>
      <Reference title={math} html={chapter.after} />
    </section>
  );
}

const first = chapterById("four-readings-of-one-row");
const comparison = chapterById("when-identical-charts-disagree");
const domains = chapterById("domains-and-observations");
const laws = chapterById("laws-and-counterexamples");

export default function AlgebraGuide(): React.ReactElement {
  // The initial fragment can arrive before the lazy guide has mounted.
  React.useEffect(() => {
    function goToFragment() {
      const target = document.getElementById(location.hash.slice(1));
      if (target instanceof HTMLDetailsElement) target.open = true;
      target?.scrollIntoView();
    }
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
          {parts.map(([id, title], index) => <option key={id} value={id}>{index + 1}. {title}</option>)}
          <optgroup label="Experiments">
            {chapters.filter(c => c !== first && c.examples.length).map(({ id, title }) =>
              <option key={id} value={id}>{title}</option>)}
          </optgroup>
        </select>
        <a href={markdown}><BookOpen aria-hidden size={16} /> Full reference on GitHub</a>
      </nav>

      <section className="docs-topic-section algebra-section">
        <Heading index={0} />
        <div className="algebra-text" dangerouslySetInnerHTML={{ __html: first.before }} />
        <Experiment chapter={first} />
        <div className="algebra-text">
          <p>Look at the first two programs. <code>*</code> pairs coordinates and <code>+</code> keeps
            alternatives. Choose the pairs first and you get two points. Choose the x and y values
            independently and you get all four corners. The parentheses decide which pairs exist.</p>
          <p>Each result from a row is an <strong>observation</strong>. A geometry decides how to
            draw it. For example, a connection can become one arrow or two endpoint dots.</p>
        </div>
        <Reference title="Compare all four results for row A" html={first.after} />
      </section>

      <section className="docs-topic-section algebra-section">
        <Heading index={1} />
        <OperatorExplorer />
      </section>

      <section className="docs-topic-section algebra-section">
        <Heading index={2} />
        <div className="algebra-text">
          <p>Read parentheses first. In <code>day * (low + high)</code>, the choice offers two
            readings, then the product pairs each with its day. Without parentheses,
            <code> day * low + high</code> tries to combine a two-axis position with a single
            value. Algraf rejects it because the alternatives need matching axes.</p>
          <p>Let <code>m</code> count how many observations a complete row contributes.
            Each column starts with a count of one. Add the counts for a choice. Multiply them for a product.</p>
          <div className="algebra-laws">
            <div><strong>Choice</strong><code>m(A + B) = m(A) + m(B)</code><span>Two pairs give 1 + 1 = 2 points.</span></div>
            <div><strong>Product</strong><code>m(A * B) = m(A) × m(B)</code><span>Two values per axis give 2 × 2 = 4 points.</span></div>
          </div>
        </div>
        <LessonChapter id="products-and-choices" math="How expansion, order and identity work">
          <p><strong>Row first</strong> visits the low and high of day 1 before day 2.
            <strong> Arm first</strong> visits every low before any high. The dots occupy
            the same places. A path that follows that order could look different.</p>
        </LessonChapter>
        <LessonChapter id="bands-panels-and-groups" math="How keys partition rows, panels and bands">
          <p>Try giving both lines the same stroke color. <code>by team</code> still keeps
            the traces apart. Move <code>/</code> from the whole plot to one axis and the
            teams move from separate panels into slots within each quarter.</p>
        </LessonChapter>
      </section>

      <section className="docs-topic-section algebra-section">
        <Heading index={3} />
        <div className="algebra-text">
          <p>Once you know what each row contributes, ask what the geometry does with those
            observations. It can draw them individually, connect them, or summarize many at once.</p>
        </div>
        <LessonChapter id="extents-and-connections" math="Which geometries accept each shape?">
          <p>Compare <code>Interval</code> and <code>Ribbon</code> in the second program.
            Each vertical stroke belongs to one day. The ribbon joins the lower and upper
            boundaries across days. Remove either geometry to see what the other contributes.</p>
        </LessonChapter>
        <LessonChapter id="order-and-missing-values" math="How Algraf aligns the weeks">
          <p>Gap leaves a break. Omit joins the surrounding values. Zero takes the line
            down to the baseline. Look for the missing dot there. East never supplied a
            reading for that week.</p>
        </LessonChapter>
        <LessonChapter id="statistics-and-scales" math="How bin counts, placements and scales are calculated">
          <p>Overlay lets both bars start at zero. Dodge separates them horizontally.
            Stack puts the second count on top of the first. Watch the vertical scale
            change as the tallest stack grows. The counts in each age bracket stay fixed.</p>
        </LessonChapter>
        <LessonChapter id="glyphs-and-composition" math="How glyphs match rows and scale area">
          <p>Each city looks up its own rows by name, then draws a pie. Both cities
            have ten observations in category A. With area scaling, those two slices
            cover the same area even though their angles differ.</p>
        </LessonChapter>
      </section>

      <section className="docs-topic-section algebra-section">
        <Heading index={4} />
        <section className="algebra-chapter" id={comparison.id} tabIndex={-1}>
          <h3><a href={"#" + comparison.id}>{comparison.title}</a></h3>
          <MeasurementComparison chapter={comparison} />
          <details className="algebra-detail">
            <summary><ChevronDown size={16} aria-hidden />Edit the two programs with a fresh copy of the data</summary>
            <Experiment chapter={comparison} />
          </details>
          <Reference title="Prove the point-count rule and check it with the CLI" html={comparison.after} />
        </section>
        <LessonChapter id="does-a-vote-keep-its-area" math="Derive the square-root scale from equal area per vote">
          <p>With proportional area, the teal slices cover <strong>54%</strong> of the two disks.
            Switch to proportional diameter and they cover only <strong>45.86%</strong>.
            Doubling a circle’s diameter quadruples its area. The larger county now gets
            more area per voter, enough to reverse the visual majority.</p>
        </LessonChapter>
        <section className="algebra-chapter" id={laws.id} tabIndex={-1}>
          <h3><a href={"#" + laws.id}>{laws.title}</a></h3>
          <div className="algebra-text">
            <p>Before calling two charts equivalent, decide what must stay the same.
              A repeated low can preserve every visible dot while doubling the sample size.
              A single missing value can reveal a difference that complete data hides.</p>
          </div>
          <Reference title="Nine claims, their limits and counterexamples" html={laws.before} />
        </section>
      </section>

      <section className="docs-topic-section algebra-section">
        <Heading index={5} />
        <div className="algebra-text">
          <p>Start with the notation and type rules here. Each experiment above includes
            its own derivation. The <a href={markdown}>complete mathematical reference</a> collects
            the definitions, proofs and runnable examples in one document.</p>
        </div>
        <details id={domains.id} className="algebra-detail" tabIndex={-1}>
          <summary><ChevronDown size={16} aria-hidden />Domains, observations, precedence and type rules</summary>
          <div className="algebra-text" dangerouslySetInnerHTML={{ __html: domains.before }} />
        </details>
      </section>
    </>
  );
}

const firstRow: Record<string, string> = {
  "Paired points": "Two points at (1, 2) and (4, 5). Each x stays with its own y.",
  "All combinations": "Four points. The extra corners are (1, 5) and (4, 2).",
  Rectangles: "One rectangle. The x range runs from 1 to 4 and the y range runs from 2 to 5.",
  Arrows: "One arrow from (1, 2) to (4, 5). Reverse the two pairs to change its direction.",
};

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
      {chapter === first && files === chapter.files && source === chapter.examples[active].source && (
        <div className="algebra-text" aria-live="polite">
          <strong>Row A</strong> · {firstRow[chapter.examples[active].label]}
        </div>
      )}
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
