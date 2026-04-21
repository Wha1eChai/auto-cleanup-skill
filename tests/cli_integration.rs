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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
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
    let result = Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("--help")
        .output()
        .unwrap();
    let stdout = String::from_utf8(result.stdout).unwrap();
    // Guard against accidentally adding `delete` or `cleanup` as subcommands.
    // Clap formats subcommands with leading whitespace, e.g. "  delete   ...".
    // Check for that specific pattern, not loose substrings (which would match
    // the CLI's "about" text).
    for line in stdout.lines() {
        let trimmed = line.trim_start();
        let first_word = trimmed.split_whitespace().next().unwrap_or("");
        assert_ne!(first_word, "delete", "`delete` must not be a subcommand");
        assert_ne!(first_word, "cleanup", "`cleanup` must not be a subcommand");
    }
}

#[test]
fn clean_deletes_safe_candidates_only() {
    let temp = tempdir().unwrap();
    let safe_dir = temp.path().join("safe");
    let review_dir = temp.path().join("review");
    let plan_path = temp.path().join("plan.json");
    let output_path = temp.path().join("clean.json");
    fs::create_dir_all(safe_dir.join("nested")).unwrap();
    fs::create_dir_all(review_dir.join("nested")).unwrap();
    fs::write(safe_dir.join("nested").join("a.txt"), "safe").unwrap();
    fs::write(review_dir.join("nested").join("b.txt"), "review").unwrap();

    fs::write(
        &plan_path,
        json!({
            "schema_version": "2026-03-09.v1",
            "metadata": {
                "generated_at": "2026-03-09T12:00:00Z",
                "host_os": "windows",
                "version": "0.1.0"
            },
            "policy": {
                "safe_assets_reclaimable_immediately": true,
                "current_process_protection": true,
                "keep_latest_groups": 1,
                "preset_name": "test",
                "category_retention_days": {},
                "include_path_patterns": [],
                "exclude_path_patterns": [],
                "tool_overrides": []
            },
            "raw_scanned_totals": {
                "total_scanned_bytes": 2,
                "by_tool": [],
                "by_category": [],
                "by_risk": []
            },
            "deduped_reclaim_totals": {
                "safe_reclaim_bytes": 1,
                "policy_reclaim_bytes": 2,
                "by_tool": [],
                "by_category": [],
                "by_risk": [],
                "by_reclaimability": []
            },
            "safe_candidates": [
                {
                    "tool": "test",
                    "category": "cache",
                    "risk": "safe",
                    "path": safe_dir.to_string_lossy(),
                    "exists": true,
                    "kind": "directory",
                    "size_bytes": 1,
                    "children_count": 1,
                    "scanned_size_bytes": 1,
                    "reclaimable_size_bytes": 1,
                    "recommended_action": "delete_candidate"
                }
            ],
            "review_candidates": [
                {
                    "tool": "test",
                    "category": "cache",
                    "risk": "caution",
                    "path": review_dir.to_string_lossy(),
                    "exists": true,
                    "kind": "directory",
                    "size_bytes": 1,
                    "children_count": 1,
                    "scanned_size_bytes": 1,
                    "reclaimable_size_bytes": 1,
                    "recommended_action": "review_candidate"
                }
            ],
            "candidates": [],
            "protected": [],
            "blocked": [],
            "warnings": []
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
    command
        .arg("clean")
        .arg("--plan")
        .arg(&plan_path)
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    assert!(!safe_dir.exists());
    assert!(review_dir.exists());
    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"deleted_count\": 1"));
}

#[test]
fn clean_can_include_review_candidate_by_path() {
    let temp = tempdir().unwrap();
    let safe_dir = temp.path().join("safe");
    let review_dir = temp.path().join("review");
    let plan_path = temp.path().join("plan.json");
    fs::create_dir_all(&safe_dir).unwrap();
    fs::create_dir_all(&review_dir).unwrap();
    fs::write(safe_dir.join("a.txt"), "safe").unwrap();
    fs::write(review_dir.join("b.txt"), "review").unwrap();

    fs::write(
        &plan_path,
        json!({
            "schema_version": "2026-03-09.v1",
            "metadata": {
                "generated_at": "2026-03-09T12:00:00Z",
                "host_os": "windows",
                "version": "0.1.0"
            },
            "policy": {
                "safe_assets_reclaimable_immediately": true,
                "current_process_protection": true,
                "keep_latest_groups": 1,
                "preset_name": "test",
                "category_retention_days": {},
                "include_path_patterns": [],
                "exclude_path_patterns": [],
                "tool_overrides": []
            },
            "raw_scanned_totals": {
                "total_scanned_bytes": 2,
                "by_tool": [],
                "by_category": [],
                "by_risk": []
            },
            "deduped_reclaim_totals": {
                "safe_reclaim_bytes": 1,
                "policy_reclaim_bytes": 2,
                "by_tool": [],
                "by_category": [],
                "by_risk": [],
                "by_reclaimability": []
            },
            "safe_candidates": [
                {
                    "tool": "test",
                    "category": "cache",
                    "risk": "safe",
                    "path": safe_dir.to_string_lossy(),
                    "exists": true,
                    "kind": "directory",
                    "size_bytes": 1,
                    "children_count": 1,
                    "scanned_size_bytes": 1,
                    "reclaimable_size_bytes": 1,
                    "recommended_action": "delete_candidate"
                }
            ],
            "review_candidates": [
                {
                    "tool": "test",
                    "category": "cache",
                    "risk": "caution",
                    "path": review_dir.to_string_lossy(),
                    "exists": true,
                    "kind": "directory",
                    "size_bytes": 1,
                    "children_count": 1,
                    "scanned_size_bytes": 1,
                    "reclaimable_size_bytes": 1,
                    "recommended_action": "review_candidate"
                }
            ],
            "candidates": [],
            "protected": [],
            "blocked": [],
            "warnings": []
        })
        .to_string(),
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
    command
        .arg("clean")
        .arg("--plan")
        .arg(&plan_path)
        .arg("--include-review-path")
        .arg(&review_dir);
    command.assert().success();

    assert!(!safe_dir.exists());
    assert!(!review_dir.exists());
}

#[test]
fn drive_summary_emits_top_level_and_candidates() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("drive");
    let output_path = temp.path().join("drive-summary.json");
    fs::create_dir_all(root.join("workspace").join("node_modules")).unwrap();
    fs::write(
        root.join("workspace").join("node_modules").join("pkg.bin"),
        vec![0_u8; 128],
    )
    .unwrap();

    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("acs"));
    command
        .arg("drive")
        .arg("--root")
        .arg(&root)
        .arg("--format")
        .arg("summary")
        .arg("--output")
        .arg(&output_path);
    command.assert().success();

    let output = fs::read_to_string(output_path).unwrap();
    assert!(output.contains("\"top_level\""));
    assert!(output.contains("\"top_candidates\""));
    assert!(output.contains("\"warning_count\""));
}

