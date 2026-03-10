import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const wrapper = path.join(__dirname, "..", "bin", "agent-hygiene.cjs");
const packageRoot = path.join(__dirname, "..");
const packagedConfigDir = path.join(packageRoot, "config");
const packagedPolicyPath = path.join(packagedConfigDir, "reclaim_policy.json");

function run(args, options = {}) {
  return spawnSync(process.execPath, [wrapper, ...args], {
    encoding: "utf8",
    ...options,
  });
}

test("wrapper shows help", () => {
  const result = run(["--help"]);
  assert.equal(result.status, 0);
  assert.match(result.stdout, /Windows-first agent asset scanner/);
});

test("wrapper preserves non-zero exit code", () => {
  const result = run(["doctor", "--config-dir", "does-not-exist"]);
  assert.notEqual(result.status, 0);
});

test("packaged config is present", () => {
  assert.equal(fs.existsSync(packagedConfigDir), true);
  assert.equal(fs.existsSync(packagedPolicyPath), true);
});

test("doctor works in an empty directory without manual config", () => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "agent-hygiene-empty-"));
  const result = run(["doctor", "--format", "summary"], { cwd });
  assert.equal(result.status, 0);
  const payload = JSON.parse(result.stdout);
  assert.equal(payload.schema_version, "2026-03-09.v1");
  assert.equal(typeof payload.configured_path_count, "number");
});

test("explicit config-dir override wins over injected default", () => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "agent-hygiene-override-"));
  const configDir = path.join(cwd, "config");
  fs.mkdirSync(configDir, { recursive: true });
  fs.writeFileSync(
    path.join(configDir, "windows_paths.json"),
    JSON.stringify({ tool_paths: [] }, null, 2)
  );
  fs.writeFileSync(
    path.join(configDir, "classification_rules.json"),
    JSON.stringify({ rules: [] }, null, 2)
  );

  const result = run(
    ["doctor", "--format", "json", "--config-dir", configDir],
    { cwd }
  );
  assert.equal(result.status, 0);
  const payload = JSON.parse(result.stdout);
  assert.equal(payload.config_dir, configDir);
});

test("scan works in an empty directory without manual config", () => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "agent-hygiene-scan-"));
  const result = run(["scan", "--format", "summary"], { cwd });
  assert.equal(result.status, 0);
  const payload = JSON.parse(result.stdout);
  assert.equal(payload.schema_version, "2026-03-09.v1");
  assert.ok(Array.isArray(payload.top_tools));
});

test("plan works in an empty directory with packaged defaults", () => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "agent-hygiene-plan-"));
  const inventoryPath = path.join(cwd, "inventory.json");
  const processesPath = path.join(cwd, "processes.json");

  let result = run(["scan", "--format", "json", "--output", inventoryPath], { cwd });
  assert.equal(result.status, 0);

  result = run(["processes", "--format", "json", "--output", processesPath], { cwd });
  assert.equal(result.status, 0);

  result = run(
    ["plan", "--format", "summary", "--inventory", inventoryPath, "--processes", processesPath],
    { cwd }
  );
  assert.equal(result.status, 0);
  const payload = JSON.parse(result.stdout);
  assert.equal(payload.schema_version, "2026-03-09.v1");
  assert.equal(typeof payload.safe_reclaim_bytes, "number");
  assert.ok(Array.isArray(payload.top_candidates));
});

test("explicit policy override wins over injected default", () => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "agent-hygiene-policy-"));
  const inventoryPath = path.join(cwd, "inventory.json");
  const policyPath = path.join(cwd, "reclaim_policy.json");

  fs.writeFileSync(
    inventoryPath,
    JSON.stringify(
      {
        schema_version: "2026-03-09.v1",
        metadata: {
          generated_at: "2026-03-09T12:00:00Z",
          host_os: "windows",
          version: "0.1.0",
        },
        settings: {
          include_git_artifacts: true,
          include_extension_duplicates: true,
          top_n: 10,
        },
        records: [
          {
            tool: "claude",
            category: "logs",
            risk: "safe",
            path: "C:\\Users\\Test\\.claude\\debug",
            exists: true,
            kind: "directory",
            size_bytes: 1024,
            last_modified: "2026-01-01T00:00:00Z",
            children_count: 1,
          },
        ],
        totals_by_tool: [],
        totals_by_category: [],
        totals_by_risk: [],
        warnings: [],
      },
      null,
      2
    )
  );
  fs.writeFileSync(
    policyPath,
    JSON.stringify(
      {
        safe_assets_reclaimable_immediately: false,
        current_process_protection: true,
        keep_latest_groups: 1,
        preset_name: "strict",
        category_retention_days: {},
        include_path_patterns: [],
        exclude_path_patterns: [],
        tool_overrides: [],
      },
      null,
      2
    )
  );

  const result = run(
    [
      "plan",
      "--format",
      "summary",
      "--inventory",
      inventoryPath,
      "--policy",
      policyPath,
    ],
    { cwd }
  );
  assert.equal(result.status, 0);
  const payload = JSON.parse(result.stdout);
  assert.equal(payload.safe_reclaim_bytes, 0);
});
