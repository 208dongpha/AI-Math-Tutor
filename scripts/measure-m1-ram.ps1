<#
.SYNOPSIS
Samples working-set memory for the AI Math Tutor desktop process tree and the local
Ollama processes while a live diagnostic runs.

.DESCRIPTION
Run this script while the desktop app is open, then start the diagnostic in the app.
The script samples every -IntervalMs for -DurationSeconds and writes a JSON record with
baseline and peak working set for both sides. Shared pages are counted in every process,
so the two peaks must not be added together as exact physical RAM.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File scripts\measure-m1-ram.ps1 -DurationSeconds 120
#>
[CmdletBinding()]
param(
    [string]$AppProcessName = "ai-math-tutor-desktop",
    [string]$OutputPath,
    [ValidateRange(1, 600000)][int]$IntervalMs = 200,
    [ValidateRange(1, 3600)][int]$DurationSeconds = 120
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $OutputPath = Join-Path $PSScriptRoot "..\target\m1-ram-$stamp.json"
}

$outputDirectory = Split-Path -Parent $OutputPath
if (-not [string]::IsNullOrWhiteSpace($outputDirectory)) {
    New-Item -ItemType Directory -Force -Path $outputDirectory | Out-Null
}

function Get-ProcessSnapshot {
    Get-CimInstance Win32_Process |
        Select-Object ProcessId, ParentProcessId, Name, WorkingSetSize
}

function Expand-ProcessTree {
    param(
        [int[]]$RootIds,
        [object[]]$Snapshot
    )

    $childrenByParent = @{}
    foreach ($process in $Snapshot) {
        $parent = [int]$process.ParentProcessId
        if (-not $childrenByParent.ContainsKey($parent)) {
            $childrenByParent[$parent] = New-Object System.Collections.Generic.List[object]
        }
        $childrenByParent[$parent].Add($process)
    }

    $queue = New-Object System.Collections.Generic.Queue[object]
    foreach ($id in $RootIds) {
        $root = $Snapshot | Where-Object { $_.ProcessId -eq $id } | Select-Object -First 1
        if ($null -ne $root) {
            $queue.Enqueue($root)
        }
    }

    $visited = New-Object System.Collections.Generic.HashSet[int]
    $result = New-Object System.Collections.Generic.List[object]
    while ($queue.Count -gt 0) {
        $current = $queue.Dequeue()
        if (-not $visited.Add([int]$current.ProcessId)) {
            continue
        }
        $result.Add($current)
        $children = $childrenByParent[[int]$current.ProcessId]
        if ($null -ne $children) {
            foreach ($child in $children) {
                $queue.Enqueue($child)
            }
        }
    }

    return $result
}

function Get-SumBytes {
    param([object[]]$Processes)
    $total = 0
    foreach ($process in $Processes) {
        $total += [int64]$process.WorkingSetSize
    }
    return $total
}

function Convert-ToMb {
    param([int64]$Bytes)
    return [math]::Round($Bytes / 1MB, 1)
}

$appRoots = @()
$appNames = New-Object System.Collections.Generic.HashSet[string]
$ollamaNames = New-Object System.Collections.Generic.HashSet[string]
$appBaseline = $null
$appPeak = 0
$ollamaBaseline = $null
$ollamaPeak = 0
$samples = 0
$deadline = (Get-Date).AddSeconds($DurationSeconds)
$startedAt = Get-Date

while ((Get-Date) -lt $deadline) {
    $snapshot = Get-ProcessSnapshot
    $roots = @($snapshot | Where-Object { $_.Name -ieq "$AppProcessName.exe" } | ForEach-Object { [int]$_.ProcessId })

    if ($roots.Count -eq 0) {
        throw "Process '$AppProcessName' is not running. Start the desktop app before sampling."
    }

    $appTree = @(Expand-ProcessTree -RootIds $roots -Snapshot $snapshot)
    $ollamaRoots = @(
        $snapshot |
            Where-Object { $_.Name -ieq "ollama.exe" } |
            ForEach-Object { [int]$_.ProcessId }
    )
    $ollamaTree = @(
        Expand-ProcessTree -RootIds $ollamaRoots -Snapshot $snapshot |
            Where-Object { $_.Name -ieq "ollama.exe" -or $_.Name -like "llama-server*" }
    )

    $appBytes = Get-SumBytes -Processes $appTree
    $ollamaBytes = Get-SumBytes -Processes $ollamaTree

    if ($null -eq $appBaseline) {
        $appBaseline = $appBytes
        $ollamaBaseline = $ollamaBytes
        $appRoots = $roots
    }

    foreach ($process in $appTree) {
        [void]$appNames.Add($process.Name)
    }
    foreach ($process in $ollamaTree) {
        [void]$ollamaNames.Add($process.Name)
    }

    if ($appBytes -gt $appPeak) { $appPeak = $appBytes }
    if ($ollamaBytes -gt $ollamaPeak) { $ollamaPeak = $ollamaBytes }

    $samples += 1
    Start-Sleep -Milliseconds $IntervalMs
}

$elapsedSeconds = [math]::Round(((Get-Date) - $startedAt).TotalSeconds, 2)
$averageIntervalMs = if ($samples -gt 0) {
    [math]::Round($elapsedSeconds * 1000 / $samples, 1)
} else {
    0
}

$record = [ordered]@{
    capturedAt = $startedAt.ToUniversalTime().ToString("o")
    appProcessName = $AppProcessName
    metric = "WorkingSetSize sum over each process tree; shared pages are counted twice"
    intervalMs = $IntervalMs
    durationSeconds = $DurationSeconds
    elapsedSeconds = $elapsedSeconds
    averageIntervalMs = $averageIntervalMs
    intervalNote = "Requested interval; the CIM snapshot and process-tree walk add overhead, so actual samples may be slower."
    samples = $samples
    app = [ordered]@{
        rootCount = $appRoots.Count
        baselineBytes = $appBaseline
        peakBytes = $appPeak
        baselineMb = Convert-ToMb $appBaseline
        peakMb = Convert-ToMb $appPeak
        processNames = @($appNames | Sort-Object)
    }
    ollama = [ordered]@{
        baselineBytes = $ollamaBaseline
        peakBytes = $ollamaPeak
        baselineMb = Convert-ToMb $ollamaBaseline
        peakMb = Convert-ToMb $ollamaPeak
        processNames = @($ollamaNames | Sort-Object)
        note = "Ollama server and llama-server runner tree; the tray process is excluded"
    }
}

$record | ConvertTo-Json -Depth 6 | Set-Content -Path $OutputPath -Encoding UTF8

Write-Output "Samples: $samples (requested every $IntervalMs ms for $DurationSeconds s; actual average $averageIntervalMs ms)"
Write-Output ("App baseline/peak: {0} MB / {1} MB" -f (Convert-ToMb $appBaseline), (Convert-ToMb $appPeak))
Write-Output ("Ollama baseline/peak: {0} MB / {1} MB" -f (Convert-ToMb $ollamaBaseline), (Convert-ToMb $ollamaPeak))
Write-Output "Record: $OutputPath"
