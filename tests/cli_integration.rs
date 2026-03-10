use std::fs;

use assert_cmd::Command;
use serde_json::json;
use tempfile::tempdir;

#[test]
fn doctor_succeeds_with_missing_paths() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("config");
    fs::create_dir_all(&config_dir).unwrap();

    fs::write(
        config_dir.join("windows_paths.json"),
        json!({
            "tool_paths": [
                {
                    "tool": "claude",
                    "path": "%USERPROFILE%\\\\does-not-exist"
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        config_dir.join("classification_rules.json"),
        json!({
            "rules": [
                {
                    "pattern": "\\\\.claude",
                    "category": "project_memory",
                    "risk": "preserve",
                    "notes": "default"
                }
            ]
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command.arg("doctor").arg("--config-dir").arg(&config_dir);
    command.assert().success();
}

#[test]
fn scan_tolerates_partial_paths() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let existing_dir = temp.path().join("existing");
    fs::create_dir_all(&config_dir).unwrap();
    fs::create_dir_all(&existing_dir).unwrap();
    fs::write(existing_dir.join("note.txt"), "hello").unwrap();

    fs::write(
        config_dir.join("windows_paths.json"),
        json!({
            "tool_paths": [
                {
                    "tool": "test",
                    "path": existing_dir.to_string_lossy()
                },
                {
                    "tool": "missing",
                    "path": temp.path().join("missing").to_string_lossy()
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        config_dir.join("classification_rules.json"),
        json!({
            "rules": [
                {
                    "pattern": "existing",
                    "category": "cache",
                    "risk": "safe",
                    "notes": "test cache"
                }
            ]
        })
        .to_string(),
    )
    .unwrap();

    let output_path = temp.path().join("inventory.json");
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("scan")
        .arg("--config-dir")
        .arg(&config_dir)
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"records\""));
    assert!(output.contains("\"schema_version\""));
    assert!(output.contains("\"tool\": \"test\""));
    assert!(output.contains("\"tool\": \"missing\""));
}

#[test]
fn plan_succeeds_with_missing_processes() {
    let temp = tempdir().unwrap();
    let inventory_path = temp.path().join("inventory.json");
    let output_path = temp.path().join("plan.json");

    fs::write(
        &inventory_path,
        json!({
            "metadata": {
                "generated_at": "2026-03-09T12:00:00Z",
                "host_os": "windows",
                "version": "0.1.0"
            },
            "settings": {
                "include_git_artifacts": true,
                "include_extension_duplicates": true,
                "top_n": 10
            },
            "records": [
                {
                    "tool": "claude",
                    "category": "logs",
                    "risk": "safe",
                    "path": "C:\\\\Users\\\\Test\\\\.claude\\\\debug",
                    "exists": true,
                    "kind": "directory",
                    "size_bytes": 1024,
                    "last_modified": "2026-01-01T00:00:00Z",
                    "children_count": 1
                }
            ],
            "totals_by_tool": [],
            "totals_by_category": [],
            "totals_by_risk": [],
            "warnings": []
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("plan")
        .arg("--inventory")
        .arg(&inventory_path)
        .arg("--policy")
        .arg("config/reclaim_policy.json")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"schema_version\""));
    assert!(output.contains("\"safe_candidates\""));
    assert!(output.contains("\"review_candidates\""));
    assert!(output.contains("\"safe_reclaim_bytes\""));
    assert!(output.contains("\"policy_reclaim_bytes\""));
}

#[test]
fn doctor_json_includes_schema_version() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let output_path = temp.path().join("doctor.json");
    fs::create_dir_all(&config_dir).unwrap();

    fs::write(
        config_dir.join("windows_paths.json"),
        json!({
            "tool_paths": []
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        config_dir.join("classification_rules.json"),
        json!({
            "rules": []
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("doctor")
        .arg("--config-dir")
        .arg(&config_dir)
        .arg("--format")
        .arg("json")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"schema_version\""));
}

#[test]
fn processes_json_includes_schema_version() {
    let temp = tempdir().unwrap();
    let output_path = temp.path().join("processes.json");

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("processes")
        .arg("--format")
        .arg("json")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"schema_version\""));
}

#[test]
fn scan_summary_emits_compact_json() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let existing_dir = temp.path().join("existing");
    let output_path = temp.path().join("scan-summary.json");
    fs::create_dir_all(&config_dir).unwrap();
    fs::create_dir_all(&existing_dir).unwrap();
    fs::write(existing_dir.join("note.txt"), "hello").unwrap();

    fs::write(
        config_dir.join("windows_paths.json"),
        json!({
            "tool_paths": [
                {
                    "tool": "test",
                    "path": existing_dir.to_string_lossy()
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        config_dir.join("classification_rules.json"),
        json!({
            "rules": []
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("scan")
        .arg("--config-dir")
        .arg(&config_dir)
        .arg("--format")
        .arg("summary")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"schema_version\""));
    assert!(output.contains("\"record_count\""));
    assert!(output.contains("\"top_tools\""));
}

#[test]
fn processes_summary_emits_compact_json() {
    let temp = tempdir().unwrap();
    let output_path = temp.path().join("processes-summary.json");

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("processes")
        .arg("--format")
        .arg("summary")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"schema_version\""));
    assert!(output.contains("\"process_family_count\""));
    assert!(output.contains("\"top_families\""));
}

#[test]
fn doctor_summary_emits_compact_json() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let output_path = temp.path().join("doctor-summary.json");
    fs::create_dir_all(&config_dir).unwrap();

    fs::write(
        config_dir.join("windows_paths.json"),
        json!({
            "tool_paths": []
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        config_dir.join("classification_rules.json"),
        json!({
            "rules": []
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("doctor")
        .arg("--config-dir")
        .arg(&config_dir)
        .arg("--format")
        .arg("summary")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"schema_version\""));
    assert!(output.contains("\"configured_path_count\""));
    assert!(output.contains("\"existing_path_count\""));
}

#[test]
fn plan_summary_emits_compact_json() {
    let temp = tempdir().unwrap();
    let inventory_path = temp.path().join("inventory.json");
    let output_path = temp.path().join("plan-summary.json");

    fs::write(
        &inventory_path,
        json!({
            "metadata": {
                "generated_at": "2026-03-09T12:00:00Z",
                "host_os": "windows",
                "version": "0.1.0"
            },
            "settings": {
                "include_git_artifacts": true,
                "include_extension_duplicates": true,
                "top_n": 10
            },
            "records": [
                {
                    "tool": "claude",
                    "category": "logs",
                    "risk": "safe",
                    "path": "C:\\\\Users\\\\Test\\\\.claude\\\\debug",
                    "exists": true,
                    "kind": "directory",
                    "size_bytes": 1024,
                    "last_modified": "2026-01-01T00:00:00Z",
                    "children_count": 1
                }
            ],
            "totals_by_tool": [],
            "totals_by_category": [],
            "totals_by_risk": [],
            "warnings": []
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"));
    command
        .arg("plan")
        .arg("--inventory")
        .arg(&inventory_path)
        .arg("--policy")
        .arg("config/reclaim_policy.json")
        .arg("--format")
        .arg("summary")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"safe_reclaim_bytes\""));
    assert!(output.contains("\"top_candidates\""));
    assert!(output.contains("\"warning_count\""));
}

#[test]
fn cli_help_does_not_expose_delete_or_cleanup_commands() {
    let result = Command::new(assert_cmd::cargo::cargo_bin!("agent-hygiene"))
        .arg("--help")
        .output()
        .unwrap();
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(!stdout.contains(" delete"));
    assert!(!stdout.contains(" cleanup"));
}
