#!/usr/bin/env node

const { spawnSync } = require("node:child_process");
const path = require("node:path");
const fs = require("node:fs");
const os = require("node:os");

const SKILL_NAME = "auto-cleanup-skill";

function resolveBinaryPath() {
  if (process.platform !== "win32" || process.arch !== "x64") {
    console.error(
      `Unsupported platform for this package: ${process.platform}-${process.arch}. Expected win32-x64.`
    );
    process.exit(1);
  }

  const binaryPath = path.join(
    __dirname,
    "..",
    "vendor",
    "win32-x64",
    "acs.exe"
  );

  if (!fs.existsSync(binaryPath)) {
    console.error(
      `Native binary not found at ${binaryPath}. Run the binary sync script before packing/publishing.`
    );
    process.exit(1);
  }

  return binaryPath;
}

function resolveConfigDir() {
  return path.join(__dirname, "..", "config");
}

function resolvePolicyPath() {
  return path.join(resolveConfigDir(), "reclaim_policy.json");
}

function resolveSkillSourceDir() {
  return path.join(__dirname, "..", "skills", SKILL_NAME);
}

function hasFlag(args, flag) {
  return args.includes(flag);
}

function argValue(args, flag) {
  const index = args.indexOf(flag);
  if (index === -1 || index === args.length - 1) {
    return undefined;
  }
  return args[index + 1];
}

function injectDefaults(args) {
  const command = args.find((arg) => !arg.startsWith("-"));
  if (!command) {
    return args;
  }

  const nextArgs = [...args];
  if ((command === "scan" || command === "doctor") && !hasFlag(nextArgs, "--config-dir")) {
    nextArgs.push("--config-dir", resolveConfigDir());
  }

  if (command === "plan" && !hasFlag(nextArgs, "--policy")) {
    nextArgs.push("--policy", resolvePolicyPath());
  }

  return nextArgs;
}

function ensureDefaultsExist(args) {
  const command = args.find((arg) => !arg.startsWith("-"));
  if ((command === "scan" || command === "doctor") && !fs.existsSync(resolveConfigDir())) {
    console.error(`Packaged config directory not found at ${resolveConfigDir()}.`);
    process.exit(1);
  }

  if (command === "plan" && !fs.existsSync(resolvePolicyPath())) {
    console.error(`Packaged reclaim policy not found at ${resolvePolicyPath()}.`);
    process.exit(1);
  }
}

function skillTargets(targetFlag, projectFlag) {
  const targets = [];
  const selected = targetFlag ?? "both";

  if (projectFlag) {
    if (selected === "claude" || selected === "both") {
      targets.push({ label: "Claude Code (project)", dir: path.join(process.cwd(), ".claude", "skills", SKILL_NAME) });
    }
    if (selected === "codex" || selected === "both") {
      targets.push({ label: "Codex (project)", dir: path.join(process.cwd(), ".agents", "skills", SKILL_NAME) });
    }
  } else {
    const home = os.homedir();
    if (selected === "claude" || selected === "both") {
      targets.push({ label: "Claude Code (user)", dir: path.join(home, ".claude", "skills", SKILL_NAME) });
    }
    if (selected === "codex" || selected === "both") {
      targets.push({ label: "Codex (user)", dir: path.join(home, ".agents", "skills", SKILL_NAME) });
    }
  }

  if (targets.length === 0) {
    console.error(`Unknown --target '${selected}'. Use 'claude', 'codex', or 'both'.`);
    process.exit(1);
  }
  return targets;
}

function copyDirRecursive(sourceDir, destDir) {
  fs.mkdirSync(destDir, { recursive: true });
  for (const entry of fs.readdirSync(sourceDir, { withFileTypes: true })) {
    const sourcePath = path.join(sourceDir, entry.name);
    const destPath = path.join(destDir, entry.name);
    if (entry.isDirectory()) {
      copyDirRecursive(sourcePath, destPath);
    } else if (entry.isFile()) {
      fs.copyFileSync(sourcePath, destPath);
    }
  }
}

function runInstallSkill(args) {
  const sourceDir = resolveSkillSourceDir();
  if (!fs.existsSync(sourceDir)) {
    console.error(`Packaged skill not found at ${sourceDir}.`);
    process.exit(1);
  }

  const target = argValue(args, "--target");
  const projectFlag = hasFlag(args, "--project");
  const targets = skillTargets(target, projectFlag);

  console.log(`Installing skill '${SKILL_NAME}' from ${sourceDir}\n`);
  for (const entry of targets) {
    try {
      copyDirRecursive(sourceDir, entry.dir);
      console.log(`  \u2713 ${entry.label}: ${entry.dir}`);
    } catch (error) {
      console.error(`  \u2717 ${entry.label}: ${error.message}`);
      process.exitCode = 1;
    }
  }
  console.log(`\nRestart your AI agent so it picks up the new skill.`);
}

function printHelpFooter() {
  console.log("");
  console.log("Skill installation:");
  console.log("  acs install-skill                      Install to ~/.claude and ~/.agents");
  console.log("  acs install-skill --target claude      Install only for Claude Code");
  console.log("  acs install-skill --target codex       Install only for Codex");
  console.log("  acs install-skill --project            Install into .claude/.agents in cwd");
}

const rawArgs = process.argv.slice(2);
const firstPositional = rawArgs.find((arg) => !arg.startsWith("-"));

if (firstPositional === "install-skill") {
  runInstallSkill(rawArgs);
  process.exit(process.exitCode ?? 0);
}

const binaryPath = resolveBinaryPath();
const commandArgs = injectDefaults(rawArgs);
ensureDefaultsExist(commandArgs);

const result = spawnSync(binaryPath, commandArgs, {
  stdio: "inherit",
  windowsHide: true,
});

if ((rawArgs.includes("--help") || rawArgs.includes("-h")) && !firstPositional) {
  printHelpFooter();
}

if (result.error) {
  console.error(result.error.message);
  process.exit(1);
}

process.exit(result.status ?? 1);
