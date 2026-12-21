//! Native I/O and presentation for the graphical reasoning commands.
use crate::{
    cmd_source::SourceArgs,
    diagnostics,
    error::CliError,
    input::{driver_error, read_template_source},
};
use algraf_data::{DataFrame, Format, Table};
use algraf_driver::{document_charts, prepare_chart, OsDriverIo, PrepareOptions, SourceInput};
use algraf_reason::{
    compare_points, compare_semantics, explain, optimize, Explanation, Finding, Inputs, Relation,
    Requirement, Status,
};
use algraf_render::{load_image_assets_with_io, render, RenderOptions, Theme};
use algraf_semantics::{analyze_chart_with_tables, ChartIr};
use algraf_syntax::parse;
use clap::{Args, ValueEnum};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Args)]
pub(crate) struct Common {
    #[command(flatten)]
    args: SourceArgs,
    /// One-based chart index, required for multi-chart documents.
    #[arg(long)]
    chart: Option<usize>,
    /// Return machine-readable evidence.
    #[arg(long)]
    json: bool,
    /// Host units per unit of child mass.
    #[arg(long, default_value_t = 1.)]
    unit_factor: f64,
}
fn requirement_help() -> String {
    let names = algraf_semantics::discovery::REQUIREMENTS
        .iter()
        .map(|(name, arg, _)| format!("{name}{arg}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("Require a property. Repeat for conjunction. See `algraf describe verification`.\nValues: {names}.")
}

#[derive(Args)]
pub(crate) struct Assertions {
    /// Require a property. Repeat for conjunction.
    #[arg(
        long = "require",
        alias = "property",
        value_name = "PROPERTY",
        long_help = requirement_help()
    )]
    require: Vec<Requirement>,
    /// Limit verification to an authored space number from explain.
    #[arg(long)]
    space: Option<usize>,
}
#[derive(Args)]
pub(crate) struct Verify {
    #[command(flatten)]
    common: Common,
    #[command(flatten)]
    assertions: Assertions,
    /// Accept conditional results, keeping their premises in the report.
    #[arg(long)]
    accept_conditions: bool,
}
#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum Mode {
    Semantic,
    Points,
    Multiplicity,
    Svg,
}

#[derive(Args)]
pub(crate) struct Comparison {
    #[command(flatten)]
    common: Common,
    /// Second source. Omit for a property counterexample.
    other: Option<String>,
    /// Ordered semantics, point multiset, point count or actual SVG bytes.
    #[arg(long, value_enum, default_value = "semantic")]
    relation: Mode,
}
#[derive(Args)]
pub(crate) struct Counterexample {
    #[command(flatten)]
    pair: Comparison,
    #[command(flatten)]
    assertions: Assertions,
}

struct Document {
    source: String,
    input: SourceInput,
    ir: ChartIr,
    primary: DataFrame,
    tables: HashMap<String, DataFrame>,
    multi: bool,
}
fn validate(text: &str, label: &str, diags: &[algraf_core::Diagnostic]) -> Result<(), CliError> {
    if diagnostics::has_blocking(diags, false) {
        eprint!("{}", diagnostics::render_human(text, label, diags));
        return Err(CliError::Diagnostics);
    }
    Ok(())
}
impl Common {
    fn load(&self, other: Option<&str>) -> Result<Document, CliError> {
        if !self.unit_factor.is_finite() || self.unit_factor <= 0. {
            return Err(CliError::Usage(
                "--unit-factor must be finite and positive".into(),
            ));
        }
        let a = &self.args;
        let (source, input) = read_template_source(
            other.or(a.input.as_deref()),
            if other.is_none() {
                a.eval.as_deref()
            } else {
                None
            },
            &a.vars,
        )?;
        let parsed = parse(&source);
        validate(&source, &input.label(), parsed.diagnostics())?;
        let charts = document_charts(&parsed.syntax());
        let multi = charts.len() > 1;
        if multi && self.chart.is_none() {
            return Err(CliError::Usage("multiple charts, select --chart N".into()));
        }
        let chart = self
            .chart
            .unwrap_or(1)
            .checked_sub(1)
            .and_then(|i| charts.get(i))
            .ok_or_else(|| CliError::Usage("expected a valid one-based chart index".into()))?;
        let prepared = prepare_chart(
            chart,
            PrepareOptions {
                source_input: &input,
                base_dir: a.base_dir.as_deref(),
                data_override: a.data.as_deref(),
                data_format_override: a.data_format.map(Format::from),
                multi_chart: multi,
            },
        )
        .map_err(driver_error)?;
        validate(&source, &input.label(), &prepared.analysis.diagnostics)?;
        let ir = prepared
            .analysis
            .ir
            .ok_or_else(|| CliError::Internal("no analyzed chart".into()))?;
        let primary = prepared
            .primary
            .ok_or_else(|| CliError::Usage("provide a primary table with --data".into()))?
            .frame;
        let tables = prepared
            .named_tables
            .into_iter()
            .map(|n| (n.name, n.frame))
            .collect();
        Ok(Document {
            source,
            input,
            ir,
            primary,
            tables,
            multi,
        })
    }
}

