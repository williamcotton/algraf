use std::fs;
use std::io::Cursor;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use algraf_render::{render_embedded, EmbeddedRenderOptions};
use arrow_array::{ArrayRef, Float64Array, Int64Array, RecordBatch, StringArray};
use arrow_ipc::writer::StreamWriter;
use arrow_schema::{DataType as ArrowDataType, Field, Schema};
use parquet::arrow::ArrowWriter;

const LANGUAGE_TEMPLATE: &str = include_str!("../templates/ALGRAF_LANGUAGE.md");
const TOOLING_TEMPLATE: &str = include_str!("../templates/ALGRAF_TOOLING.md");
const FULL_TEMPLATE: &str = include_str!("../templates/ALGRAF_LANG.md");

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_algraf")
}

#[test]
fn astronaut_overlay_matches_the_canonical_gallery_svg() {
    let chart = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/astronauts.ag");
    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected = fs::read_to_string(chart.with_extension("svg")).unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim_end(),
        expected.trim_end()
    );
}

fn composed_reference_template() -> String {
    format!("{LANGUAGE_TEMPLATE}\n{TOOLING_TEMPLATE}")
}

fn temp_dir(test: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("algraf-cli-{test}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path
}

fn write_fixture(dir: &Path) -> (PathBuf, PathBuf) {
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    fs::write(&data, "x,y,group\n1,2,a\n3,4,b\n").unwrap();
    fs::write(
        &chart,
        "Chart(data: \"data.csv\") {\n  Space(x * y) {\n    Point(fill: group)\n  }\n}\n",
    )
    .unwrap();
    (chart, data)
}

fn write_parquet_fixture(dir: &Path) -> (PathBuf, PathBuf) {
    let data = dir.join("points.parquet");
    let chart = dir.join("parquet.ag");
    let schema = Arc::new(Schema::new(vec![
        Field::new("x", ArrowDataType::Float64, false),
        Field::new("y", ArrowDataType::Float64, false),
        Field::new("group", ArrowDataType::Utf8, true),
    ]));
    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(Float64Array::from(vec![1.0, 2.0, 3.0, 4.0])) as ArrayRef,
            Arc::new(Float64Array::from(vec![3.0, 5.0, 4.0, 7.0])) as ArrayRef,
            Arc::new(StringArray::from(vec![
                Some("a"),
                Some("b"),
                Some("a"),
                Some("b"),
            ])) as ArrayRef,
        ],
    )
    .unwrap();
    let file = fs::File::create(&data).unwrap();
    let mut writer = ArrowWriter::try_new(file, schema, None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    fs::write(
        &chart,
        "Chart(data: Parquet(\"points.parquet\")) {\n  Space(x * y) {\n    Point(fill: group)\n  }\n}\n",
    )
    .unwrap();
    (chart, data)
}

fn arrow_stream_fixture() -> Vec<u8> {
    let schema = Arc::new(Schema::new(vec![
        Field::new("x", ArrowDataType::Float64, false),
        Field::new("y", ArrowDataType::Float64, false),
        Field::new("group", ArrowDataType::Utf8, true),
        Field::new("count", ArrowDataType::Int64, false),
    ]));
    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(Float64Array::from(vec![1.0, 2.0, 3.0, 4.0])) as ArrayRef,
            Arc::new(Float64Array::from(vec![3.0, 5.0, 4.0, 7.0])) as ArrayRef,
            Arc::new(StringArray::from(vec![
                Some("a"),
                Some("b"),
                Some("a"),
                Some("b"),
            ])) as ArrayRef,
            Arc::new(Int64Array::from(vec![1, 2, 3, 4])) as ArrayRef,
        ],
    )
    .unwrap();
    let mut bytes = Vec::new();
    let mut writer = StreamWriter::try_new(&mut bytes, &schema).unwrap();
    writer.write(&batch).unwrap();
    writer.finish().unwrap();
    drop(writer);
    bytes
}

fn data_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../algraf-data/tests/fixtures")
        .join(name)
}

#[test]
fn render_writes_svg_to_stdout() {
    let dir = temp_dir("render");
    let (chart, _) = write_fixture(&dir);

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("<svg"));
}

#[test]
fn schema_and_render_accept_native_parquet_sources() {
    let dir = temp_dir("parquet-source");
    let (chart, _) = write_parquet_fixture(&dir);

    let schema = Command::new(bin())
        .arg("schema")
        .arg(&chart)
        .arg("--json")
        .output()
        .unwrap();
    assert!(schema.status.success(), "stderr: {}", stderr(&schema));
    let schema_json = stdout(&schema);
    assert!(schema_json.contains("\"name\": \"x\""));
    assert!(schema_json.contains("\"type\": \"float\""));

    let rendered = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .output()
        .unwrap();
    assert!(rendered.status.success(), "stderr: {}", stderr(&rendered));
    assert!(stdout(&rendered).contains("<svg"));
}

