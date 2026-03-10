use anyhow::Result;
use serde::Serialize;

use crate::OutputFormat;
use crate::ScanArgs;
use crate::config::load_from_dir;
use crate::extensions::discover_duplicate_extension_records;
use crate::git_artifacts::discover_git_artifacts;
use crate::inventory::{ScanSettings, make_scan_output, record_from_path};
use crate::output::write_output;
use crate::path_rules::resolve_tool_paths;

#[derive(Debug, Serialize)]
struct ScanSummary {
    schema_version: String,
    generated_at: chrono::DateTime<chrono::Utc>,
    record_count: usize,
    total_scanned_bytes: u64,
    warning_count: usize,
    top_tools: Vec<ScanSummaryToolRow>,
}

#[derive(Debug, Serialize)]
struct ScanSummaryToolRow {
    tool: String,
    record_count: usize,
    total_size_bytes: u64,
}

pub fn run(args: ScanArgs) -> Result<()> {
    let config = load_from_dir(&args.config_dir)?;
    let resolved_paths = resolve_tool_paths(&config.tool_paths);

    let mut records = Vec::new();
    let mut warnings = Vec::new();

    for resolved_path in &resolved_paths {
        let (record, record_warnings) =
            record_from_path(resolved_path, &config.classification_rules)?;
        warnings.extend(record_warnings);
        records.push(record);

        if !args.skip_git_artifacts {
            let (git_records, git_warnings) =
                discover_git_artifacts(resolved_path, &config.classification_rules)?;
            warnings.extend(git_warnings);
            records.extend(git_records);
        }

        if !args.skip_extension_duplicates
            && resolved_path
                .expanded_path
                .to_string_lossy()
                .to_lowercase()
                .contains(r"\.vscode\extensions")
        {
            records.extend(discover_duplicate_extension_records(resolved_path)?);
        }
    }

    records.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.path.cmp(&right.path))
    });

    let scan_output = make_scan_output(
        ScanSettings {
            include_git_artifacts: !args.skip_git_artifacts,
            include_extension_duplicates: !args.skip_extension_duplicates,
            top_n: args.top_n,
        },
        records,
        warnings,
    );

    let content = match args.format {
        OutputFormat::Json => serde_json::to_string_pretty(&scan_output)?,
        OutputFormat::Markdown => render_markdown(&scan_output),
        OutputFormat::Summary => render_summary(&scan_output),
    };
    write_output(args.output.as_deref(), &content)?;
    Ok(())
}

fn render_markdown(output: &crate::inventory::ScanOutput) -> String {
    let mut lines = Vec::new();
    lines.push("# Agent Hygiene Scan".to_string());
    lines.push(String::new());
    lines.push(format!("- Schema version: `{}`", output.schema_version));
    lines.push(format!("- Record count: `{}`", output.records.len()));
    lines.push(format!("- Warning count: `{}`", output.warnings.len()));
    lines.push(String::new());
    lines.push("## Top By Tool".to_string());
    lines.push(String::new());
    lines.push("| Tool | Records | Size |".to_string());
    lines.push("| --- | ---: | ---: |".to_string());
    for row in output.totals_by_tool.iter().take(10) {
        lines.push(format!(
            "| {} | {} | {} |",
            row.name,
            row.record_count,
            crate::inventory::human_size(row.total_size_bytes)
        ));
    }
    lines.join("\n")
}

fn render_summary(output: &crate::inventory::ScanOutput) -> String {
    let total_bytes: u64 = output
        .records
        .iter()
        .map(|record| record.scanned_size_value())
        .sum();
    let summary = ScanSummary {
        schema_version: output.schema_version.clone(),
        generated_at: output.metadata.generated_at,
        record_count: output.records.len(),
        total_scanned_bytes: total_bytes,
        warning_count: output.warnings.len(),
        top_tools: output
            .totals_by_tool
            .iter()
            .take(10)
            .map(|row| ScanSummaryToolRow {
                tool: row.name.clone(),
                record_count: row.record_count,
                total_size_bytes: row.total_size_bytes,
            })
            .collect(),
    };
    serde_json::to_string_pretty(&summary).expect("scan summary serialization should succeed")
}
