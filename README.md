# agent-hygiene

`agent-hygiene` is a Windows-first Rust CLI for analyzing local coding-agent assets. It scans session stores, caches, extension packages, browser profiles, and tool-owned Git metadata, then produces JSON and Markdown reports. The Rust binary is an analysis engine only: it does not delete or mutate user data.

## Scope

- Backend-first Rust CLI
- Windows-first path coverage
- No UI, no local service, no cleanup executor
- Config-driven path discovery and classification
- npm wrapper for distribution into Node/agent ecosystems
- skill-oriented planning outputs for confirmed cleanup workflows

## Commands

```powershell
cargo run -- scan --format json --config-dir config --output out\inventory.json
cargo run -- processes --format json --output out\processes.json
cargo run -- report --format markdown --inventory out\inventory.json --processes out\processes.json --output out\report.md
cargo run -- plan --format json --inventory out\inventory.json --processes out\processes.json --policy config\reclaim_policy.json --output out\cleanup-plan.json --markdown out\cleanup-plan.md
cargo run -- plan --format summary --inventory out\inventory.json --processes out\processes.json --policy config\reclaim_policy.json
cargo run -- doctor --format json --config-dir config
```

## Product Boundary

- Rust binary = analysis and cleanup planning engine
- npm package = distribution wrapper around the native binary
- skill = orchestration layer that asks the user to confirm before shell deletion

The CLI recommends and describes cleanup candidates. Agents or users execute deletion after confirmation outside the Rust binary.

## Output Formats

- `scan`: `json`, `markdown`, `summary`
- `processes`: `json`, `markdown`, `summary`
- `doctor`: `json`, `markdown`, `summary`
- `plan`: `json`, `markdown`, `summary`
- `report`: `markdown`

All machine-readable JSON payloads include a top-level `schema_version`. Current version:

```text
2026-03-09.v1
```

## Covered Asset Families

- `%USERPROFILE%\.claude`
- `%USERPROFILE%\.codex`
- `%USERPROFILE%\.deepv`
- `%USERPROFILE%\.gemini`
- `%USERPROFILE%\.ccs`
- `%APPDATA%\Code`
- `%USERPROFILE%\.vscode\extensions`
- `%APPDATA%\Trae`
- `%APPDATA%\my-claude-code-desk`
- `%LOCALAPPDATA%\com.ccswitch.desktop`

## Output Model

Inventory records use this shape:

```json
{
  "tool": "claude",
  "category": "logs",
  "risk": "safe",
  "path": "C:\\Users\\40527\\.claude\\debug",
  "exists": true,
  "kind": "directory",
  "size_bytes": 162345678,
  "notes": "debug logs"
}
```

Additional optional fields include `source_rule`, `parent_tool`, `version`, `duplicate_group`, `git_owner_type`, `last_modified`, and `children_count`.

Planning-enriched records can also include:

- `scanned_size_bytes`
- `reclaimable_size_bytes`
- `retention_status`
- `reclaimability`
- `reclaim_reason`
- `retention_reason`
- `is_container`
- `is_counted_in_parent`
- `dedupe_group`
- `recommended_action`

`recommended_action` has exactly three values:

- `delete_candidate`
- `review_candidate`
- `preserve`

Planning outputs also expose:

- `safe_candidates`
- `review_candidates`
- `blocked`

Candidate records may include advisory shell fields:

- `shell_delete_hint`
- `shell_review_hint`

## Cleanup Planning

The `plan` command adds a retention-aware reclaimability layer on top of raw scan output.

- `safe_reclaim_bytes`: assets that are immediately reclaimable
- `policy_reclaim_bytes`: safe assets plus expired caution assets after retention rules are applied

Current/active and recent assets are protected by default through:

- `config/reclaim_policy.json`
- optional process snapshots from the `processes` command
- `last_modified` recency heuristics

## Skill-Friendly Summary Flow

Recommended command sequence for an AI skill or local agent:

```powershell
cargo run -- scan --format json --config-dir config --output out\inventory.json
cargo run -- processes --format json --output out\processes.json
cargo run -- plan --format summary --inventory out\inventory.json --processes out\processes.json --policy config\reclaim_policy.json
```

`plan --format summary` emits compact JSON with:

- `schema_version`
- `generated_at`
- `safe_reclaim_bytes`
- `policy_reclaim_bytes`
- `top_candidates`
- `top_protected`
- `warning_count`

For full cleanup planning, use `plan --format json`, which also includes `safe_candidates`, `review_candidates`, and `blocked`.

## Fixture-Based Examples

The repository fixtures can be used as deterministic inputs for documentation and downstream wrappers:

```powershell
cargo run -- plan --format json --inventory fixtures\windows_sample_inventory.json --processes fixtures\windows_sample_processes.json --policy config\reclaim_policy.json
cargo run -- plan --format summary --inventory fixtures\windows_sample_inventory.json --processes fixtures\windows_sample_processes.json --policy config\reclaim_policy.json
cargo run -- report --format markdown --inventory fixtures\windows_sample_inventory.json --processes fixtures\windows_sample_processes.json
```

## npm Wrapper

The npm wrapper lives in [packages/npm-cli](/D:/coding/programs/agent-hygiene/packages/npm-cli) and exposes the same `agent-hygiene` command.

Build and sync the native binary into the package:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\sync-npm-binary.ps1
```

Run the wrapper directly from the package:

```powershell
node .\packages\npm-cli\bin\agent-hygiene.cjs --help
node .\packages\npm-cli\bin\agent-hygiene.cjs plan --format summary --inventory out\inventory.json --processes out\processes.json --policy config\reclaim_policy.json
```

For npm-installed usage in a fresh directory, packaged defaults are injected automatically for `scan`, `doctor`, and `plan` when you do not pass `--config-dir` or `--policy`.

Empty-directory example after install:

```powershell
agent-hygiene doctor --format summary
agent-hygiene scan --format summary
agent-hygiene processes --format json --output processes.json
agent-hygiene plan --format summary --inventory inventory.json --processes processes.json
```

Run package tests:

```powershell
npm --prefix .\packages\npm-cli test
```
