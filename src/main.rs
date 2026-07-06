use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use ocel_etl_csv::{import, Mapping};

/// CSV → OCEL 2.0 extraction.
///
/// Reads a "one row = one event" CSV and a declarative column mapping, and
/// writes an OCEL 2.0 log. Follows the connector contract: human diagnostics
/// on stderr, NDJSON progress events on stdout, exit 0 on success.
#[derive(Debug, Parser)]
#[command(name = "ocel-csv", version, about)]
struct Cli {
    /// Input CSV file.
    #[arg(long = "in", value_name = "FILE")]
    input: PathBuf,
    /// Mapping JSON file.
    #[arg(long)]
    mapping: PathBuf,
    /// Output OCEL file (.json/.jsonocel, .sqlite/.db, .xml/.xmlocel).
    #[arg(long)]
    out: PathBuf,
    /// Input encoding.
    #[arg(long, value_enum, default_value_t = Encoding::Utf8)]
    encoding: Encoding,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Encoding {
    /// UTF-8 (BOM tolerated).
    Utf8,
    /// `Shift_JIS` / CP932 (common in Japanese exports).
    Sjis,
}

fn emit(value: &serde_json::Value) {
    println!("{value}");
}

fn run(cli: &Cli) -> Result<(), Box<dyn Error>> {
    let raw = std::fs::read_to_string(&cli.mapping)
        .map_err(|e| format!("cannot read mapping {}: {e}", cli.mapping.display()))?;
    let mapping: Mapping = serde_json::from_str(&raw)
        .map_err(|e| format!("invalid mapping {}: {e}", cli.mapping.display()))?;

    let bytes = std::fs::read(&cli.input)
        .map_err(|e| format!("cannot read {}: {e}", cli.input.display()))?;
    let text = match cli.encoding {
        Encoding::Utf8 => String::from_utf8(bytes)
            .map_err(|e| format!("{} is not UTF-8: {e}", cli.input.display()))?,
        Encoding::Sjis => {
            let (decoded, _, had_errors) = encoding_rs::SHIFT_JIS.decode(&bytes);
            if had_errors {
                return Err(format!("{} is not valid Shift_JIS", cli.input.display()).into());
            }
            decoded.into_owned()
        }
    };

    eprintln!("mapping '{}' on {}", mapping.name, cli.input.display());
    let (log, report) = import(&mapping, &text)?;
    if !report.skipped_links.is_empty() {
        let summary: Vec<String> = report
            .skipped_links
            .iter()
            .map(|(what, n)| format!("{what} x{n}"))
            .collect();
        eprintln!(
            "  empty object cells (link skipped): {}",
            summary.join(", ")
        );
    }
    eprintln!(
        "log: {} rows -> {} events / {} objects",
        report.rows,
        log.events.len(),
        log.objects.len()
    );

    ocel::io::write_path(&log, &cli.out)?;
    eprintln!("wrote {}", cli.out.display());
    emit(&serde_json::json!({
        "event": "done",
        "events": log.events.len(),
        "objects": log.objects.len(),
    }));
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
