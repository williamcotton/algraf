import React from "react";
import { ArrowRight, ChevronDown } from "lucide-react";
import { AlgrafChart } from "../../AlgrafChart";
import { lessons, lessonExample, type Lesson } from "./algebraLessons";
import { useAlgrafRuntime } from "./useAlgrafRuntime";

export function OperatorExplorer() {
  const [index, setIndex] = React.useState(0);
  const lesson = lessons[index];
  const picker = React.useRef<HTMLDivElement>(null);
  function next() {
    setIndex(index + 1);
    const button = picker.current?.querySelectorAll("button")[index + 1];
    button?.focus({ preventScroll: true });
    document.getElementById("operators")?.scrollIntoView();
  }
  return (
    <>
      <div ref={picker} className="operator-picker" role="group" aria-label="Choose an operator">
        {lessons.map(({ symbol, name }, i) => (
          <button type="button" key={name} aria-pressed={index === i} onClick={() => setIndex(i)}>
            <code>{symbol}</code> {name}
          </button>
        ))}
      </div>
      <OperatorLesson key={lesson.name} lesson={lesson} />
      <div className="operator-next">
        <span>{index + 1} of {lessons.length}</span>
        {index < lessons.length - 1 ? (
          <button type="button" onClick={next}>
            Next operator · {lessons[index + 1].name} <ArrowRight size={16} aria-hidden />
          </button>
        ) : <a href="#composing-expressions">Combine the operators <ArrowRight size={16} aria-hidden /></a>}
      </div>
    </>
  );
}

function OperatorLesson({ lesson }: { lesson: Lesson }) {
  const { columns, rows, key } = lesson.table;
  const [selected, select] = React.useState(rows[0][0]);
  const [index, setIndex] = React.useState(0);
  const variation = lesson.variations[index];
  const [tracing, setTracing] = React.useState(false);
  const { source, files, trace, step } = React.useMemo(() => lessonExample(lesson, variation, selected),
    [lesson, variation, selected]);
  const { runtime, error } = useAlgrafRuntime();
  const result = React.useMemo(() => runtime?.render(source, files), [runtime, source, files]);
  const expression = variation.expression;
  const parts = expression.split(lesson.symbol);

  return (
    <div className="operator-lesson">
      <div className="algebra-text" aria-live="polite">
        <h3>{lesson.question}</h3>
        <p>Read <code>{lesson.symbol}</code> as {lesson.explanation}</p>
      </div>
      <div className="operator-lab">
        <div className="operator-expression">
          <code>Space({parts[0]}{step && (
            <>
              <button className="operator-token" type="button" aria-label={`Trace ${lesson.name.toLowerCase()}`}
                aria-pressed={tracing} onClick={() => setTracing(!tracing)}>{lesson.symbol}</button>
              {parts[1]}
            </>
          )})</code>
          <div className="algebra-controls">
            <div className="algebra-switch" role="group" aria-label={lesson.name + " variations"}>
              {lesson.variations.map(({ label }, i) => (
                <button key={label} type="button" aria-pressed={i === index} onClick={() => { setIndex(i); setTracing(false); }}>{label}</button>
              ))}
            </div>
          </div>
        </div>
        <div className="operator-flow">
          <div className="operator-input">
            <p>Choose a {key}.{step && <> Select <code>{lesson.symbol}</code> to trace the operation.</>}</p>
            <table>
              <thead><tr>{columns.map(name => <th scope="col" key={name}>{name}</th>)}</tr></thead>
              <tbody>
                {rows.map(row => (
                  <tr key={row.join()} className={row[0] === selected ? "is-selected" : ""}
                    onPointerEnter={event => { if (event.pointerType === "mouse") select(row[0]); }}
                    onClick={() => select(row[0])}>
                    <th scope="row">
                      <button type="button" aria-pressed={row[0] === selected}
                        aria-label={`Follow ${row.join(" ")}`}>{row[0]}</button>
                    </th>
                    {row.slice(1).map((value, i) => (
                      <td key={columns[i + 1]} className={expression.includes(columns[i + 1]) ? "" : "unused"}>{value}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="operator-output" aria-live="polite">
              <span className="operator-label">Positions for {selected}</span>
              {step && <span className="operator-step">{step}</span>}
              <code>{trace}</code>
            </div>
          </div>
          <div className="operator-plot" role="img" aria-label={`${variation.label}. ${selected} highlighted. ${trace}`}>
            {result?.svg ? <AlgrafChart svg={result.svg} sidecar={null} /> :
              <p>{error ?? result?.error ?? result?.diagnostics[0]?.message ?? "Drawing the chart…"}</p>}
          </div>
        </div>
        <p className="operator-takeaway" aria-live="polite">{variation.takeaway}</p>
      </div>
      <details className="algebra-detail">
        <summary><ChevronDown size={16} aria-hidden />View the program</summary>
        <div className="algebra-text">
          <p>The color scale highlights the selected {key}. The expression inside <code>Space</code> determines the positions.</p>
          <pre><code>{source}</code></pre>
        </div>
      </details>
      <details className="algebra-detail">
        <summary><ChevronDown size={16} aria-hidden />Mathematical definition of {lesson.name.toLowerCase()}</summary>
        <div className="algebra-text"><p>{lesson.definition}</p></div>
      </details>
    </div>
  );
}
