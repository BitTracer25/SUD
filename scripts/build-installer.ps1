# Builds the node, then the desktop app with the node inside, as an NSIS installer.
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

& "$PSScriptRoot\prepare-node.ps1"
Set-Location src-tauri
cargo tauri build --bundles nsis
Set-Location ..
Write-Host "Installer is in target\release\bundle\nsis\"
