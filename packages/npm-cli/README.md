# @agent-hygiene/cli

This package wraps the native `agent-hygiene` binary for Windows x64.

## Usage

```powershell
npx @agent-hygiene/cli --help
npx @agent-hygiene/cli plan --format summary --inventory out\inventory.json --processes out\processes.json --policy config\reclaim_policy.json
```

The package does not implement cleanup itself. It forwards all arguments to the native Rust binary.
