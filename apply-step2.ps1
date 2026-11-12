# Step 2: move the node and CLI into their own crates and add the HTTP API.
# Put this folder (step2-split) inside D:\QB\SUD\SUD, then run from the project root:
#   .\step2-split\apply-step2.ps1
# It moves files with git mv (history kept) and copies the new files into place.

$ErrorActionPreference = "Stop"
if ((git branch --show-current) -ne "split-apps") { throw "Switch to split-apps first: git checkout split-apps" }
$files = Join-Path $PSScriptRoot "files"

# 1. Move the node and CLI into their crates (skip if already moved)
New-Item -ItemType Directory -Force "crates\sud-node\src", "crates\sud-cli\src", "web\explorer" | Out-Null
if (Test-Path "src\main.rs")        { git mv "src\main.rs" "crates\sud-node\src\main.rs" }
if (Test-Path "src\bin\pqc_cli.rs") { git mv "src\bin\pqc_cli.rs" "crates\sud-cli\src\main.rs" }

# 2. Copy the new and changed files from the files folder
Get-ChildItem -Path $files -Recurse -File | ForEach-Object {
    $rel = $_.FullName.Substring($files.Length + 1)
    New-Item -ItemType Directory -Force (Split-Path $rel -Parent) | Out-Null
    Copy-Item $_.FullName $rel -Force
    Write-Host "updated $rel"
}

# 3. Remove the now-empty old src\bin folder if nothing is left in it
if ((Test-Path "src\bin") -and -not (Get-ChildItem "src\bin")) { Remove-Item "src\bin" }

Write-Host ""
Write-Host "Done. Now run the checks:"
Write-Host "  cargo test -p pqc_wallet --lib"
Write-Host "  cargo build -p sud-node -p sud-cli"
Write-Host "  cd src-tauri; cargo check; cd .."
Write-Host "Then delete the step2-split folder."