#[test]
fn render_interactive_embeds_script_only_with_flag() {
    let dir = temp_dir("render-interactive");
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    fs::write(&data, "x,y,group\n1,2,a\n3,4,b\n").unwrap();
    fs::write(
        &chart,
        "Chart(data: \"data.csv\") {\n  Space(x * y) {\n    Point(tooltip: [group], highlight: \"group\")\n  }\n}\n",
    )
    .unwrap();

    let plain = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .output()
        .unwrap();
    assert!(plain.status.success(), "stderr: {}", stderr(&plain));
    let plain_svg = stdout(&plain);
    // Static affordances are present without the opt-in; the script is not.
    assert!(plain_svg.contains("data-algraf-highlight=\"a\""));
    assert!(!plain_svg.contains("<script"));

    let interactive = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--interactive")
        .output()
        .unwrap();
    assert!(
        interactive.status.success(),
        "stderr: {}",
        stderr(&interactive)
    );
    assert!(stdout(&interactive).contains("<script"));
}

#[test]
fn render_draw_list_writes_json_to_stdout() {
    let dir = temp_dir("render-draw-list");
    let (chart, _) = write_fixture(&dir);

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--format")
        .arg("draw-list")
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    // A draw list, not SVG.
    assert!(!out.contains("<svg"));
    assert!(out.starts_with("{\"width\":"));
    assert!(out.contains("\"interactions\":{\"version\":1"));
    assert!(out.contains("\"role\":\"background\""));
    assert!(out.contains("\"role\":\"plot-area\""));
}

#[test]
fn render_metadata_writes_interaction_sidecar() {
    let dir = temp_dir("render-metadata");
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    let svg = dir.join("chart.svg");
    let metadata = dir.join("chart.meta.json");
    fs::write(&data, "x,y,group\n1,2,a\n3,4,b\n").unwrap();
    fs::write(
        &chart,
        "Chart(data: \"data.csv\") {\n  Space(x * y) {\n    Point(tooltip: [group, y], highlight: \"group\")\n    On(event: \"click\", emit: group)\n  }\n}\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--output")
        .arg(&svg)
        .arg("--metadata")
        .arg(&metadata)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).is_empty());
    assert!(fs::read_to_string(svg).unwrap().contains("<svg"));

    let sidecar = fs::read_to_string(metadata).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&sidecar).unwrap();
    assert_eq!(parsed["version"], 1);
    assert_eq!(parsed["marks"][0]["tooltip"][0]["label"], "group");
    assert_eq!(parsed["marks"][0]["groups"]["group"], "a");
    assert_eq!(parsed["marks"][0]["interaction"]["event"], "click");
    assert_eq!(parsed["marks"][0]["interaction"]["emit_field"], "group");
    assert_eq!(parsed["groups"]["group"], serde_json::json!(["a", "b"]));
}

#[test]
fn render_svg_json_format_derives_sidecar_path() {
    let dir = temp_dir("render-svg-json");
    let (chart, _) = write_fixture(&dir);
    let base = dir.join("chart");

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--format")
        .arg("svg+json")
        .arg("--output")
        .arg(&base)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(dir.join("chart.svg").exists());
    let metadata = dir.join("chart.meta.json");
    assert!(metadata.exists());
    assert!(fs::read_to_string(metadata)
        .unwrap()
        .starts_with("{\"version\":1,\"plot_rect\":"));
}

#[test]
fn render_raster_writes_png_from_scene_model() {
    let dir = temp_dir("render-raster");
    let (chart, _) = write_fixture(&dir);
    let out_path = dir.join("out.png");

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--format")
        .arg("raster")
        .arg("--output")
        .arg(&out_path)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let bytes = fs::read(&out_path).unwrap();
    // PNG magic number.
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn render_debug_flags_add_deterministic_svg_content() {
    let dir = temp_dir("render-debug");
    let (chart, _) = write_fixture(&dir);

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--emit-metadata")
        .arg("--debug-layout")
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("<!-- algraf metadata:"));
    assert!(out.contains("class=\"algraf-debug-layout\""));
}

#[test]
fn render_writes_png_when_output_extension_is_png() {
    let dir = temp_dir("render-png");
    let (chart, _) = write_fixture(&dir);
    let png = dir.join("chart.png");

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--output")
        .arg(&png)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).is_empty());
    let bytes = fs::read(png).unwrap();
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    let (width, height, pixel_dims) = read_png_info(&bytes);
    assert_eq!((width, height), (1600, 1040));
    assert_eq!(pixel_dims.unwrap().xppu, pixels_per_meter(192));
}

#[test]
fn render_png_scale_and_dpi_are_configurable() {
    let dir = temp_dir("render-png-scale");
    let (chart, _) = write_fixture(&dir);
    let png = dir.join("chart.png");

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--output")
        .arg(&png)
        .arg("--png-scale")
        .arg("1")
        .arg("--png-dpi")
        .arg("300")
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let bytes = fs::read(png).unwrap();
    let (width, height, pixel_dims) = read_png_info(&bytes);
    assert_eq!((width, height), (800, 520));
    assert_eq!(pixel_dims.unwrap().xppu, pixels_per_meter(300));
}

