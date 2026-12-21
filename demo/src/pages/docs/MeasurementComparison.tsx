import React from "react";
import type { Chapter } from "virtual:algraf-algebra";
import { AlgrafChart } from "../../AlgrafChart";
import { useAlgrafRuntime } from "./useAlgrafRuntime";
import { measurementFiles } from "./algebraLessons";

export function MeasurementComparison({ chapter }: { chapter: Chapter }) {
  const { runtime, error } = useAlgrafRuntime();
  const [missing, setMissing] = React.useState(false);
  const results = React.useMemo(() => {
    const files = measurementFiles(chapter.files, missing);
    return chapter.examples.map(example => runtime?.render(example.source, files));
  }, [chapter, missing, runtime]);

  return (
    <>
      <div className="algebra-text">
        <p>Start with three patients and two measurements each. The charts agree on all six
          points. If the first patient misses the follow-up, should their original measurement
          stay on the chart?</p>
      </div>
      <div className="measurement-test">
        <div className="algebra-controls">
          <span>Day 1 &nbsp; <code>before = 15</code> &nbsp; <code>after = {missing ? "missing" : "12"}</code></span>
          <button type="button" onClick={() => setMissing(!missing)}>
            {missing ? "Restore measurement" : "Remove one measurement"}
          </button>
        </div>
        <div className="measurement-pair" aria-live="polite">
          {results.map((result, i) => (
            <div key={i}>
              <div>
                <code>day * (before {i === 0 ? "+" : "->"} after)</code>
                {result?.sidecar && <strong>{JSON.parse(result.sidecar).marks.length} points</strong>}
              </div>
              {result?.svg ? <AlgrafChart svg={result.svg} sidecar={null} /> : <p>{error ?? result?.error ?? "Drawing…"}</p>}
              <p>{i === 0 ? "Each measurement stands alone." : "Each pair needs both endpoints."}</p>
            </div>
          ))}
        </div>
      </div>
      <p className="algebra-text" aria-live="polite">
        {missing
          ? <>Only <code>+</code> keeps the first patient’s original reading of 15.
            Use <code>+</code> to report every available measurement.
            Choose <code>{"->"}</code> to compare only patients who completed both visits.</>
          : "Both plots use the same fixed scales. Watch the two dots for day 1 at the left edge of each plot."}
      </p>
    </>
  );
}
