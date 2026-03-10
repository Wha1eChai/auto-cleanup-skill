#!/usr/bin/env node

const { spawnSync } = require("node:child_process");
const path = require("node:path");
const fs = require("node:fs");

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
    "agent-hygiene.exe"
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

function hasFlag(args, flag) {
  return args.includes(flag);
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

const binaryPath = resolveBinaryPath();
const commandArgs = injectDefaults(process.argv.slice(2));
ensureDefaultsExist(commandArgs);

const result = spawnSync(binaryPath, commandArgs, {
  stdio: "inherit",
  windowsHide: true,
});

if (result.error) {
  console.error(result.error.message);
  process.exit(1);
}

process.exit(result.status ?? 1);
