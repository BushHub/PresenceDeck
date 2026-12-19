# Measures idle memory and CPU of a PresenceDeck build on Windows.
#
#   scripts/measure-idle.ps1 -Binary <path to presencedeck.exe>
#
# Five cases: window open, window closed to the tray after being open, a
# start in the tray only (--minimized), the tray panel opened by a second
# launch with --panel, and the panel closed again the same way. Memory is the private working set
# summed over the app and its WebView2 processes, the same number as the
# Memory column of the Task Manager. CPU is the average over the sample
# period, in percent of one core. In GitHub Actions the result is also added
# to the job summary.

param(
  [Parameter(Mandatory = $true)][string]$Binary,
  [int]$Warmup = 15,
  [int]$Sample = 30
)

$ErrorActionPreference = 'Stop'

function Get-TreeIds([int]$Root) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
  $ids = @($Root)
  $queue = @($Root)
  while ($queue.Count -gt 0) {
    $next = @($all | Where-Object { $queue -contains $_.ParentProcessId } | ForEach-Object { [int]$_.ProcessId })
    $ids += $next
    $queue = $next
  }
  return $ids
}

function Get-PrivateBytes([int[]]$Ids) {
  $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process |
    Where-Object { $Ids -contains [int]$_.IDProcess }
  return [double](($perf | Measure-Object -Property WorkingSetPrivate -Sum).Sum)
}

function Get-CpuMs([int[]]$Ids) {
  $sum = 0.0
  foreach ($id in $Ids) {
    $process = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($process) { $sum += $process.TotalProcessorTime.TotalMilliseconds }
  }
  return $sum
}

$rows = @()

function Measure-Case([System.Diagnostics.Process]$App, [string]$Label) {
  $ids = Get-TreeIds $App.Id
  $before = Get-CpuMs $ids
  Start-Sleep -Seconds $Sample
  $ids = Get-TreeIds $App.Id
  $after = Get-CpuMs $ids
  $memory = (Get-PrivateBytes $ids) / 1MB
  $cpu = ($after - $before) / ($Sample * 10)
  $script:rows += ('| {0} | {1:N1} MB | {2:N2} % | {3} |' -f $Label, $memory, $cpu, $ids.Count)
}

function Stop-App([System.Diagnostics.Process]$App) {
  foreach ($id in (Get-TreeIds $App.Id)) {
    Stop-Process -Id $id -Force -ErrorAction SilentlyContinue
  }
  Start-Sleep -Seconds 2
}

$app = Start-Process -FilePath $Binary -PassThru
Start-Sleep -Seconds $Warmup
Measure-Case $app 'Window open'
$app.Refresh()
if ($app.CloseMainWindow()) {
  Start-Sleep -Seconds $Warmup
  Measure-Case $app 'Window closed to tray'
} else {
  $rows += '| Window closed to tray | n/a | n/a | n/a |'
}
Stop-App $app

$app = Start-Process -FilePath $Binary -ArgumentList '--minimized' -PassThru
Start-Sleep -Seconds $Warmup
Measure-Case $app 'Started in tray'
# A second launch hands --panel to the running app and exits.
Start-Process -FilePath $Binary -ArgumentList '--panel' -Wait
Start-Sleep -Seconds $Warmup
Measure-Case $app 'Tray panel open'
Start-Process -FilePath $Binary -ArgumentList '--panel' -Wait
Start-Sleep -Seconds $Warmup
Measure-Case $app 'Tray panel closed'
Stop-App $app

$report = @(
  '### Idle usage: Windows'
  ''
  '| Case | Private working set | CPU | Processes |'
  '| --- | --- | --- | --- |'
) + $rows
$report | Write-Output
if ($env:GITHUB_STEP_SUMMARY) {
  $report | Out-File -FilePath $env:GITHUB_STEP_SUMMARY -Append -Encoding utf8
}
