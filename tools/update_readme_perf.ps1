<#
.SYNOPSIS
  Rewrites README's "How light is it?" table from a tools/bench.ps1 JSON file.
  Only the block between <!-- perf:start --> and <!-- perf:end --> changes.
  WinHotKey's column is the local measurement from 2026-11-27 (it can't run on CI).
#>
param(
  [Parameter(Mandatory)] [string]$Json,
  [Parameter(Mandatory)] [string]$Tag,
  [string]$Readme = "README.md"
)
$ErrorActionPreference = 'Stop'
$b = Get-Content $Json -Raw | ConvertFrom-Json
$d = $b.daemon
$n = { param($v) '{0:N0}' -f [double]$v }

$settingsRow = if ($b.settings) {
  "| Settings window, while open | $(& $n $b.settings.private_kb) KB private bytes; 0 KB once closed | not measured |"
} else { $null }

$block = @"
<!-- perf:start -->
| Idle, 16 hotkeys registered | rKey $Tag | WinHotKey 0.70 |
|---|---|---|
| Memory (Task Manager's "Memory", private working set) | $(& $n $d.private_ws_kb) KB | 1,444 KB |
| Private bytes | $(& $n $d.private_kb) KB | 2,788 KB |
| CPU while idle | $($d.cpu_pct) % | 0 % |
| Size of the program that stays running | $(& $n $d.exe_kb) KB | 470 KB (``WinHotKey.exe``; the settings program is another 940 KB) |
$settingsRow

*rKey measured on $($b.date) on $($b.machine) by ``tools/bench.ps1`` (GitHub runner, release build). WinHotKey measured on a Windows 11 desktop on 27 November 2026.*
<!-- perf:end -->
"@ -replace "(?m)^\r?\n(?=\r?\n\*)", ""

$text = Get-Content $Readme -Raw
$new = [regex]::Replace($text, '(?s)<!-- perf:start -->.*?<!-- perf:end -->', [System.Text.RegularExpressions.MatchEvaluator]{ param($m) $block.Trim() })
Set-Content -Encoding utf8 -NoNewline $Readme $new