#[test]
fn plan_accepts_drive_audit_input() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("drive");
    let drive_output_path = temp.path().join("drive-audit.json");
    let plan_output_path = temp.path().join("plan.json");
    fs::create_dir_all(root.join("project").join("node_modules")).unwrap();
    fs::write(
        root.join("project").join("node_modules").join("pkg.bin"),
        vec![0_u8; 256],
    )
    .unwrap();
    fs::create_dir_all(root.join("project").join(".pytest_cache")).unwrap();
    fs::write(
        root.join("project").join(".pytest_cache").join("v.json"),
        vec![0_u8; 64],
    )
    .unwrap();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("drive")
        .arg("--root")
        .arg(&root)
        .arg("--format")
        .arg("json")
        .arg("--output")
        .arg(&drive_output_path)
        .assert()
        .success();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("plan")
        .arg("--drive-audit")
        .arg(&drive_output_path)
        .arg("--policy")
        .arg("config/reclaim_policy.json")
        .arg("--output")
        .arg(&plan_output_path)
        .assert()
        .success();

    let plan = fs::read_to_string(&plan_output_path).unwrap();
    assert!(plan.contains("\"safe_candidates\""));
    assert!(plan.contains("\"review_candidates\""));
    assert!(plan.contains("drive_audit:"));
}

