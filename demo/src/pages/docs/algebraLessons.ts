// Small, fixed teaching examples. The traces explain these rows only. Algraf
// evaluates every chart, including the changes to the highlighted group.
const weather = {
  columns: ["day", "low", "high"],
  rows: [["Mon", "12", "24"], ["Tue", "15", "19"], ["Wed", "11", "22"], ["Thu", "18", "27"]],
  key: "day",
};
const sales = {
  columns: ["team", "quarter", "sales"],
  rows: [
    ["East", "Q1", "15"], ["East", "Q2", "22"], ["East", "Q3", "18"],
    ["West", "Q1", "20"], ["West", "Q2", "16"], ["West", "Q3", "26"],
  ],
  key: "team",
};

interface Variation {
  label: string;
  expression: string;
  geometry: string;
  step?: (row: string[]) => string;
  trace: (row: string[], group: string[][]) => string;
  takeaway: string;
}

export interface Lesson {
  name: string;
  symbol: string;
  question: string;
  explanation: string;
  table: typeof weather;
  definition: string;
  variations: Variation[];
}

const points = "Point(fill: day, size: 7, legend: false)";
const arrows = "Arrow(stroke: day, strokeWidth: 3, legend: false)";
const lines = 'Line(stroke: team, strokeWidth: 3, legend: false)\n        Point(fill: team, size: 5, legend: false)';
const teamValues = ([team]: string[], group: string[][]) =>
  `${team}   ${group.map(([, q, value]) => `(${q}, ${value})`).join("  ")}`;

