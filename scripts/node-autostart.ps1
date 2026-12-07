# Starts the SUD node hidden when you sign in to Windows (no console window).
#   .\scripts\node-autostart.ps1 -Install     asks for the node password once
#   .\scripts\node-autostart.ps1 -Uninstall   removes the task and the password file
# The password is stored in %USERPROFILE%\.sud_chain\node\node.pass, readable only by your Windows account.
param(
    [switch]$Install,
    [switch]$Uninstall,
    [string]$NodeExe = "$PSScriptRoot\..\target\release\pqc_wallet.exe",
    [string]$DataDir = "$env:USERPROFILE\.sud_chain\node"
)
$ErrorActionPreference = "Stop"
$TaskName = "SUD Node"
$PassFile = Join-Path $DataDir "node.pass"

if ($Uninstall) {
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction SilentlyContinue
    Remove-Item $PassFile -Force -ErrorAction SilentlyContinue
    Write-Host "Autostart removed."
    exit 0
}
if (-not $Install) { Write-Host "Use -Install or -Uninstall."; exit 1 }

$NodeExe = (Resolve-Path $NodeExe).Path
New-Item -ItemType Directory -Force $DataDir | Out-Null

$secure = Read-Host "Node wallet password" -AsSecureString
$plain = [System.Net.NetworkCredential]::new("", $secure).Password
Set-Content -Path $PassFile -Value $plain -Encoding ASCII -NoNewline

# Only your Windows account may read the password file.
$acl = Get-Acl $PassFile
$acl.SetAccessRuleProtection($true, $false)
$acl.SetAccessRule((New-Object System.Security.AccessControl.FileSystemAccessRule($env:USERNAME, "FullControl", "Allow")))
Set-Acl $PassFile $acl

$launch = "`$env:SUD_WALLET_PASSWORD_FILE = '$PassFile'; " +
          "Start-Process -WindowStyle Hidden -FilePath '$NodeExe' -ArgumentList '`"$DataDir`"','9000','8080'"
$action = New-ScheduledTaskAction -Execute "powershell.exe" -Argument "-NoProfile -WindowStyle Hidden -Command `"$launch`""
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero)
Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings -Description "Runs the SUD Chain node at sign-in" -Force | Out-Null
Start-ScheduledTask -TaskName $TaskName
Write-Host "Autostart installed. The node starts at sign-in. Its API: http://127.0.0.1:8080"
