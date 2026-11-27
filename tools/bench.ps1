<#
.SYNOPSIS
  Measures rKey's memory, CPU and size, the numbers README and the release notes show.

.DESCRIPTION
  Starts rkey.exe in portable mode with tools/bench-config.toml (16 hotkeys), waits
  for it to settle, then reads Windows' own counters:
    private_ws_kb  Task Manager's "Memory" column (private working set)
    private_kb     private bytes (commit charge)
    ws_kb          working set
    cpu_pct        CPU over the idle window, % of one core
    handles, threads, exe_kb
  With -Settings, also opens rkey-settings.exe and measures it with the window shown,
  then closes it and checks the memory came back (it must exit, AGENTS.md).
  With -Compare, measures an already running program (e.g. WinHotKey) the same way.
  With -Enforce, fails when rkey.exe passes the ceilings below.

.EXAMPLE
  pwsh tools/bench.ps1
  pwsh tools/bench.ps1 -Compare WinHotKey
#>
param(
  [string]$Exe = "target/release/rkey.exe",
  [string]$Settings,
  [string]$Compare,
  [string]$Label = "local",
  [string]$Json,
  [int]$SettleSeconds = 5,
  [int]$IdleSeconds = 30,
  [switch]$Enforce
)

$ErrorActionPreference = 'Stop'

# Ceilings for the daemon, idle with 16 hotkeys. WinHotKey 0.70 measured
# 1,444 KB private working set and 2,788 KB private bytes (2026-11-27).
$MaxPrivateWsKb = 1024
$MaxPrivateKb   = 2560  # under WinHotKey 0.70 (2,704 to 2,788 KB measured); Arm runners read ~2,140
$MaxCpuPct      = 0.5   # a shared CI runner wakes it now and then

Add-Type -Namespace RKeyBench -Name Native -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct PROCESS_MEMORY_COUNTERS_EX2 {
  public uint cb; public uint PageFaultCount;
  public UIntPtr PeakWorkingSetSize; public UIntPtr WorkingSetSize;
  public UIntPtr QuotaPeakPagedPoolUsage; public UIntPtr QuotaPagedPoolUsage;
  public UIntPtr QuotaPeakNonPagedPoolUsage; public UIntPtr QuotaNonPagedPoolUsage;
  public UIntPtr PagefileUsage; public UIntPtr PeakPagefileUsage; public UIntPtr PrivateUsage;
  public UIntPtr PrivateWorkingSetSize; public ulong SharedCommitUsage;
}
[DllImport("psapi.dll", SetLastError = true)]
public static extern bool GetProcessMemoryInfo(IntPtr h, out PROCESS_MEMORY_COUNTERS_EX2 c, uint cb);
'@

function Measure-Proc([System.Diagnostics.Process]$p, [string]$path) {
  $p.Refresh()
  $cpu0 = $p.TotalProcessorTime; $t0 = [DateTime]::UtcNow
  Start-Sleep -Seconds $IdleSeconds
  $p.Refresh()
  $cpu = ($p.TotalProcessorTime - $cpu0).TotalMilliseconds / ([DateTime]::UtcNow - $t0).TotalMilliseconds * 100
  $c = New-Object RKeyBench.Native+PROCESS_MEMORY_COUNTERS_EX2
  $c.cb = [Runtime.InteropServices.Marshal]::SizeOf($c)
  [void][RKeyBench.Native]::GetProcessMemoryInfo($p.Handle, [ref]$c, $c.cb)
  [ordered]@{
    private_ws_kb = [math]::Round([double]$c.PrivateWorkingSetSize.ToUInt64() / 1KB)
    private_kb    = [math]::Round([double]$c.PrivateUsage.ToUInt64() / 1KB)
    ws_kb         = [math]::Round([double]$c.WorkingSetSize.ToUInt64() / 1KB)
    cpu_pct       = [math]::Round($cpu, 2)
    handles       = $p.HandleCount
    threads       = $p.Threads.Count
    exe_kb        = if ($path) { [math]::Round((Get-Item $path).Length / 1KB) } else { $null }
  }
}

$result = [ordered]@{
  label   = $Label
  date    = (Get-Date -Format 'yyyy-MM-dd')
  machine = "$((Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()), $((Get-CimInstance Win32_OperatingSystem).Caption)"
}

# Portable mode: a config.toml next to the exe wins (AGENTS.md).
$work = Join-Path ([IO.Path]::GetTempPath()) "rkey-bench-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
Copy-Item $Exe $work
Copy-Item (Join-Path $PSScriptRoot 'bench-config.toml') (Join-Path $work 'config.toml')
$daemonPath = Join-Path $work (Split-Path $Exe -Leaf)

$daemon = Start-Process $daemonPath -PassThru
try {
  Start-Sleep -Seconds $SettleSeconds
  $result.daemon = Measure-Proc $daemon $Exe

  if ($Settings) {
    $ui = Start-Process $Settings -PassThru
    Start-Sleep -Seconds $SettleSeconds
    $IdleSeconds_saved = $IdleSeconds; $IdleSeconds = 10
    $result.settings = Measure-Proc $ui $Settings
    $IdleSeconds = $IdleSeconds_saved
    $ui.CloseMainWindow() | Out-Null
    if (-not $ui.WaitForExit(5000)) { throw "rkey-settings.exe didn't exit after its window closed" }
  }
} finally {
  Stop-Process -Id $daemon.Id -ErrorAction SilentlyContinue
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($Compare) {
  $other = Get-Process $Compare -ErrorAction Stop | Select-Object -First 1
  $result.compare = Measure-Proc $other $other.Path
  $result.compare.name = $Compare
}

$out = $result | ConvertTo-Json -Depth 4
if ($Json) { $out | Set-Content -Encoding utf8 $Json }
$out

if ($Enforce) {
  $d = $result.daemon
  $fail = @()
  if ($d.private_ws_kb -gt $MaxPrivateWsKb) { $fail += "private working set $($d.private_ws_kb) KB > $MaxPrivateWsKb KB" }
  if ($d.private_kb -gt $MaxPrivateKb) { $fail += "private bytes $($d.private_kb) KB > $MaxPrivateKb KB" }
  if ($d.cpu_pct -gt $MaxCpuPct) { $fail += "idle CPU $($d.cpu_pct) % > $MaxCpuPct %" }
  if ($fail) { throw "rkey.exe is over its ceilings: $($fail -join '; ')" }
}