#[test]
fn committed_examples_check_and_render() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out_dir = temp_dir("examples-render");
    let examples = [
        "scatter",
        "line",
        "grouped_bar",
        "stacked_bar",
        "fill_bar",
        "heatmap",
        "histogram",
        "histogram_direct",
        "facet",
        "connected_scatter",
        "barcode",
        "floating",
        "smooth",
        "boxplot",
        "ribbon",
        "violin",
        "freqpoly",
        "derived_chain",
        "gradient",
        "group_line",
        "shapes",
        "penguin_channels",
        "bin2d",
        "hexbin",
        "reference",
    ];

    for name in examples {
        let chart = repo.join("examples").join(format!("{name}.ag"));
        let check = Command::new(bin())
            .arg("check")
            .arg(&chart)
            .output()
            .unwrap();
        assert!(
            check.status.success(),
            "{name} check stderr: {}",
            stderr(&check)
        );

        let svg = out_dir.join(format!("{name}.svg"));
        let render = Command::new(bin())
            .arg("render")
            .arg(&chart)
            .arg("--output")
            .arg(&svg)
            .output()
            .unwrap();
        assert!(
            render.status.success(),
            "{name} render stderr: {}",
            stderr(&render)
        );
        assert!(fs::read_to_string(svg).unwrap().contains("<svg"));

        let png = out_dir.join(format!("{name}.png"));
        let render_png = Command::new(bin())
            .arg("render")
            .arg(&chart)
            .arg("--output")
            .arg(&png)
            .output()
            .unwrap();
        assert!(
            render_png.status.success(),
            "{name} PNG render stderr: {}",
            stderr(&render_png)
        );
        assert!(fs::read(png).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}

#[test]
fn schema_reads_source_from_stdin_once() {
    let dir = temp_dir("schema-stdin");
    let _ = write_fixture(&dir);
    let source = "Chart(data: \"data.csv\") {\n  Space(x * y) { Point() }\n}\n";

    let mut child = Command::new(bin())
        .arg("schema")
        .arg("-")
        .arg("--json")
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("\"name\": \"x\""), "stdout: {out}");
}

#[test]
fn missing_chart_data_is_a_diagnostic() {
    let dir = temp_dir("missing-data");
    let chart = dir.join("chart.ag");
    fs::write(&chart, "Chart() {}\n").unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert!(stderr(&output).contains("E1001"));
}

#[test]
fn data_flag_does_not_replace_missing_chart_data() {
    let dir = temp_dir("data-override-missing");
    let chart = dir.join("chart.ag");
    let data = dir.join("data.csv");
    fs::write(&chart, "Chart() {}\n").unwrap();
    fs::write(&data, "x,y\n1,2\n").unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .arg("--data")
        .arg(&data)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert!(stderr(&output).contains("E1001"));
}

#[test]
fn source_and_caller_data_cannot_both_read_from_stdin() {
    let source = "Chart(data: \"ignored.csv\") {\n  Space(x * y) { Point() }\n}\n";
    let mut child = Command::new(bin())
        .arg("render")
        .arg("-")
        .arg("--data")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();

    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert!(stderr(&output).contains("cannot read both source and caller-provided data from stdin"));
}

#[test]
fn check_stdin_source_conflict_does_not_report_unknown_columns() {
    let source = "Chart(data: stdin) {\n  Space(x * y) { Point() }\n}\n";
    let mut child = Command::new(bin())
        .arg("check")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let err = stderr(&output);

    assert_eq!(output.status.code(), Some(1), "stderr: {err}");
    assert!(err.contains("Chart(data: stdin) but source was also read from stdin"));
    assert!(!err.contains("unknown column"), "stderr: {err}");
}

#[test]
fn render_eval_uses_stdin_for_json_input_and_variables() {
    let source = r##"Chart(data: input, width: 320, height: 220) {
  Space(x * y) {
    Line(stroke: "${color}", strokeWidth: ${size})
    Point(fill: "${color}", size: ${size})
  }
}
"##;
    let mut child = Command::new(bin())
        .arg("render")
        .arg("--eval")
        .arg(source)
        .arg("--data")
        .arg("-")
        .arg("--data-format")
        .arg("json")
        .arg("--var")
        .arg("color=#e74c3c")
        .arg("--var")
        .arg("size=3")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"[{"x":1,"y":2},{"x":3,"y":4}]"#)
        .unwrap();
    let output = child.wait_with_output().unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("<svg"));
    assert!(out.contains("#e74c3c"));

    let facade = render_embedded(
        source,
        br#"[{"x":1,"y":2},{"x":3,"y":4}]"#,
        EmbeddedRenderOptions {
            data_format: algraf_data::Format::Json,
            variables: [
                ("color".to_string(), "#e74c3c".to_string()),
                ("size".to_string(), "3".to_string()),
            ]
            .into_iter()
            .collect(),
            ..EmbeddedRenderOptions::default()
        },
    )
    .unwrap();
    assert_eq!(out, facade.svg().unwrap());
}