impl Document {
    fn inputs(&self, c: &Common) -> Inputs<'_> {
        Inputs {
            ir: &self.ir,
            source: &self.source,
            primary: &self.primary,
            tables: &self.tables,
            unit_factor: c.unit_factor,
        }
    }
    fn explain(&self, c: &Common) -> Explanation {
        explain(&self.inputs(c))
    }
    fn svg(&self, c: &Common) -> Result<String, CliError> {
        let theme = self
            .ir
            .theme
            .as_ref()
            .map(Theme::from_ir)
            .unwrap_or_default();
        let assets = load_image_assets_with_io(
            &self.ir,
            &self.primary,
            &self.tables,
            &self.input,
            c.args.base_dir.as_deref(),
            &OsDriverIo,
        );
        validate(&self.source, &self.input.label(), &assets.diagnostics)?;
        let result = render(
            &self.ir,
            &self.primary,
            &theme,
            RenderOptions::default()
                .with_named_tables(&self.tables)
                .with_image_assets(&assets.assets),
        )
        .map_err(|e| CliError::Io(e.to_string()))?;
        validate(&self.source, &self.input.label(), &result.diagnostics)?;
        Ok(result.svg)
    }
}

fn output(v: Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(&v).expect("valid JSON value")
    )
}
fn print_finding(f: &Finding) {
    println!("  {:?}  {}  {}", f.status, f.property, f.reason);
    for condition in &f.conditions {
        println!("    Condition  {condition}");
    }
    if let Some(v) = &f.witness {
        println!("    Witness  {v}");
    }
}
fn finish(ok: bool) -> Result<(), CliError> {
    if ok {
        Ok(())
    } else {
        Err(CliError::Diagnostics)
    }
}

#[derive(Args)]
pub(crate) struct Explain {
    #[command(flatten)]
    common: Common,
    /// Trace one leaf by Partition output name and one-based row, e.g. cells:2.
    #[arg(long, value_name = "TABLE:ROW")]
    cell: Option<String>,
}

fn cell_selector(value: &str) -> Result<(&str, usize), CliError> {
    value
        .rsplit_once(':')
        .and_then(|(name, row)| Some((name, row.parse().ok()?)))
        .filter(|(name, row)| !name.is_empty() && *row > 0)
        .ok_or_else(|| {
            CliError::Usage("expected --cell TABLE:ROW with a one-based row, e.g. cells:2".into())
        })
}

fn area_share(fraction: f64, collapsed: bool) -> String {
    if fraction == 0. && !collapsed {
        return "positive (below numeric precision)".into();
    }
    let percent = fraction * 100.;
    if percent > 0. && percent < 0.0001 {
        format!("{percent:.4e}%")
    } else {
        let value = format!("{percent:.4}");
        format!("{}%", value.trim_end_matches('0').trim_end_matches('.'))
    }
}

