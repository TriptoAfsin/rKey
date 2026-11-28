<#
Tests the installer: a fresh install, and updates from an old per-user rKey
(installed to %LOCALAPPDATA%\Programs\rKey) in each startup mode, then
uninstalling. Needs admin rights and changes this PC's rKey install, startup
entries, service and %APPDATA%\rKey, so it refuses to run outside CI.

  pwsh tools/test_installer.ps1 -Setup dist\rKey_x_x64_setup.exe -OldVersion 0.1.5
#>
param(
  [Parameter(Mandatory)] [string]$Setup,
  [string]$OldVersion = '0.1.5'
)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This test changes the rKey install on this PC; it only runs in CI.' }

$Setup = (Resolve-Path $Setup).Path
$NewDir = Join-Path $env:ProgramFiles 'rKey'
$OldDir = Join-Path $env:LOCALAPPDATA 'Programs\rKey'
$Data = Join-Path $env:APPDATA 'rKey'
$AppKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B6F2E4A-1C3D-4E8B-9A57-2D6C0F1B8E3A}_is1'
$RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$script:failed = 0

function Check($ok, $what) {
  if ($ok) { "  ok    $what" } else { "  FAIL  $what"; $script:failed++ }
}
function Silent($exe, [string[]]$more = @()) {
  # Waits for setup only. (Start-Process -Wait also waits for every program
  # setup starts, and rkey.exe keeps running.)
  $p = [Diagnostics.Process]::Start($exe, ((@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $more) -join ' '))
  if (-not $p.WaitForExit(300000)) { throw "$exe didn't finish in 5 minutes" }
  if ($p.ExitCode -ne 0) { throw "$exe exited with $($p.ExitCode)" }
}
function Mode($exe) { ((& $exe startup status --json | Out-String) | ConvertFrom-Json).startup }
function Clean {
  foreach ($u in @("$NewDir\unins000.exe", "$OldDir\unins000.exe")) { if (Test-Path $u) { Silent $u } }
  & sc.exe stop rKey *> $null; & sc.exe delete rKey *> $null
  & schtasks.exe /Delete /TN 'rKey\rKey' /F *> $null
  Remove-ItemProperty $RunKey -Name rKey -ErrorAction SilentlyContinue
  Get-Process rkey, rkey-settings -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 1
  Remove-Item $NewDir, $OldDir -Recurse -Force -ErrorAction SilentlyContinue
}

# Hotkeys that must survive every step.
New-Item -ItemType Directory -Force $Data | Out-Null
@'
version = 1

[[hotkey]]
id = "installer-test"
keys = "Ctrl+Alt+Shift+F20"
action = { type = "launch", path = 'C:\Windows\System32\notepad.exe' }
'@ | Set-Content (Join-Path $Data 'config.toml') -Encoding utf8
$ConfigHash = (Get-FileHash (Join-Path $Data 'config.toml')).Hash

$old = Join-Path $env:TEMP "rKey_${OldVersion}_x64_setup.exe"
Invoke-WebRequest "https://github.com/TriptoAfsin/rKey/releases/download/v$OldVersion/rKey_${OldVersion}_x64_setup.exe" -OutFile $old

Clean
"fresh install, with Start rKey when I sign in"
Silent $Setup @('/TASKS=startup')
Check (Test-Path "$NewDir\rkey.exe") 'installed to Program Files'
Check ((Mode "$NewDir\rkey.exe") -eq 'on') 'starts at sign-in'
Check ((Get-ItemProperty $RunKey -ErrorAction SilentlyContinue).rKey -like "*$NewDir\rkey.exe*") 'the sign-in entry points at Program Files'
Check ($null -ne (Get-Process rkey -ErrorAction SilentlyContinue)) 'rkey.exe is running'

foreach ($mode in 'off', 'on', 'elevated', 'service', 'service-elevated') {
  Clean
  "update from per-user $OldVersion, started: $mode"
  Silent $old @('/TASKS=')
  if ($mode -ne 'off') { & "$OldDir\rkey.exe" startup apply $mode | Out-Null }
  Check ((Mode "$OldDir\rkey.exe") -eq $mode) "old install set to $mode"

  Silent $Setup
  Check (Test-Path "$NewDir\rkey.exe") 'installed to Program Files'
  Check (-not (Test-Path "$OldDir\rkey.exe")) 'the old program files are gone'
  Check (-not (Test-Path "HKCU:\$AppKey")) 'the old Apps entry is gone'
  Check (Test-Path "HKLM:\$AppKey") 'the new Apps entry is there'
  Check (-not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\rKey.lnk")) 'the old Start menu shortcut is gone'
  Check ((Mode "$NewDir\rkey.exe") -eq $mode) "still starts the same way ($mode)"
  switch ($mode) {
    'on' { Check ((Get-ItemProperty $RunKey).rKey -like "*$NewDir\rkey.exe*") 'the sign-in entry points at Program Files' }
    'elevated' { Check ((& schtasks.exe /Query /TN 'rKey\rKey' /XML | Out-String) -like "*$NewDir\rkey.exe*") 'the task points at Program Files' }
    { $_ -like 'service*' } {
      $svc = Get-CimInstance Win32_Service -Filter "Name='rKey'"
      Check ($svc.PathName -like "*$NewDir\rkey.exe*") 'the service runs from Program Files'
      Check ($svc.State -eq 'Running') 'the service is running'
      Check (($svc.PathName -like '*--elevated*') -eq ($mode -eq 'service-elevated')) 'admin rights kept as they were'
    }
  }
  # The admin task and the service start rKey in a signed-in desktop, which a
  # CI runner may not have; their entries are checked above.
  if ($mode -in 'off', 'on') {
    Check ($null -ne (Get-Process rkey -ErrorAction SilentlyContinue)) 'rkey.exe is running'
  }
  Check ((Get-FileHash (Join-Path $Data 'config.toml')).Hash -eq $ConfigHash) 'hotkeys untouched'
}

"update Program Files to Program Files (the service running)"
Silent $Setup
$svc = Get-CimInstance Win32_Service -Filter "Name='rKey'"
Check ($svc.State -eq 'Running' -and $svc.PathName -like "*$NewDir\rkey.exe*") 'the service runs the new copy'

"uninstall"
Silent "$NewDir\unins000.exe"
Check (-not (Test-Path "$NewDir\rkey.exe")) 'program files removed'
Check ($null -eq (Get-Service rKey -ErrorAction SilentlyContinue)) 'the service is removed'
Check (-not (Test-Path "HKLM:\$AppKey")) 'the Apps entry is removed'
Check ((Get-FileHash (Join-Path $Data 'config.toml')).Hash -eq $ConfigHash) 'hotkeys kept'

if ($script:failed) { throw "$($script:failed) installer check(s) failed" }
'all installer checks passed'
