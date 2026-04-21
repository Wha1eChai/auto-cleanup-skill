# auto-cleanup-skill

Fast Rust-powered filesystem audit and cleanup planner for AI coding agents, distributed as an npm package with a bundled skill definition.

The CLI command is `acs`. The skill is named `auto-cleanup-skill`.

## Install

```powershell
npm install -g auto-cleanup-skill
```

Currently supports **Windows x64** only.

## Register the skill with your agent

After installing the npm package, run once to expose the skill to your AI agent(s):

```powershell
# Install for both Claude Code and Codex (default)
acs install-skill

# Only for a specific agent
acs install-skill --target claude
acs install-skill --target codex

# Install into the current project instead of the user home
acs install-skill --project
```

This copies `SKILL.md` + `agents/openai.yaml` to:

- `~/.claude/skills/auto-cleanup-skill/` (Claude Code)
- `~/.agents/skills/auto-cleanup-skill/` (Codex)

Or, with `--project`:

- `.claude/skills/auto-cleanup-skill/`
- `.agents/skills/auto-cleanup-skill/`

Restart the agent afterwards.

## Usage

```powershell
acs --help

# Known-path scan pipeline
acs scan --format summary
acs processes --format json --output processes.json
acs plan --inventory inventory.json --processes processes.json --format summary

# Disk-wide audit
acs drive --root D:\ --format summary
acs plan --drive-audit drive-audit.json --output plan.json

# Execute a plan
acs clean --plan plan.json --dry-run
acs clean --plan plan.json --output clean-result.json
```

Packaged `--config-dir` and `--policy` defaults are injected automatically. Pass explicit values to override.

## Scope

The CLI discovers, plans, and deletes. Confirmation for destructive operations is the calling agent's responsibility — the skill definition spells out the expected workflow.