pub(crate) fn explain_cmd(args: Explain) -> Result<(), CliError> {
    let c = args.common;
    let selected = args.cell.as_deref().map(cell_selector).transpose()?;
    let doc = c.load(None)?;
    let report = doc.explain(&c);
    let mut diagnostics = Vec::new();
    let partitions = algraf_render::partition_traces(
        &doc.ir,
        &doc.primary,
        &doc.tables,
        selected,
        &mut diagnostics,
    );
    validate(&doc.source, &doc.input.label(), &diagnostics)?;
    if let Some((name, row)) = selected {
        let cells = partitions
            .get(name)
            .ok_or_else(|| CliError::Usage(format!("no Partition output named `{name}`")))?;
        if cells.is_empty() {
            return Err(CliError::Usage(format!(
                "no row {row} in Partition output `{name}`"
            )));
        }
    }
    if c.json {
        let mut output_json = json!({"operation":"explain","status":"checked","spaces":report.spaces,"statistics":report.statistics});
        if !partitions.is_empty() {
            output_json["partitions"] = json!(partitions);
        }
        output(output_json);
        return Ok(());
    }
    for s in report.spaces.iter().filter(|_| selected.is_none()) {
        println!("Space {}  {}  [{}]", s.index, s.expression, s.table);
        println!(
            "  Dimensions  {} {:?}   Observations per complete row  {}",
            s.dimensions, s.domains, s.multiplicity
        );
        println!("  {} layers  {}", s.coordinates, s.calls.join(", "));
        if let Some(projection) = &s.projection {
            println!("  Projection  {projection}");
        }
        if !s.layer_groups.is_empty() {
            println!("  Layer groups  {}", s.layer_groups.join(", "));
        }
        println!(
            "  Groups {:?}   Panels {:?}   Order {:?}   Missing {}",
            s.groups, s.panels, s.order_by, s.missing
        );
        println!("  {}", s.observation_rule);
        if let Some(terms) = &s.point_terms {
            for term in terms {
                println!(
                    "  Point ({}) when valid  {}",
                    term.tuple.join(", "),
                    term.guard.iter().cloned().collect::<Vec<_>>().join(", ")
                );
            }
        }
        if let Some(n) = s.point_count {
            println!("  Eligible point positions  {n}");
        }
        for f in &s.properties {
            print_finding(f);
        }
        for g in &s.glyphs {
            println!(
                "  Glyph {}  {} → {}  ({})",
                g.name,
                g.parent,
                g.children.join(", "),
                g.scales
            );
            println!("  Host → child keys  {:?}", g.keys);
            println!(
                "  {} measure  {}",
                g.encoding,
                g.measure.as_deref().unwrap_or("fixed")
            );
            if let Some((lo, hi)) = g.domain {
                println!(
                    "  Domain  [{lo}, {hi}]{}",
                    if g.inferred_maximum {
                        " (inferred maximum)"
                    } else {
                        ""
                    }
                );
            }
            if let Some(angular) = &g.angular_measure {
                println!(
                    "  Angular measure  {angular}   Host units per child unit  {}",
                    g.unit_factor
                );
            }
            if let Some(k) = g.area_per_host_unit {
                println!("  Disk area per host unit  {k:.6} square pixels");
            }
            for share in &g.shares {
                println!(
                    "  {}  {:.2}% of mass   {:.2}% of sector area",
                    share.category,
                    share.mass_fraction * 100.,
                    share.area_fraction * 100.
                );
            }
            for f in &g.properties {
                print_finding(f);
            }
        }
    }
    for stat in &report.statistics {
        if let Some((name, cells)) = stat["output"]
            .as_str()
            .and_then(|n| partitions.get_key_value(n))
        {
            println!(
                "Partition {name} from {}",
                stat["input"].as_str().unwrap_or_default()
            );
            for cell in cells {
                println!(
                    "  {name}[{}]  input rows {:?}  area {}",
                    cell.row,
                    cell.input_rows,
                    area_share(cell.area_fraction, cell.collapsed)
                );
                for step in &cell.steps {
                    println!(
                        "    {}  {}={}  {}  {} / {}  [{} .. {}]  cumulative area {}",
                        step.axis,
                        step.key,
                        step.value,
                        step.weight.as_deref().unwrap_or("equal"),
                        step.allocation,
                        step.denominator,
                        step.interval[0],
                        step.interval[1],
                        area_share(step.area_fraction, step.allocation == 0.)
                    );
                }
                println!(
                    "    x [{} .. {}]  y [{} .. {}]  center ({}, {})",
                    cell.x0, cell.x1, cell.y0, cell.y1, cell.midx, cell.midy
                );
            }
        } else if selected.is_none() {
            println!("Statistic  {stat}");
        }
    }
    Ok(())
}

pub(crate) fn verify_cmd(v: Verify) -> Result<(), CliError> {
    check(v.common, v.assertions, v.accept_conditions, false)
}

fn check(c: Common, assertions: Assertions, accept: bool, counter: bool) -> Result<(), CliError> {
    let report = c.load(None)?.explain(&c);
    if assertions
        .space
        .is_some_and(|n| n == 0 || n > report.spaces.len())
    {
        return Err(CliError::Usage("invalid --space index, see explain".into()));
    }
    let checks = report.verify(assertions.space, &assertions.require);
    let status = [
        Status::Refuted,
        Status::Unknown,
        Status::Conditional,
        Status::Checked,
        Status::Proven,
    ]
    .into_iter()
    .find(|&v| checks.iter().any(|e| e.finding.status == v))
    .unwrap_or(Status::Unknown);
    let witness = checks.iter().find_map(|e| e.finding.witness.as_ref());
    let success = if counter {
        witness.is_some()
    } else {
        matches!(status, Status::Checked | Status::Proven)
            || accept && status == Status::Conditional
    };
    if c.json {
        output(json!({
            "operation": if counter { "counterexample" } else { "verify" },
            "status": status, "success": success,
            "checks": checks, "witness": witness,
        }));
    } else {
        for e in &checks {
            if let Some(space) = e.space {
                print!("Space {space} ");
            }
            if let Some(g) = &e.glyph {
                print!("Glyph {g} ");
            }
            print_finding(&e.finding);
        }
        if counter && !success {
            println!("No counterexample established.")
        }
        if !counter && status == Status::Conditional && !accept {
            println!("Review the conditions. Pass --accept-conditions to accept them explicitly.")
        }
    }
    finish(success)
}

