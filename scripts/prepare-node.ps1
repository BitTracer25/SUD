# Builds the node and copies it where the installer expects it (src-tauri\binaries).
# Run once before "cargo tauri dev" or "cargo tauri build".
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

cargo build -p sud-node --release
New-Item -ItemType Directory -Force "src-tauri\binaries" | Out-Null
Copy-Item "target\release\pqc_wallet.exe" "src-tauri\binaries\pqc_wallet-x86_64-pc-windows-msvc.exe" -Force
Write-Host "Node ready: src-tauri\binaries\pqc_wallet-x86_64-pc-windows-msvc.exe"
