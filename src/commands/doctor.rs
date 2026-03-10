use anyhow::Result;
use serde::Serialize;

use crate::DoctorArgs;
use crate::OutputFormat;
use crate::config::load_from_dir;
use crate::inventory::default_schema_version;
use crate::output::write_output;
use crate::path_rules::resolve_tool_paths;

#[derive(Debug, Serialize)]
struct DoctorOutput {
    schema_version: String,
    metadata: crate::inventory::Metadata,
    config_dir: String,
    config_valid: bool,
    checks: Vec<PathCheck>,
    warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
struct PathCheck {
    tool: String,
    configured_path: String,
    expanded_path: String,
    exists: bool,
    scan_git_artifacts: bool,
}

#[derive(Debug, Serialize)]
struct DoctorSummary {
    schema_version: String,
    generated_at: chrono::DateTime<chrono::Utc>,
    config_valid: bool,
    configured_path_count: usize,
    existing_path_count: usize,
    warning_count: usize,
}

pub fn run(args: DoctorArgs) -> Result<()> {
    let config = load_from_dir(&args.config_dir)?;
    let resolved_paths = resolve_tool_paths(&config.tool_paths);
    let checks = resolved_paths
        .into_iter()
        .map(|resolved_path| PathCheck {
            tool: resolved_path.tool,
            configured_path: resolved_path.configured_path,
            expanded_path: resolved_path.expanded_path.to_string_lossy().to_string(),
            exists: resolved_path.expanded_path.exists(),
            scan_git_artifacts: resolved_path.scan_git_artifacts,
        })
        .collect::<Vec<_>>();

    let output = DoctorOutput {
        schema_version: default_schema_version(),
        metadata: crate::inventory::default_metadata(),
        config_dir: config.config_dir.to_string_lossy().to_string(),
        config_valid: true,
        checks,
        warnings: Vec::new(),
    };
    let content = match args.format {
        OutputFormat::Json => serde_json::to_string_pretty(&output)?,
        OutputFormat::Markdown => render_markdown(&output),
        OutputFormat::Summary => render_summary(&output),
    };
    write_output(args.output.as_deref(), &content)?;
    Ok(())
}

fn render_markdown(output: &DoctorOutput) -> String {
    let mut lines = Vec::new();
    lines.push("# Agent Hygiene Doctor".to_string());
    lines.push(String::new());
    lines.push(format!("- Schema version: `{}`", output.schema_version));
    lines.push(format!("- Config dir: `{}`", output.config_dir));
    lines.push(String::new());
    lines.push("| Tool | Exists | Expanded Path |".to_string());
    lines.push("| --- | --- | --- |".to_string());
    for check in &output.checks {
        lines.push(format!(
            "| {} | {} | `{}` |",
            check.tool, check.exists, check.expanded_path
        ));
    }
    lines.join("\n")
}

fn render_summary(output: &DoctorOutput) -> String {
    let existing = output.checks.iter().filter(|check| check.exists).count();
    let summary = DoctorSummary {
        schema_version: output.schema_version.clone(),
        generated_at: output.metadata.generated_at,
        config_valid: output.config_valid,
        configured_path_count: output.checks.len(),
        existing_path_count: existing,
        warning_count: output.warnings.len(),
    };
    serde_json::to_string_pretty(&summary).expect("doctor summary serialization should succeed")
}
