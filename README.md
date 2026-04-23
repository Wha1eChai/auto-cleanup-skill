# auto-cleanup-skill

[![CI](https://github.com/Wha1eChai/auto-cleanup-skill/actions/workflows/ci.yml/badge.svg)](https://github.com/Wha1eChai/auto-cleanup-skill/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-blue)

**English** | [简体中文](./README.zh-CN.md)

Fast Rust-powered filesystem audit and cleanup planner for AI coding agents.

Ships as an npm package that bundles:

- **`acs` CLI** — native Rust binary that scans, plans, and (optionally) executes cleanup
- **`SKILL.md`** — agent skill definition consumable by Claude Code, Codex, and any Agent Skills–compatible tool

The CLI discovers and plans. Destructive execution goes through `acs clean`, which takes a user-confirmed plan as input. Confirmation is the calling agent's responsibility — the bundled skill spells out the expected workflow.

## Install

> **Current status**: pre-release. The package is not yet published to the npm registry. Install from a GitHub Release tarball.

### Option 1 — from a GitHub Release (recommended today)

```powershell
# Download the latest auto-cleanup-skill-<version>.tgz from
#   https://github.com/Wha1eChai/auto-cleanup-skill/releases
npm install -g .\auto-cleanup-skill-<version>.tgz
acs install-skill                       # register the skill for Claude Code + Codex
```

### Option 2 — when npm publish goes live

```powershell
npm install -g auto-cleanup-skill
acs install-skill
```

Currently supports **Windows x64** only. See [Platform support](#platform-support).

Restart your AI agent after `install-skill` so it discovers the new skill.

## Quick usage

```powershell
# Quick reconnaissance of a drive
acs drive --root D:\ --format summary

# Full known-path + disk-wide pipeline
acs scan --format json --output inventory.json
acs drive --root D:\ --format json --output drive-audit.json
acs plan --inventory inventory.json --drive-audit drive-audit.json --output plan.json

# Execute (safe candidates only by default)
acs clean --plan plan.json --dry-run
acs clean --plan plan.json --output result.json
```

See [skills/auto-cleanup-skill/SKILL.md](skills/auto-cleanup-skill/SKILL.md) for the full agent workflow and decision tree.

## Commands

| Command | Purpose |
| --- | --- |
| `doctor` | Validate packaged config and check configured path reachability |
| `scan` | Inventory known agent/tool paths |
| `processes` | Snapshot running agent processes and RAM usage |
| `drive` | Walk arbitrary directory trees using heuristic rules |
| `plan` | Generate cleanup plan from `scan` and/or `drive` output |
| `report` | Render markdown report from scan output |
| `clean` | Execute deletion from a plan (safe candidates automatic, review candidates opt-in) |

## Output formats

Every command supports `--format json` (pipeline input), `--format summary` (~1–3 KB, for agent routing), and `--format markdown` (human presentation). `plan --format summary` is the recommended agent decision surface.

## Build (contributors)

```powershell
cargo build --release
cargo test

# Sync the built binary into the npm package
powershell -ExecutionPolicy Bypass -File .\scripts\sync-npm-binary.ps1

# Pack a local tarball for distribution to friends
npm --prefix .\packages\npm-cli pack
# → packages/npm-cli/auto-cleanup-skill-*.tgz
```

## Project layout

```text
src/                          # Rust CLI source
config/                       # packaged scan rules + reclaim policy
skills/auto-cleanup-skill/    # agent skill definition (shared across Claude Code / Codex)
packages/npm-cli/             # npm wrapper package (bundles binary + config + skill)
scripts/                      # build and sync scripts
tests/                        # Rust integration tests
fixtures/                     # deterministic sample inputs
```

## Platform support

| Platform | Status |
| --- | --- |
| Windows x64 | Supported |
| Linux x64 / arm64 | Not yet — path rules and config are Windows-specific. Tracked for future work. |
| macOS | Not yet |

The core Rust code is mostly portable; the current blockers are `path_rules::normalize_path` forcing `\` separators, `%VAR%`-only env expansion, and Windows-shaped `config/*.json`. Contributions welcome.

## Contributing

Issues, bug reports, and PRs are welcome at [github.com/Wha1eChai/auto-cleanup-skill/issues](https://github.com/Wha1eChai/auto-cleanup-skill/issues).

## License

[MIT](./LICENSE)
