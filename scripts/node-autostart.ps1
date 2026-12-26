# Starts the SUD node hidden at Windows sign-in (no console window).
#   .\scripts\node-autostart.ps1 -Install     asks for the node password once
#   .\scripts\node-autostart.ps1 -Uninstall   removes the task and the saved password
#
# The password is stored with Windows DPAPI: encrypted with a key tied to your Windows
# account on this PC. The file is useless if copied elsewhere or read by another user.
# At sign-in the launcher decrypts it in memory and passes it to the node through an
# environment variable, so it is never written to disk in plain text.
param(
    [switch]$Install,
    [switch]$Uninstall,
    [string]$NodeExe = "$PSScriptRoot\..\target\release\pqc_wallet.exe",
    [string]$DataDir = "$env:USERPROFILE\.sud_chain\node",
    [string]$ApiBind = "127.0.0.1"   # use 0.0.0.0 to reach the node from other devices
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

# 1. Save the password encrypted with DPAPI.
$secure = Read-Host "Node wallet password" -AsSecureString
$secure | ConvertFrom-SecureString | Set-Content -Path $PassFile -Encoding ASCII

# 2. Only your Windows account may read the encrypted file.
$acl = Get-Acl $PassFile
$acl.SetAccessRuleProtection($true, $false)
$acl.SetAccessRule((New-Object System.Security.AccessControl.FileSystemAccessRule($env:USERNAME, "FullControl", "Allow")))
Set-Acl $PassFile $acl

# 3. Startup launcher: decrypt in memory, set the environment variable, start the node hidden.
$launcher = @"
`$s = Get-Content -LiteralPath '$PassFile' | ConvertTo-SecureString
`$env:SUD_WALLET_PASSWORD = [System.Net.NetworkCredential]::new('', `$s).Password
Start-Process -WindowStyle Hidden -FilePath '$NodeExe' -ArgumentList '"$DataDir"','9000','8080','--api-bind','$ApiBind'
"@
# The launcher is passed encoded, so quotes in the paths cannot break the command.
$encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes($launcher))

$action = New-ScheduledTaskAction -Execute "powershell.exe" -Argument "-NoProfile -WindowStyle Hidden -EncodedCommand $encoded"
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero)
Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings -Description "Runs the SUD Chain node at sign-in" -Force | Out-Null
Start-ScheduledTask -TaskName $TaskName

Write-Host "Autostart installed. The password is protected with Windows DPAPI."
Write-Host "The node starts at sign-in. Its API: http://$($ApiBind):8080"