pub(crate) fn counter_cmd(args: Counterexample) -> Result<(), CliError> {
    if args.pair.other.is_some() {
        if !args.assertions.require.is_empty() || args.assertions.space.is_some() {
            return Err(CliError::Usage(
                "use either two programs or one program with property requirements".into(),
            ));
        }
        compare_cmd(args.pair, true)
    } else {
        if args.pair.relation != Mode::Semantic {
            return Err(CliError::Usage("--relation needs two programs".into()));
        }
        check(args.pair.common, args.assertions, false, true)
    }
}

pub(crate) fn compare_cmd(args: Comparison, counter: bool) -> Result<(), CliError> {
    let c = &args.common;
    let Some(other) = args.other.as_deref() else {
        return Err(CliError::Usage("expected two source paths".into()));
    };
    if c.args.data.as_deref() == Some("-") || (c.args.input.as_deref() == Some("-") && other == "-")
    {
        return Err(CliError::Usage(
            "comparison cannot consume stdin twice, use a data path".into(),
        ));
    }
    let left = c.load(None)?;
    let right = c.load(Some(other))?;
    let f = match args.relation {
        Mode::Svg => {
            let a = left.svg(c)?;
            let b = right.svg(c)?;
            if a == b {
                Finding::new(
                    "svg",
                    Status::Checked,
                    "SVG bytes agree on these inputs only",
                )
            } else {
                let byte = a
                    .bytes()
                    .zip(b.bytes())
                    .position(|(l, r)| l != r)
                    .unwrap_or(a.len().min(b.len()));
                Finding::new("svg", Status::Refuted, "SVG differs on the supplied data")
                    .witness(json!({"byte":byte,"leftBytes":a.len(),"rightBytes":b.len()}))
            }
        }
        Mode::Semantic => compare_semantics(&left.inputs(c), &right.inputs(c)),
        mode => compare_points(
            &left.ir,
            &right.ir,
            match mode {
                Mode::Multiplicity => Relation::Multiplicity,
                Mode::Points => Relation::Points,
                _ => Relation::Semantic,
            },
        ),
    };
    let ok = if counter {
        f.witness.is_some()
    } else {
        matches!(f.status, Status::Proven | Status::Checked)
    };
    if c.json {
        output(json!({
            "operation": if counter { "counterexample" } else { "compare" },
            "relation": f.property, "status": f.status, "success": ok,
            "reason": f.reason, "conditions": f.conditions, "witness": f.witness,
        }));
    } else {
        print_finding(&f);
    }
    finish(ok)
}

pub(crate) fn optimize_cmd(c: Common) -> Result<(), CliError> {
    if !c.args.vars.is_empty() {
        return Err(CliError::Usage(
            "optimize requires unexpanded source without --var".into(),
        ));
    }
    let doc = c.load(None)?;
    if doc.multi {
        return Err(CliError::Usage("optimize expects one chart".into()));
    }
    let result = optimize(&doc.source)
        .ok_or_else(|| CliError::Internal("failed to certify proposed rewrite".into()))?;
    let parsed = parse(&result.source);
    validate(&result.source, &doc.input.label(), parsed.diagnostics())?;
    let chart = document_charts(&parsed.syntax())
        .into_iter()
        .next()
        .ok_or_else(|| CliError::Internal("rewrite lost chart".into()))?;
    let tables = doc
        .tables
        .iter()
        .map(|(k, t)| (k.clone(), t.schema().to_vec()))
        .collect();
    let checked = analyze_chart_with_tables(&chart, doc.primary.schema(), &tables);
    validate(&result.source, &doc.input.label(), &checked.diagnostics)?;
    if checked.ir.is_none() {
        return Err(CliError::Internal("rewrite failed type checking".into()));
    }
    if c.json {
        output(
            json!({"operation":"optimize","status":result.status,"edits":result.edits,"source":result.source}),
        );
    } else {
        print!("{}", result.source);
    }
    Ok(())
}
