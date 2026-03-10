use std::fs;

use anyhow::Result;

use crate::OutputFormat;
use crate::ReportArgs;
use crate::inventory::{AggregateRow, Category, Risk, ScanOutput, human_size};
use crate::output::write_output;
use crate::process_snapshot::ProcessSnapshot;

pub fn run(args: ReportArgs) -> Result<()> {
    let inventory_content = fs::read_to_string(&args.inventory)?;
    let inventory: ScanOutput = serde_json::from_str(&inventory_content)?;
    let processes = match &args.processes {
        Some(path) => Some(serde_json::from_str::<ProcessSnapshot>(
            &std::fs::read_to_string(path)?,
        )?),
        None => None,
    };

    anyhow::ensure!(
        matches!(args.format, OutputFormat::Markdown),
        "report only supports --format markdown"
    );
    let markdown = render_report(&inventory, processes.as_ref());
    write_output(args.output.as_deref(), &markdown)?;
    Ok(())
}

pub fn render_report(inventory: &ScanOutput, processes: Option<&ProcessSnapshot>) -> String {
    let mut lines = Vec::new();
    lines.push("# Agent Hygiene Report".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Generated at `{}` on `{}`.",
        inventory.metadata.generated_at, inventory.metadata.host_os
    ));
    lines.push(String::new());

    lines.push("## Top Space Consumers".to_string());
    lines.push(String::new());
    let top_records = inventory
        .records
        .iter()
        .take(inventory.settings.top_n)
        .cloned()
        .collect::<Vec<_>>();
    lines.extend(render_record_table(&top_records));
    lines.push(String::new());

    lines.push("## Totals By Tool".to_string());
    lines.push(String::new());
    lines.extend(render_aggregate_table(&inventory.totals_by_tool));
    lines.push(String::new());

    lines.push("## Totals By Category".to_string());
    lines.push(String::new());
    lines.extend(render_aggregate_table(&inventory.totals_by_category));
    lines.push(String::new());

    lines.push("## Totals By Risk".to_string());
    lines.push(String::new());
    lines.extend(render_aggregate_table(&inventory.totals_by_risk));
    lines.push(String::new());

    let git_artifacts: Vec<_> = inventory
        .records
        .iter()
        .filter(|record| record.category == Category::GitArtifact)
        .cloned()
        .collect();
    lines.push("## Git Artifact Summary".to_string());
    lines.push(String::new());
    if git_artifacts.is_empty() {
        lines.push("No tool-owned Git artifacts detected.".to_string());
    } else {
        lines.extend(render_record_table(&git_artifacts));
    }
    lines.push(String::new());

    let extension_duplicates: Vec<_> = inventory
        .records
        .iter()
        .filter(|record| record.duplicate_group.is_some())
        .cloned()
        .collect();
    lines.push("## Extension Duplicate Summary".to_string());
    lines.push(String::new());
    if extension_duplicates.is_empty() {
        lines.push("No duplicate VS Code extension versions detected.".to_string());
    } else {
        lines.extend(render_record_table(&extension_duplicates));
    }
    lines.push(String::new());

    lines.push("## Suggested Actions By Risk".to_string());
    lines.push(String::new());
    lines.extend(render_risk_suggestions(inventory));
    lines.push(String::new());

    if let Some(processes) = processes {
        lines.push("## Current RAM Snapshot".to_string());
        lines.push(String::new());
        lines.push("| Family | Process Count | Working Set | Private Memory |".to_string());
        lines.push("| --- | ---: | ---: | ---: |".to_string());
        for row in &processes.totals_by_family {
            lines.push(format!(
                "| {} | {} | {} | {} |",
                row.family,
                row.process_count,
                human_size(row.total_working_set_bytes),
                human_size(row.total_private_memory_bytes)
            ));
        }
        lines.push(String::new());
    }

    if !inventory.warnings.is_empty() {
        lines.push("## Warnings".to_string());
        lines.push(String::new());
        for warning in &inventory.warnings {
            lines.push(format!("- {warning}"));
        }
    }

    lines.join("\n")
}

fn render_record_table(records: &[crate::inventory::InventoryRecord]) -> Vec<String> {
    let mut records = records.to_vec();
    records.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.path.cmp(&right.path))
    });

    let mut lines = Vec::new();
    lines.push("| Tool | Category | Risk | Size | Path |".to_string());
    lines.push("| --- | --- | --- | ---: | --- |".to_string());
    for record in records {
        lines.push(format!(
            "| {} | {:?} | {:?} | {} | `{}` |",
            record.tool,
            record.category,
            record.risk,
            human_size(record.size_bytes),
            record.path
        ));
    }
    lines
}

fn render_aggregate_table(rows: &[AggregateRow]) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push("| Name | Records | Size |".to_string());
    lines.push("| --- | ---: | ---: |".to_string());
    for row in rows {
        lines.push(format!(
            "| {} | {} | {} |",
            row.name,
            row.record_count,
            human_size(row.total_size_bytes)
        ));
    }
    lines
}

fn render_risk_suggestions(inventory: &ScanOutput) -> Vec<String> {
    let mut lines = Vec::new();
    for risk in [Risk::Safe, Risk::Caution, Risk::Preserve] {
        lines.push(format!("### {:?}", risk));
        let mut records: Vec<_> = inventory
            .records
            .iter()
            .filter(|record| record.risk == risk)
            .cloned()
            .collect();
        records.sort_by(|left, right| right.size_bytes.cmp(&left.size_bytes));
        if records.is_empty() {
            lines.push("- No entries.".to_string());
            continue;
        }
        for record in records.into_iter().take(5) {
            lines.push(format!(
                "- {}: {} at `{}`",
                record.tool,
                human_size(record.size_bytes),
                record.path
            ));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use crate::inventory::{InventoryRecord, ScanOutput, ScanSettings, default_metadata};

    use super::render_report;
    use crate::inventory::{Category, Risk};

    #[test]
    fn report_contains_expected_sections() {
        let output = ScanOutput {
            schema_version: crate::inventory::default_schema_version(),
            metadata: default_metadata(),
            settings: ScanSettings {
                include_git_artifacts: true,
                include_extension_duplicates: true,
                top_n: 5,
            },
            records: vec![InventoryRecord {
                tool: "claude".to_string(),
                category: Category::Logs,
                risk: Risk::Safe,
                path: r"C:\Users\Test\.claude\debug".to_string(),
                exists: true,
                kind: "directory".to_string(),
                size_bytes: 1024,
                notes: Some("debug logs".to_string()),
                source_rule: Some("test".to_string()),
                parent_tool: None,
                version: None,
                duplicate_group: None,
                git_owner_type: None,
                last_modified: None,
                children_count: 1,
                scanned_size_bytes: Some(1024),
                reclaimable_size_bytes: None,
                retention_status: None,
                reclaimability: None,
                reclaim_reason: None,
                retention_reason: None,
                is_container: Some(false),
                is_counted_in_parent: Some(false),
                dedupe_group: None,
                recommended_action: None,
                shell_delete_hint: None,
                shell_review_hint: None,
            }],
            totals_by_tool: vec![],
            totals_by_category: vec![],
            totals_by_risk: vec![],
            warnings: vec![],
        };
        let markdown = render_report(&output, None);
        assert!(markdown.contains("# Agent Hygiene Report"));
        assert!(markdown.contains("## Suggested Actions By Risk"));
    }
}
