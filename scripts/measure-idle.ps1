[CmdletBinding(DefaultParameterSetName = 'Launch')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Launch')] [string] $Executable,
    [Parameter(Mandatory, ParameterSetName = 'Attach')] [ValidateRange(1, 2147483647)] [int] $ProcessId,
    [ValidateRange(8, 60)] [int] $Seconds = 15,
    [ValidateRange(0, 60)] [int] $WarmupSeconds = 5
)
$ErrorActionPreference = 'Stop'
$ownsProcess = $PSCmdlet.ParameterSetName -eq 'Launch'
if ($ownsProcess) {
    if (Get-Process -Name 'PocketMic' -ErrorAction SilentlyContinue) {
        throw 'Quit the running PocketMic instance before measuring a fresh process.'
    }
    $path = (Resolve-Path -LiteralPath $Executable).Path
    $start = Start-Process -FilePath $path -WindowStyle Hidden -PassThru
} else {
    $start = Get-Process -Id $ProcessId
    if ($start.ProcessName -ne 'PocketMic') { throw 'The selected process is not PocketMic.' }
}
function Get-PocketMicTree([int] $RootId) {
    $all = @(Get-CimInstance Win32_Process | Where-Object Name -in @('PocketMic.exe','msedgewebview2.exe'))
    $ids = [Collections.Generic.HashSet[int]]::new()
    $ids.Add($RootId) | Out-Null
    do {
        $previousCount = $ids.Count
        foreach ($entry in $all) {
            if ($ids.Contains([int]$entry.ParentProcessId)) { $ids.Add([int]$entry.ProcessId) | Out-Null }
        }
    } while ($ids.Count -gt $previousCount)
    @(Get-Process -Id @($ids) -ErrorAction SilentlyContinue)
}
try {
    Start-Sleep -Seconds $WarmupSeconds
    $first = @(Get-PocketMicTree $start.Id)
    if ($first.Count -eq 0) { throw 'PocketMic exited during startup.' }
    $cpuStart = @{}
    foreach ($process in $first) { $cpuStart[$process.Id] = $process.CPU }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    $last = @(Get-PocketMicTree $start.Id)
    if ($last.Count -eq 0) { throw 'PocketMic exited during the measurement.' }
    $elapsed = $clock.Elapsed.TotalSeconds
    $cpuTime = 0
    foreach ($process in $last) {
        $cpuTime += [math]::Max(0, $process.CPU - [double]$cpuStart[$process.Id])
    }
    $processors = [Environment]::ProcessorCount
    [pscustomobject]@{
        DurationSeconds = [math]::Round($elapsed, 2)
        CpuPercentOfHost = [math]::Round($cpuTime / $elapsed / $processors * 100, 3)
        WorkingSetMiB = [math]::Round((($last | Measure-Object WorkingSet64 -Sum).Sum / 1MB), 1)
        PrivateMiB = [math]::Round((($last | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB), 1)
        WebViewProcesses = @($last | Where-Object Name -eq 'msedgewebview2').Count
        LogicalProcessors = $processors
    }
}
finally {
    if ($ownsProcess -and !$start.HasExited) {
        $start.CloseMainWindow() | Out-Null
        if (!$start.WaitForExit(4000)) { Stop-Process -Id $start.Id -ErrorAction SilentlyContinue }
    }
}