#[test]
fn shared_source_args_cover_file_eval_data_override_and_vars() {
    let dir = temp_dir("shared-source-args");
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    fs::write(&data, "x,y\n1,2\n3,4\n").unwrap();
    fs::write(
        &chart,
        "Chart(data: \"data.csv\") {\n  Space(x * y) { Point() }\n}\n",
    )
    .unwrap();

    let check = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .output()
        .unwrap();
    assert!(check.status.success(), "stderr: {}", stderr(&check));

    let schema = Command::new(bin())
        .arg("schema")
        .arg("--eval")
        .arg("Chart(data: \"missing.csv\") { Space(x * y) { Point() } }")
        .arg("--data")
        .arg(&data)
        .arg("--data-format")
        .arg("csv")
        .arg("--json")
        .output()
        .unwrap();
    assert!(schema.status.success(), "stderr: {}", stderr(&schema));
    assert!(stdout(&schema).contains("\"name\": \"x\""));

    let ir = Command::new(bin())
        .arg("ir")
        .arg("--eval")
        .arg("Chart(data: ${path}) { Space(x * y) { Point() } }")
        .arg("--base-dir")
        .arg(&dir)
        .arg("--var")
        .arg("path=\"data.csv\"")
        .output()
        .unwrap();
    assert!(ir.status.success(), "stderr: {}", stderr(&ir));
}

#[test]
fn source_placeholders_require_cli_variables() {
    let source = "Chart(data: \"p.csv\") {\n  Space(x * y) { Point(stroke: ${color}) }\n}\n";
    let output = Command::new(bin())
        .arg("ast")
        .arg("--eval")
        .arg(source)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let err = stderr(&output);

    assert_eq!(output.status.code(), Some(2), "stderr: {err}");
    assert!(
        err.contains("undefined variable \"color\""),
        "stderr: {err}"
    );
}

#[test]
fn render_eval_accepts_arrow_stream_stdin_explicit_and_sniffed() {
    let source = "Chart(data: input) {\n  Space(x * y) {\n    Point(fill: group)\n  }\n}\n";
    for args in [
        vec!["--data", "-", "--data-format", "arrow-stream"],
        vec!["--data", "-"],
    ] {
        let mut child = Command::new(bin())
            .arg("render")
            .arg("--eval")
            .arg(source)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&arrow_stream_fixture())
            .unwrap();
        let output = child.wait_with_output().unwrap();

        assert!(output.status.success(), "stderr: {}", stderr(&output));
        assert!(stdout(&output).contains("<svg"));
    }
}

#[test]
fn schema_accepts_arrow_stream_stdin_and_alias() {
    let source = "Chart(data: input) {\n  Space(x * y) { Point() }\n}\n";
    let mut child = Command::new(bin())
        .arg("schema")
        .arg("--eval")
        .arg(source)
        .arg("--json")
        .arg("--data")
        .arg("-")
        .arg("--data-format")
        .arg("arrow")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(&arrow_stream_fixture())
        .unwrap();
    let output = child.wait_with_output().unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("\"name\": \"x\""), "stdout: {out}");
    assert!(out.contains("\"type\": \"float\""), "stdout: {out}");
    assert!(out.contains("\"name\": \"count\""), "stdout: {out}");
    assert!(out.contains("\"type\": \"integer\""), "stdout: {out}");
}

#[test]
fn sniffed_arrow_file_is_a_registered_diagnostic() {
    let source = "Chart(data: input) {\n  Space(x * y) { Point() }\n}\n";
    let mut child = Command::new(bin())
        .arg("check")
        .arg("--eval")
        .arg(source)
        .arg("--data")
        .arg("-")
        .arg("--json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"ARROW1\0\0")
        .unwrap();
    let output = child.wait_with_output().unwrap();

    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("\"code\": \"E1022\""), "stdout: {out}");
    assert!(stderr(&output).is_empty(), "stderr: {}", stderr(&output));
}