#[test]
fn plan_merges_scan_and_drive_audit() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let scan_dir = temp.path().join("scan-target");
    let drive_root = temp.path().join("drive-root");
    let inventory_path = temp.path().join("inventory.json");
    let drive_path = temp.path().join("drive-audit.json");
    let plan_path = temp.path().join("plan.json");

    fs::create_dir_all(&config_dir).unwrap();
    fs::create_dir_all(&scan_dir).unwrap();
    fs::write(scan_dir.join("data.bin"), vec![0_u8; 64]).unwrap();
    fs::write(
        config_dir.join("windows_paths.json"),
        json!({
            "tool_paths": [{
                "tool": "test",
                "path": scan_dir.to_string_lossy()
            }]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        config_dir.join("classification_rules.json"),
        json!({ "rules": [{ "pattern": "scan-target", "category": "cache", "risk": "safe", "notes": "test" }] }).to_string(),
    )
    .unwrap();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("scan")
        .arg("--config-dir")
        .arg(&config_dir)
        .arg("--output")
        .arg(&inventory_path)
        .assert()
        .success();

    fs::create_dir_all(drive_root.join("workspace").join("node_modules")).unwrap();
    fs::write(
        drive_root
            .join("workspace")
            .join("node_modules")
            .join("pkg.bin"),
        vec![0_u8; 128],
    )
    .unwrap();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("drive")
        .arg("--root")
        .arg(&drive_root)
        .arg("--format")
        .arg("json")
        .arg("--output")
        .arg(&drive_path)
        .assert()
        .success();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("plan")
        .arg("--inventory")
        .arg(&inventory_path)
        .arg("--drive-audit")
        .arg(&drive_path)
        .arg("--policy")
        .arg("config/reclaim_policy.json")
        .arg("--output")
        .arg(&plan_path)
        .assert()
        .success();

    let plan = fs::read_to_string(&plan_path).unwrap();
    assert!(plan.contains("\"tool\": \"test\""));
    assert!(plan.contains("drive_audit:"));
}

#[test]
fn drive_to_plan_to_clean_full_pipeline() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("drive");
    let cache_dir = root.join("project").join(".pytest_cache");
    let drive_path = temp.path().join("drive-audit.json");
    let plan_path = temp.path().join("plan.json");
    let clean_path = temp.path().join("clean.json");

    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(cache_dir.join("v.json"), vec![0_u8; 64]).unwrap();
    fs::write(cache_dir.join("README.md"), vec![0_u8; 32]).unwrap();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("drive")
        .arg("--root")
        .arg(&root)
        .arg("--format")
        .arg("json")
        .arg("--output")
        .arg(&drive_path)
        .assert()
        .success();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("plan")
        .arg("--drive-audit")
        .arg(&drive_path)
        .arg("--policy")
        .arg("config/reclaim_policy.json")
        .arg("--output")
        .arg(&plan_path)
        .assert()
        .success();

    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("clean")
        .arg("--plan")
        .arg(&plan_path)
        .arg("--output")
        .arg(&clean_path)
        .assert()
        .success();

    let clean = fs::read_to_string(&clean_path).unwrap();
    assert!(clean.contains("\"deleted_count\""));
    assert!(!cache_dir.exists(), ".pytest_cache should be deleted");
}

#[test]
fn plan_requires_at_least_one_input() {
    Command::new(assert_cmd::cargo::cargo_bin!("acs"))
        .arg("plan")
        .arg("--policy")
        .arg("config/reclaim_policy.json")
        .assert()
        .failure();
}
