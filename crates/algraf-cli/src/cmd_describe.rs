//! Native presentation and explicit example export. Catalog and search are
//! shared with the editor service and never open files.
use crate::error::CliError;
use algraf_editor_services::describe::{describe, Bundle, Item, Response};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
#[command(
    after_help = "Try algraf describe algebra.choice\n    algraf describe --search \"pie charts on a map\"\n    algraf describe examples.election --write demo"
)]
pub(crate) struct Args {
    /// Dotted topic, operator symbol, call name or diagnostic code.
    #[arg(allow_hyphen_values = true)]
    topic: Option<String>,
    /// Find relevant topics in ordinary language.
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    search: Option<String>,
    /// Maximum search hits, from 1 to 50 (default 10).
    #[arg(long)]
    limit: Option<usize>,
    /// Write a runnable example and its data into a new directory.
    #[arg(long, value_name = "DIR")]
    write: Option<PathBuf>,
    /// Emit the versioned discovery response as JSON.
    #[arg(long)]
    json: bool,
}

pub(crate) fn run(args: Args) -> Result<(), CliError> {
    let mut response = describe(args.topic.as_deref(), args.search.as_deref(), args.limit);
    if let Some(dir) = args.write.as_deref().filter(|_| response.error.is_none()) {
        if let Some(bundle) = response.topic.as_ref().and_then(|t| t.example.as_ref()) {
            export(dir, bundle)?;
            if !args.json {
                println!(
                    "Wrote {} and {} data file(s).",
                    dir.join(bundle.filename).display(),
                    bundle.files.len()
                );
                return Ok(());
            }
        } else {
            response.kind = "error";
            response.error =
                Some("--write requires a runnable example. See algraf describe examples.".into());
        }
    }
    let empty = response.kind == "search" && response.total == 0;
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&response)
                .map_err(|e| CliError::Internal(e.to_string()))?
        );
    } else if response.error.is_some() {
        for item in &response.items {
            eprintln!("Try algraf describe {}", item.id);
        }
    } else {
        print_report(&response);
    }
    if let Some(error) = response.error {
        return Err(CliError::Usage(error));
    }
    if empty {
        return Err(CliError::Diagnostics);
    }
    Ok(())
}

fn export(dir: &Path, bundle: &Bundle) -> Result<(), CliError> {
    fs::create_dir(dir).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            CliError::Usage(format!(
                "Choose a new directory. {} already exists.",
                dir.display()
            ))
        } else {
            CliError::Io(format!("Could not create {}: {e}", dir.display()))
        }
    })?;
    let chart = (bundle.filename, bundle.source);
    for (name, data) in bundle.files.iter().map(|(&k, &v)| (k, v)).chain([chart]) {
        let path = dir.join(name);
        fs::File::create_new(&path)
            .and_then(|mut file| file.write_all(data.as_bytes()))
            .map_err(|e| CliError::Io(format!("Could not write {}: {e}", path.display())))?;
    }
    Ok(())
}

fn print_items(items: &[Item]) {
    let width = items
        .iter()
        .map(|item| item.id.len())
        .max()
        .unwrap_or_default();
    for item in items {
        let summary = item
            .summary
            .split_once(". ")
            .map_or(item.summary.as_str(), |(first, _)| first);
        if let Some(symbol) = item.symbol {
            println!("  {:width$}  {symbol:2}  {summary}", item.id);
        } else {
            println!("  {:width$}  {summary}", item.id);
        }
    }
}

fn print_report(report: &Response) {
    if report.kind == "index" {
        println!(
            "Algraf {} — An algebraic grammar of graphics",
            report.version
        );
        for item in &report.items {
            match item.id.as_str() {
                "language" => println!("\nLanguage"),
                "laws" => println!("\nReasoning"),
                "examples" => println!("\nDiscovery"),
                _ => {}
            }
            println!("  {:16} {}", item.id, item.summary);
        }
        println!("\nUse algraf describe <topic> to explore a topic.\nUse algraf describe --search \"text\" to find relevant topics.");
        return;
    }
    if let Some(t) = &report.topic {
        println!("{}  [{}]\n\n{}", t.item.title, t.item.id, t.item.summary);
        for (label, value) in &t.sections {
            println!("\n{label}");
            for line in value.lines() {
                println!("  {line}");
            }
        }
        if let Some(bundle) = &t.example {
            println!("\n{}\n{}", bundle.filename, bundle.source.trim_end());
            println!("\nBundled data");
            for file in bundle.files.keys() {
                println!("  {file}");
            }
        }
        if !report.items.is_empty() {
            println!("\nTopics");
        }
        print_items(&report.items);
        if !t.related.is_empty() {
            println!("\nRelated\n  {}", t.related.join("\n  "));
        }
    } else if report.items.is_empty() {
        println!("No matching topics. Try fewer words or run algraf describe.");
    } else {
        print_items(&report.items);
        if report.total > report.items.len() {
            println!(
                "\nShowing {} of {} matches. Refine the search or use --limit.",
                report.items.len(),
                report.total
            );
        }
    }
}
