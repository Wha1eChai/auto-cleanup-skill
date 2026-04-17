use anyhow::Result;
use serde::Serialize;

use crate::DriveArgs;
use crate::OutputFormat;
use crate::drive_audit::{DriveAuditOutput, audit_drive};
use crate::inventory::human_size;
use crate::output::write_output;

#[derive(Debug, Serialize)]
struct DriveSummary {
    schema_version: String,
    generated_at: chrono::DateTime<chrono::Utc>,
    root: String,
    total_scanned_bytes: u64,
    scanned_file_count: u64,
    top_level: Vec<crate::drive_audit::DriveUsageRow>,
    top_candidates: Vec<crate::drive_audit::DriveCandidateRow>,
    warning_count: usize,
}

pub fn run(args: DriveArgs) -> Result<()> {
    let output = audit_drive(&args.root, args.top_n, args.hotspot_depth)?;
    let content = match args.format {
        OutputFormat::Json => serde_json::to_string_pretty(&output)?,
        OutputFormat::Markdown => render_markdown(&output),
        OutputFormat::Summary => serde_json::to_string_pretty(&render_summary(&output))?,
    };
    write_output(args.output.as_deref(), &content)?;
    Ok(())
}

fn render_summary(output: &DriveAuditOutput) -> DriveSummary {
    DriveSummary {
        schema_version: output.schema_version.clone(),
        generated_at: output.metadata.generated_at,
        root: output.root.clone(),
        total_scanned_bytes: output.total_scanned_bytes,
        scanned_file_count: output.scanned_file_count,
        top_level: output.top_level.iter().take(10).cloned().collect(),
        top_candidates: output.candidate_paths.iter().take(10).cloned().collect(),
        warning_count: output.warnings.len(),
    }
}

fn render_markdown(output: &DriveAuditOutput) -> String {
    let mut lines = Vec::new();
    lines.push("# Agent Hygiene Drive Audit".to_string());
    lines.push(String::new());
    lines.push(format!("- Root: `{}`", output.root));
    lines.push(format!("- Total scanned size: {}", human_size(output.total_scanned_bytes)));
    lines.push(format!("- File count: `{}`", output.scanned_file_count));
    lines.push(format!("- Warning count: `{}`", output.warnings.len()));
    lines.push(String::new());

    lines.push("## Top Level".to_string());
    lines.push(String::new());
    lines.extend(render_usage_table(&output.top_level));
    lines.push(String::new());

    lines.push("## Hotspots".to_string());
    lines.push(String::new());
    lines.extend(render_usage_table(&output.hotspots));
    lines.push(String::new());

    lines.push("## Candidate Cleanup Paths".to_string());
    lines.push(String::new());
    lines.extend(render_candidate_table(&output.candidate_paths));
    lines.push(String::new());

    lines.push("## Largest Files".to_string());
    lines.push(String::new());
    lines.extend(render_file_table(&output.top_files));

    if !output.warnings.is_empty() {
        lines.push(String::new());
        lines.push("## Warnings".to_string());
        lines.push(String::new());
        for warning in &output.warnings {
            lines.push(format!("- {warning}"));
        }
    }

    lines.join("\n")
}

fn render_usage_table(rows: &[crate::drive_audit::DriveUsageRow]) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push("| Path | Size | Files |".to_string());
    lines.push("| --- | ---: | ---: |".to_string());
    for row in rows {
        lines.push(format!(
            "| `{}` | {} | {} |",
            row.path,
            human_size(row.size_bytes),
            row.file_count
        ));
    }
    lines
}

fn render_candidate_table(rows: &[crate::drive_audit::DriveCandidateRow]) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push("| Path | Action | Size | Rule | Rationale |".to_string());
    lines.push("| --- | --- | ---: | --- | --- |".to_string());
    for row in rows {
        lines.push(format!(
            "| `{}` | {} | {} | `{}` | {} |",
            row.path,
            row.recommended_action.as_str(),
            human_size(row.size_bytes),
            row.rule_id,
            row.rationale
        ));
    }
    lines
}

fn render_file_table(rows: &[crate::drive_audit::LargeFileRow]) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push("| Path | Size | Extension |".to_string());
    lines.push("| --- | ---: | --- |".to_string());
    for row in rows {
        lines.push(format!(
            "| `{}` | {} | {} |",
            row.path,
            human_size(row.size_bytes),
            row.extension.clone().unwrap_or_else(|| "-".to_string())
        ));
    }
    lines
}
