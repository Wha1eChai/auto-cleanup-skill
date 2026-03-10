use anyhow::Result;
use serde::Serialize;

use crate::OutputFormat;
use crate::ProcessesArgs;
use crate::output::write_output;
use crate::process_snapshot::capture;

#[derive(Debug, Serialize)]
struct ProcessesSummary {
    schema_version: String,
    generated_at: chrono::DateTime<chrono::Utc>,
    process_family_count: usize,
    total_working_set_bytes: u64,
    total_private_memory_bytes: u64,
    top_families: Vec<crate::process_snapshot::ProcessGroupSummary>,
}

pub fn run(args: ProcessesArgs) -> Result<()> {
    let snapshot = capture();
    let content = match args.format {
        OutputFormat::Json => serde_json::to_string_pretty(&snapshot)?,
        OutputFormat::Markdown => render_markdown(&snapshot),
        OutputFormat::Summary => render_summary(&snapshot),
    };
    write_output(args.output.as_deref(), &content)?;
    Ok(())
}

fn render_markdown(snapshot: &crate::process_snapshot::ProcessSnapshot) -> String {
    let mut lines = Vec::new();
    lines.push("# Agent Hygiene Processes".to_string());
    lines.push(String::new());
    lines.push(format!("- Schema version: `{}`", snapshot.schema_version));
    lines.push(String::new());
    lines.push("| Family | Count | Working Set | Private Memory |".to_string());
    lines.push("| --- | ---: | ---: | ---: |".to_string());
    for row in &snapshot.totals_by_family {
        lines.push(format!(
            "| {} | {} | {} | {} |",
            row.family,
            row.process_count,
            crate::inventory::human_size(row.total_working_set_bytes),
            crate::inventory::human_size(row.total_private_memory_bytes)
        ));
    }
    lines.join("\n")
}

fn render_summary(snapshot: &crate::process_snapshot::ProcessSnapshot) -> String {
    let total_working_set: u64 = snapshot
        .totals_by_family
        .iter()
        .map(|row| row.total_working_set_bytes)
        .sum();
    let total_private_memory: u64 = snapshot
        .totals_by_family
        .iter()
        .map(|row| row.total_private_memory_bytes)
        .sum();
    let summary = ProcessesSummary {
        schema_version: snapshot.schema_version.clone(),
        generated_at: snapshot.metadata.generated_at,
        process_family_count: snapshot.totals_by_family.len(),
        total_working_set_bytes: total_working_set,
        total_private_memory_bytes: total_private_memory,
        top_families: snapshot.totals_by_family.iter().take(10).cloned().collect(),
    };
    serde_json::to_string_pretty(&summary)
        .expect("processes summary serialization should succeed")
}