export const lessons: Lesson[] = [
  {
    name: "Product", symbol: "*", table: weather,
    question: "Where does each day’s low temperature go?",
    explanation: "“pair with”. The first column gives the horizontal position, the second gives the vertical position. Both values come from the same row. Each pair gives Point one place to draw.",
    definition: "A product combines every alternative on the left with every alternative on the right within the same row. It keeps the axes in order. If each side offers one value, the result is one pair.",
    variations: [
      {
        label: "Day on x", expression: "day * low", geometry: points,
        step: ([day, low]) => `x is ${day}, y is ${low}`,
        trace: ([day, low]) => `(${day}, ${low})`,
        takeaway: "Read across to the day, then up to its low. The high column plays no part.",
      },
      {
        label: "Swap axes", expression: "low * day", geometry: points,
        step: ([day, low]) => `x is ${low}, y is ${day}`,
        trace: ([day, low]) => `(${low}, ${day})`,
        takeaway: "The first factor now puts temperature along the bottom. Each dot still belongs to the same day.",
      },
    ],
  },
  {
    name: "Choice", symbol: "+", table: weather,
    question: "How can one day contribute two points?",
    explanation: "“include both”. Keep the low and the high as separate observations on the same axis. Pair each one with its day. Algraf remembers which column each value came from.",
    definition: "Choice concatenates compatible alternatives in order. It preserves duplicates and gives each branch an identity, available as series. Each branch can supply a value even when the other one is missing.",
    variations: [
      {
        label: "Low and high", expression: "day * (low + high)", geometry: points,
        step: ([, low, high]) => `Keep both readings, ${low} and ${high}`,
        trace: ([day, low, high]) => `(${day}, ${low})  (${day}, ${high})`,
        takeaway: "The day repeats in both pairs. Four complete days give eight points.",
      },
      {
        label: "Repeat the low", expression: "day * (low + low)", geometry: points,
        step: ([, low]) => `Keep ${low} twice, once for each branch`,
        trace: ([day, low]) => `(${day}, ${low})  (${day}, ${low})`,
        takeaway: "There are still eight observations. Each pair of dots lands in exactly the same place, so you see only four.",
      },
    ],
  },
  {
    name: "Extent", symbol: "..", table: weather,
    question: "What if the whole temperature range matters?",
    explanation: "“from this lower bound through this upper bound”. A day now contributes one range. Interval draws a stroke spanning its two limits.",
    definition: "An extent is a closed interval on one ordered axis. Both ends must be present and the lower bound may equal the upper bound. Reversed bounds in the data cause a warning and the row is skipped.",
    variations: [
      {
        label: "Daily ranges", expression: "day * (low .. high)",
        geometry: "Interval(stroke: day, strokeWidth: 5, legend: false)",
        step: ([, low, high]) => `One range from ${low} through ${high}`,
        trace: ([day, low, high]) => `(${day}, [${low}, ${high}])`,
        takeaway: "The brackets include both ends. The stroke describes a span without saying which temperature happened first.",
      },
      {
        label: "Start at zero", expression: "day * (0 .. high)",
        geometry: "Interval(stroke: day, strokeWidth: 5, legend: false)",
        step: ([, , high]) => `One range from 0 through ${high}`,
        trace: ([day, , high]) => `(${day}, [0, ${high}])`,
        takeaway: "A bound can be a constant. All strokes share a baseline, so length now compares daily highs.",
      },
    ],
  },
  {
    name: "Connection", symbol: "->", table: weather,
    question: "How do you show a rise or a fall?",
    explanation: "“go from the first position to the second”. A connection gives Arrow a start and an end. Choose a direction to explore a rise or fall. Daily extremes alone cannot tell you which came first.",
    definition: "A connection is an ordered pair of compatible positions. Both endpoints must be valid. Reversing them reverses the direction, and reversing them again recovers the original connection.",
    variations: [
      {
        label: "Low to high", expression: "day * (low -> high)", geometry: arrows,
        step: ([, low, high]) => `Start at ${low} and finish at ${high}`,
        trace: ([day, low, high]) => `(${day}, ${low}) → (${day}, ${high})`,
        takeaway: "The day stays fixed at both ends. The arrowhead marks the high.",
      },
      {
        label: "Reverse direction", expression: "day * (high -> low)", geometry: arrows,
        step: ([, low, high]) => `Start at ${high} and finish at ${low}`,
        trace: ([day, low, high]) => `(${day}, ${high}) → (${day}, ${low})`,
        takeaway: "Both positions stay put. The arrow now ends at the low. A descending connection is perfectly valid.",
      },
    ],
  },
  {
    name: "Grouping", symbol: "by", table: sales,
    question: "Which sales figures belong on the same line?",
    explanation: "“work separately for each”. Both teams share the same axes. Line visits each team’s quarters in turn and starts a fresh trace when the team changes.",
    definition: "Grouping partitions the observations by equal key values within one plot. It preserves the axes and the observations. Another by refines each group using an additional key.",
    variations: [
      {
        label: "Group by team", expression: "quarter * sales by team", geometry: lines,
        step: ([team]) => `One path through the ${team} rows`,
        trace: teamValues,
        takeaway: "Each path connects three quarters of one team. Choose the other team to follow its path.",
      },
      {
        label: "Remove grouping", expression: "quarter * sales",
        geometry: 'Line(stroke: "#5b6873", strokeWidth: 2)\n        Point(fill: team, size: 5, legend: false)',
        trace: teamValues,
        takeaway: "Now one line crosses between teams. The dots still identify the same team, but the line treats all six observations as one series.",
      },
    ],
  },
  {
    name: "Nesting", symbol: "/", table: sales,
    question: "Where should each team get its own space?",
    explanation: "“inside each”. Put a whole plot on the left to repeat it inside each team’s panel. Put a category on the left within an axis to give it a slot inside each larger band.",
    definition: "Nesting a plot creates one plot per key. Nesting a category within a product gives one axis an outer key on the right and an inner key on the left. Neither form adds a physical axis.",
    variations: [
      {
        label: "Separate panels", expression: "(quarter * sales) / team", geometry: lines,
        step: ([team]) => `A whole plot for ${team}`,
        trace: teamValues,
        takeaway: "The parentheses put a complete plot inside each team. Compare this with by, which keeps both lines in one plot.",
      },
      {
        label: "Nested bands", expression: "(team / quarter) * sales",
        geometry: "Bar(fill: team, legend: false)",
        step: ([team]) => `A slot for ${team} in each quarter`,
        trace: teamValues,
        takeaway: "Each quarter now contains two team slots on a single axis. Read team / quarter as “team within quarter”.",
      },
    ],
  },
];

export function lessonExample(lesson: Lesson, variation: Variation, selected: string) {
  const { key, columns, rows } = lesson.table;
  const group = rows.filter(([value]) => value === selected);
  const colors = [...new Set(rows.map(([value]) => value))].map(value =>
    `"${value}" => "${value === selected ? "#126a60" : "#a7b7c2"}"`).join(", ");
  const scales = ["fill", "stroke"].filter(channel => variation.geometry.includes(`${channel}: ${key}`))
    .map(channel => `    Scale(${channel}: ${key}, range: [${colors}])\n`).join("");
  return {
    files: { "input.csv": [columns, ...rows].map(row => row.join(",")).join("\n") + "\n" },
    source: `Chart(data: "input.csv", width: 440, height: 270) {
    Theme(name: "minimal")
${scales}    Space(${variation.expression}) {
        ${variation.geometry}
    }
}`,
    step: variation.step?.(group[0]),
    trace: variation.trace(group[0], group),
  };
}


export function measurementFiles(files: Record<string, string>, missing: boolean) {
  if (!missing) return files;
  const name = "paired_measurements.csv";
  return { ...files, [name]: files[name].replace("1,15,12\n", "1,15,\n") };
}
