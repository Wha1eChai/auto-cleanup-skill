$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$binarySource = Join-Path $repoRoot 'target\\release\\agent-hygiene.exe'
$binaryDestDir = Join-Path $repoRoot 'packages\\npm-cli\\vendor\\win32-x64'
$binaryDest = Join-Path $binaryDestDir 'agent-hygiene.exe'
$configSourceDir = Join-Path $repoRoot 'config'
$configDestDir = Join-Path $repoRoot 'packages\\npm-cli\\config'

Push-Location $repoRoot
try {
    cargo build --release
    New-Item -ItemType Directory -Path $binaryDestDir -Force | Out-Null
    New-Item -ItemType Directory -Path $configDestDir -Force | Out-Null
    Copy-Item -Path $binarySource -Destination $binaryDest -Force
    Copy-Item -Path (Join-Path $configSourceDir '*.json') -Destination $configDestDir -Force
}
finally {
    Pop-Location
}
