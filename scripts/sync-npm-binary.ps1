$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$binarySource = Join-Path $repoRoot 'target\release\acs.exe'
$binaryDestDir = Join-Path $repoRoot 'packages\npm-cli\vendor\win32-x64'
$binaryDest = Join-Path $binaryDestDir 'acs.exe'
$configSourceDir = Join-Path $repoRoot 'config'
$configDestDir = Join-Path $repoRoot 'packages\npm-cli\config'
$skillSourceDir = Join-Path $repoRoot 'skills\auto-cleanup-skill'
$skillDestDir = Join-Path $repoRoot 'packages\npm-cli\skills\auto-cleanup-skill'

Push-Location $repoRoot
try {
    cargo build --release
    New-Item -ItemType Directory -Path $binaryDestDir -Force | Out-Null
    New-Item -ItemType Directory -Path $configDestDir -Force | Out-Null
    New-Item -ItemType Directory -Path $skillDestDir -Force | Out-Null
    Copy-Item -Path $binarySource -Destination $binaryDest -Force
    Copy-Item -Path (Join-Path $configSourceDir '*.json') -Destination $configDestDir -Force
    Copy-Item -Path "$skillSourceDir\*" -Destination $skillDestDir -Recurse -Force
}
finally {
    Pop-Location
}