#[test]
fn eval_conflicts_with_positional_source() {
    let dir = temp_dir("eval-conflict");
    let (chart, _) = write_fixture(&dir);

    let output = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .arg("--eval")
        .arg("Chart(data: input) {}")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert!(
        stderr(&output).contains("cannot be used with"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn bad_data_format_is_a_usage_error() {
    let output = Command::new(bin())
        .arg("schema")
        .arg("--eval")
        .arg("Chart(data: input) {}")
        .arg("--data")
        .arg("-")
        .arg("--data-format")
        .arg("yaml")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert!(stderr(&output).contains("invalid value"));
}

#[test]
fn check_loads_named_geojson_table_constructor() {
    let dir = temp_dir("named-geojson-table");
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    fs::write(&data, "x,y\n1,2\n").unwrap();
    let geojson = data_fixture("tiny.geojson");
    fs::write(
        &chart,
        format!(
            "Chart(data: \"data.csv\") {{\n  Table shapes = GeoJson(\"{}\")\n  Space(geom, data: shapes) {{ Geo() }}\n}}\n",
            geojson.display()
        ),
    )
    .unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
}

#[test]
fn check_emits_data_warning_in_human_output_but_not_json() {
    let dir = temp_dir("data-warning");
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    // A column mixing naive and offset-aware datetimes raises a data inference
    // warning (spec §10.3). The warning has no source span, so it prints as a
    // plain `warning:` line in human output and is omitted from JSON.
    fs::write(&data, "t\n2020-01-01T00:00:00Z\n2020-01-01T00:00:00\n").unwrap();
    fs::write(
        &chart,
        "Chart(data: \"data.csv\") {\n  Space(t) {\n    Point()\n  }\n}\n",
    )
    .unwrap();

    let human = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .output()
        .unwrap();
    assert!(human.status.success(), "stderr: {}", stderr(&human));
    assert!(
        stderr(&human).contains("warning: column mixes naive and offset-aware datetime values"),
        "stderr: {}",
        stderr(&human)
    );

    let json = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .arg("--json")
        .output()
        .unwrap();
    assert!(json.status.success(), "stderr: {}", stderr(&json));
    assert!(
        !stdout(&json).contains("naive and offset-aware"),
        "data warnings must not appear in JSON diagnostics: {}",
        stdout(&json)
    );

    // --strict promotes the data warning to a failure.
    let strict = Command::new(bin())
        .arg("check")
        .arg(&chart)
        .arg("--strict")
        .output()
        .unwrap();
    assert!(!strict.status.success());
}

#[test]
fn init_codex_creates_language_reference_and_agents_file() {
    let dir = temp_dir("init-codex");

    let output = Command::new(bin())
        .arg("init")
        .arg("--codex")
        .arg(&dir)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let lang = fs::read_to_string(dir.join("ALGRAF_LANG.md")).unwrap();
    assert_eq!(lang, composed_reference_template());
    assert!(lang.contains("# Algraf Language Reference"));
    assert!(lang.contains("Algraf is not JavaScript, Python"));
    let agents = fs::read_to_string(dir.join("AGENTS.md")).unwrap();
    assert!(agents.contains("ALGRAF_LANG.md"));
    assert!(!dir.join("CLAUDE.md").exists());
}

#[test]
fn language_reference_templates_compose_full_reference_without_tooling_drift() {
    assert_eq!(FULL_TEMPLATE, composed_reference_template());
    assert!(LANGUAGE_TEMPLATE.contains("## Complete Geometry Property Reference"));
    assert!(!LANGUAGE_TEMPLATE.contains("## CLI Commands"));
    assert!(!LANGUAGE_TEMPLATE.contains("## Project Agent Setup"));
    assert!(TOOLING_TEMPLATE.contains("## CLI Commands"));
    assert!(TOOLING_TEMPLATE.contains("## Project Agent Setup"));
    assert!(FULL_TEMPLATE.contains("## Complete Geometry Property Reference"));
    assert!(FULL_TEMPLATE.contains("## CLI Commands"));
    assert!(FULL_TEMPLATE.contains("## Project Agent Setup"));
}

#[test]
fn init_claude_and_agy_share_language_reference() {
    let dir = temp_dir("init-claude-agy");

    let output = Command::new(bin())
        .arg("init")
        .arg("--claude")
        .arg("--agy")
        .arg(&dir)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(dir.join("ALGRAF_LANG.md").exists());
    assert!(fs::read_to_string(dir.join("AGENTS.md"))
        .unwrap()
        .contains("ALGRAF_LANG.md"));
    assert!(fs::read_to_string(dir.join("CLAUDE.md"))
        .unwrap()
        .contains("ALGRAF_LANG.md"));
}

#[test]
fn init_appends_to_existing_agents_file_without_overwriting() {
    let dir = temp_dir("init-existing-agents");
    let agents_path = dir.join("AGENTS.md");
    fs::write(&agents_path, "# Existing\n\nKeep this line.\n").unwrap();

    let output = Command::new(bin())
        .arg("init")
        .arg("--agy")
        .arg(&dir)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let agents = fs::read_to_string(agents_path).unwrap();
    assert!(agents.contains("Keep this line."));
    assert!(agents.contains("ALGRAF_LANG.md"));
}

#[test]
fn init_refuses_to_overwrite_existing_language_reference() {
    let dir = temp_dir("init-existing-lang");
    fs::write(dir.join("ALGRAF_LANG.md"), "custom\n").unwrap();

    let output = Command::new(bin())
        .arg("init")
        .arg("--codex")
        .arg(&dir)
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("refusing to overwrite"),
        "stderr: {}",
        stderr(&output)
    );
    assert_eq!(
        fs::read_to_string(dir.join("ALGRAF_LANG.md")).unwrap(),
        "custom\n"
    );
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn read_png_info(bytes: &[u8]) -> (u32, u32, Option<png::PixelDimensions>) {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let reader = decoder.read_info().unwrap();
    let info = reader.info();
    (info.width, info.height, info.pixel_dims)
}

fn pixels_per_meter(dpi: u32) -> u32 {
    (f64::from(dpi) / 0.0254).round() as u32
}

#[test]
fn render_multi_chart_writes_one_file_per_chart() {
    let dir = temp_dir("render-multi");
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    fs::write(&data, "x,y,group\n1,2,a\n3,4,b\n").unwrap();
    fs::write(
        &chart,
        "Chart(data: \"data.csv\") {\n  Space(x * y) { Point() }\n}\nChart(data: \"data.csv\") {\n  Space(x * y) { Line() }\n}\n",
    )
    .unwrap();
    let out = dir.join("out.svg");

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .arg("--output")
        .arg(&out)
        .output()
        .unwrap();

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(dir.join("out-1.svg").exists(), "first chart output");
    assert!(dir.join("out-2.svg").exists(), "second chart output");
    assert!(!out.exists(), "no verbatim file when multiple charts");
}

#[test]
fn render_multi_chart_to_stdout_is_a_usage_error() {
    let dir = temp_dir("render-multi-stdout");
    let data = dir.join("data.csv");
    let chart = dir.join("chart.ag");
    fs::write(&data, "x,y\n1,2\n3,4\n").unwrap();
    fs::write(
        &chart,
        "Chart(data: \"data.csv\") {\n  Space(x * y) { Point() }\n}\nChart(data: \"data.csv\") {\n  Space(x * y) { Line() }\n}\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .arg("render")
        .arg(&chart)
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("2 charts"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn structural_inspection_retains_source_scope_occurrences_and_byte_spans() {
    let inspect = |command: &str, name: &str| {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(name);
        let out = Command::new(bin())
            .arg(command)
            .arg(&file)
            .arg("--json")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    let ast = inspect("ast", "temperature_intervals.ag");
    let src = include_str!("../../../examples/temperature_intervals.ag");
    fn find_interval(value: &serde_json::Value) -> Option<&serde_json::Value> {
        if value["text"] == ".." {
            return Some(value);
        }
        value["children"].as_array()?.iter().find_map(find_interval)
    }
    let offset = src.find("..").unwrap();
    assert_eq!(
        find_interval(&ast).unwrap()["span"],
        serde_json::json!({"start":offset,"end":offset+2})
    );
    let ir = inspect("ir", "tagged_temperatures.ag");
    assert_eq!(ir["structural"], true);
    assert_eq!(
        ir["observations"][0]["labels"],
        serde_json::json!(["low", "high"])
    );
    assert_eq!(ir["observations"][0]["armMajor"], false);
    let panel = &ir["spaces"][0];
    assert_eq!(panel["facet"]["name"], "city");
    assert_eq!(panel["dimensions"], 2);
    assert_eq!(panel["geometries"][0]["groups"][0]["name"], "series");
    let glyph = inspect("ir", "city_histograms.ag");
    assert_eq!(glyph["structural"], true);
    assert_eq!(inspect("ir", "dodged_histogram.ag")["structural"], true);
    let bins = &glyph["derivedTables"][0];
    assert_eq!(bins["data"]["name"], "readings");
    assert_eq!(bins["scope"]["kind"], "glyph");
    assert_eq!(bins["scope"]["keys"][0]["name"], "city");
    assert_eq!(bins["scope"]["scales"], "shared");
}

fn partition_report(dir: &Path, steps: &str) -> serde_json::Value {
    let source = format!(
        r#"Chart(data: "data.csv") {{
        Derive cells = Partition(steps: [{steps}])
        Space(midx * midy, data: cells) {{ Point() }}
    }}"#
    );
    fs::write(dir.join("cells.ag"), source).unwrap();
    let out = Command::new(bin())
        .current_dir(dir)
        .args(["explain", "cells.ag", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{steps}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    report["partitions"]["cells"].clone()
}

#[test]
fn partition_preserves_positive_membership_after_rounding_and_validates_descendants() {
    let dir = temp_dir("partition-tiny");
    let csv =
        "team,part,unit,weight,last\nA,normal,one,1,1\nB,small,two,1e-18,0\nB,large,three,1,1\n";
    fs::write(dir.join("data.csv"), csv).unwrap();
    for x in ["x", "y"] {
        for y in ["x", "y"] {
            for z in ["x", "y"] {
                let steps =
                    format!("Split({x}: team), Split({y}: part, weight: weight), Split({z}: unit)");
                let cells = partition_report(&dir, &steps);
                assert_eq!(cells.as_array().unwrap().len(), 3);
                let tiny = &cells[1];
                assert_eq!(tiny["inputRows"], serde_json::json!([2]));
                assert_eq!(tiny["steps"][2]["value"], "two");
                assert_eq!(tiny["areaFraction"], 5e-19);
                assert_eq!(tiny[format!("{y}0")] == tiny[format!("{y}1")], x == y);
                let chart = dir.join("cells.ag");
                let bad = fs::read_to_string(&chart)
                    .unwrap()
                    .replace(": unit)", ": unit, weight: last)");
                fs::write(&chart, bad).unwrap();
                for command in ["render", "explain"] {
                    let out = Command::new(bin())
                        .arg(command)
                        .arg(&chart)
                        .output()
                        .unwrap();
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    assert!(
                        !out.status.success()
                            && stderr.contains("E1401")
                            && stderr.contains("team=\"B\" / part=\"small\"")
                            && stderr.contains("last"),
                        "{steps}: {stderr}"
                    );
                }
            }
        }
    }
    fs::write(
        dir.join("data.csv"),
        csv.replace("1e-18", "1e-300")
            .replace("three,1,", "three,1e300,"),
    )
    .unwrap();
    let cells = partition_report(
        &dir,
        "Split(x: team), Split(y: part, weight: weight), Split(x: unit)",
    );
    assert_eq!(cells[1]["steps"][1]["allocation"], 1e-300);
    assert_eq!(cells[1]["areaFraction"], 0.);
    assert_eq!(cells[1]["collapsed"], false);
    assert_eq!(cells[1]["steps"][2]["value"], "two");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn partition_local_fractions_are_axis_invariant_for_equal_and_weighted_splits() {
    let dir = temp_dir("partition-axes");
    let csv = include_str!("../../../examples/compiler_hierarchy.csv");
    fs::write(dir.join("data.csv"), csv).unwrap();
    for first in ["", ", weight: lines"] {
        for second in ["", ", weight: lines"] {
            let width = if first.is_empty() { 0.5 } else { 0.6 };
            let heights = if second.is_empty() {
                [0.5; 4]
            } else {
                [1. / 3., 2. / 3., 5. / 8., 3. / 8.]
            };
            for x in ["x", "y"] {
                for y in ["x", "y"] {
                    let steps =
                        format!("Split({x}: subsystem{first}), Split({y}: component{second})");
                    let cells = partition_report(&dir, &steps);
                    let mut total = 0.;
                    for (i, height) in heights.iter().enumerate() {
                        let cell = &cells[i];
                        let expected = height * if i < 2 { width } else { 1. - width };
                        let n = |key: &str| cell[key].as_f64().unwrap();
                        let area = (n("x1") - n("x0")) * (n("y1") - n("y0"));
                        assert!((area - expected).abs() < 1e-14, "{steps} {i}");
                        assert!((n("areaFraction") - expected).abs() < 1e-14);
                        assert!((n("midx") - (n("x0") + n("x1")) / 2.).abs() < 1e-14);
                        assert!((n("midy") - (n("y0") + n("y1")) / 2.).abs() < 1e-14);
                        total += area;
                    }
                    assert!((total - 1.).abs() < 1e-14);
                }
            }
        }
    }
    let steps = "Split(x: subsystem, weight: lines), Split(y: component, weight: lines)";
    let original = partition_report(&dir, steps);
    fs::write(
        dir.join("data.csv"),
        csv.replace("Parser,4000", "Parser,1500\nFront end,Parser,2500"),
    )
    .unwrap();
    let refined = partition_report(&dir, steps);
    assert_eq!(refined[1]["inputRows"], serde_json::json!([2, 3]));
    assert_eq!(refined[1]["steps"][1]["allocation"], 4000.);
    assert_eq!(refined[1]["steps"][1]["denominator"], 6000.);
    for i in 0..4 {
        for key in ["x0", "x1", "y0", "y1", "midx", "midy", "areaFraction"] {
            assert_eq!(original[i][key], refined[i][key]);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn partition_distinguishes_true_zero_from_missing_or_invalid_data() {
    let dir = temp_dir("partition-zero");
    let steps = "Split(x: team, weight: amount), Split(y: part, weight: amount)";
    fs::write(
        dir.join("data.csv"),
        "team,part,amount\nZ,2,1\nB,3,0\nZ,1,0\nA,4,1\n",
    )
    .unwrap();
    let cells = partition_report(&dir, steps);
    assert_eq!(cells.as_array().unwrap().len(), 3);
    assert_eq!(cells[0]["steps"][0]["value"], "Z");
    assert_eq!(cells[1]["steps"][1]["value"], 1);
    assert_eq!(cells[1]["inputRows"], serde_json::json!([3]));
    assert_eq!(cells[1]["y0"], cells[1]["y1"]);
    assert_eq!(cells[1]["collapsed"], true);
    assert_eq!(cells[2]["steps"][0]["value"], "A");
    for (row, key) in [
        ("B,,0", "part"),
        ("B,3,-1", "amount"),
        ("B,3,NaN", "amount"),
        (",3,1", "team"),
        ("B,3,", "amount"),
    ] {
        fs::write(
            dir.join("data.csv"),
            format!("team,part,amount\nZ,2,1\n{row}\n"),
        )
        .unwrap();
        let out = Command::new(bin())
            .current_dir(&dir)
            .args(["explain", "cells.ag"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success()
                && stderr.contains("E1401")
                && stderr.contains(key)
                && stderr.contains("input row 2"),
            "{stderr}"
        );
    }
    fs::write(dir.join("data.csv"), "team,part,amount\n").unwrap();
    assert_eq!(partition_report(&dir, steps), serde_json::json!([]));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn partition_cell_selector_and_distinct_headings_follow_the_materialized_table() {
    let dir = temp_dir("partition-headings");
    let csv = include_str!("../../../examples/compiler_hierarchy.csv");
    let chart = include_str!("../../../examples/treemap.ag");
    fs::write(dir.join("compiler_hierarchy.csv"), csv).unwrap();
    fs::write(dir.join("chart.ag"), chart).unwrap();
    let run = |args: &[&str]| {
        Command::new(bin())
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    let result = run(&["explain", "chart.ag", "--cell", "cells:2"]);
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("input rows [2]  area 40%") && text.contains("4000 / 6000"));
    assert!(!text.contains("Lexer") && !text.contains("cells[3]"));
    for bad in ["cells", "cells:0", "cells:5", "headings:1"] {
        let result = run(&["explain", "chart.ag", "--cell", bad]);
        assert_eq!(result.status.code(), Some(2), "{bad}");
    }
    for (axis, count) in [("y", 1), ("x", 2)] {
        fs::write(
            dir.join("chart.ag"),
            chart.replace("Split(y:", &format!("Split({axis}:")),
        )
        .unwrap();
        let output = run(&["render", "chart.ag"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let svg = String::from_utf8(output.stdout).unwrap();
        assert_eq!(svg.matches(">Front end</text>").count(), count);
        assert_eq!(svg.matches(">Back end</text>").count(), count);
        assert_eq!(svg.matches(">Parser</text>").count(), 1);
    }

    // A named input with a different primary schema, followed by a
    // chart-scoped transform. Explain must read the same input as render.
    fs::write(dir.join("other.csv"), "id\n1\n").unwrap();
    let chained = chart
        .replace("data: \"compiler_hierarchy.csv\"", "data: \"other.csv\"")
        .replace(
            "Derive cells =",
            r#"Table modules = "compiler_hierarchy.csv"
            Derive unique from modules = Distinct(subsystem, component)
            Derive cells from unique ="#,
        );
    fs::write(dir.join("chart.ag"), chained).unwrap();
    let output = run(&["explain", "chart.ag", "--cell", "cells:2", "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let cells = json["partitions"]["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0]["row"], 2);
    assert_eq!(cells[0]["steps"][1]["value"], "Parser");
    assert_eq!(
        cells[0]["steps"][0]["interval"],
        serde_json::json!([0., 0.6])
    );
    let output = run(&["render", "chart.ag"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim_end(),
        include_str!("../../../examples/treemap.svg").trim_end()
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cli_theme_changes_defaults_and_keeps_source_styles() {
    let render = |file: &str, base: Option<&str>| {
        let mut cmd = Command::new(bin());
        cmd.arg("render").arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples")
                .join(file),
        );
        if let Some(base) = base {
            cmd.args(["--theme", base]);
        }
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    for chart in ["theme_base.ag", "inherited_theme.ag", "inset_sparklines.ag"] {
        let original = render(chart, None);
        assert!(original == render(chart, Some("minimal")), "{chart}");
    }
    let dark = render("theme_base.ag", Some("dark"));
    assert!(dark != render("theme_base.ag", None));
    assert!(dark.contains(r#"font-size="22""#));
    assert!(dark.contains(r#"font-size="13""#));
    assert!(render("inherited_theme.ag", Some("dark")).contains("#165b59"));
}

#[test]
fn explicit_and_lowered_bin_counts_round_identically() {
    let dir = temp_dir("fractional-bins");
    fs::write(dir.join("d.csv"), "x\n1\n3\n4\n8\n10\n").unwrap();
    let chart = dir.join("chart.ag");
    for body in [
        "Derive b = Bin(x, bins: N) Space(bin_start * count, data: b) { Point() }",
        "Space(x) { Histogram(bins: N) }",
    ] {
        let svg = |n: &str| {
            fs::write(
                &chart,
                format!(
                    "Chart(data: \"d.csv\") {{ {} }}",
                    body.replace("N)", &format!("{n})"))
                ),
            )
            .unwrap();
            let out = Command::new(bin())
                .arg("render")
                .arg(&chart)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            out.stdout
        };
        assert!(svg("2.49") == svg("2"));
        assert!(svg("2.5") == svg("3"));
        assert!(svg("2") != svg("3"));
    }
    fs::remove_dir_all(dir).unwrap();
}
