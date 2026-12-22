# SPDX-License-Identifier: GPL-3.0-only
# Evidence gathering only: never installs or enables Windhawk and never certifies a build.
[CmdletBinding()]
param(
    [ValidateSet('Alpha1','Alpha2')]
    [string]$Stage = 'Alpha1',
    [Parameter(Mandatory)]
    [string]$OutputDirectory,
    [string]$Executable = (Join-Path $PSScriptRoot '..\target\release\proclayer.exe')
)
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) {
    throw 'Requires Windows 11 x64.'
}
if (-not [Environment]::Is64BitOperatingSystem -or
    [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Requires Windows x64.'
}
$folder = [IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$exe = [IO.Path]::GetFullPath($Executable)
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Build ProcLayer first: $exe" }
$record = [ordered]@{
    schema = 1
    stage = $Stage
    collected_at_utc = [DateTime]::UtcNow.ToString('o')
    machine_validation = 'NOT VERIFIED'
    windhawk_compilation = 'NOT TESTED'
    native_menu = 'NOT TESTED'
    safe_unload = 'NOT TESTED'
    os = $null
    taskmgr = $null
    windhawk_version = 'RECORD MANUALLY'
    commands = @()
    manual_checks = @()
}
try {
    $os = Get-CimInstance Win32_OperatingSystem
    $record.os = [ordered]@{ build = $os.BuildNumber; architecture = $os.OSArchitecture; caption = $os.Caption }
    if ([int]$os.BuildNumber -lt 22000) { throw 'Windows 11 build 22000 or newer required.' }
    $record.taskmgr = (& (Join-Path $PSScriptRoot 'Get-TaskManagerProfile.ps1') | ConvertFrom-Json)
} catch {
    $record.manual_checks += "OS/profile discovery failed: $($_.Exception.Message)"
}
function Invoke-Recorded([string]$Name, [string[]]$Arguments) {
    $output = (& $exe @Arguments 2>&1 | Out-String)
    $exit = $LASTEXITCODE
    $record.commands += [ordered]@{ command = "proclayer $($Arguments -join ' ')"; exit_code = $exit; output = $output.Trim() }
    if ($exit -ne 0) { $record.manual_checks += "$Name returned exit code $exit." }
}
Invoke-Recorded 'Version' @('version')
Invoke-Recorded 'Doctor' @('doctor')
Invoke-Recorded 'Process list' @('process','list','--json')
# Deliberately do not start an agent; avoid disturbing an existing user session.
$record.manual_checks += @(
    'Manually compare process list with Task Manager Details; record discrepancies.'
    'Compile the alpha.1 source in real Windhawk; record actual compiler output and mod logs.'
    'Verify normal Task Manager exit, restart, disable, reload and rollback in Windhawk.'
    'Start agent run in a separate non-elevated terminal; verify ping/status, stop, failed status while stopped, restart, and second-instance refusal.'
    'Record actual Windhawk version, host class/version, timestamps, pass/fail, logs and crashes. Never mark verified without evidence.'
)
if ($Stage -eq 'Alpha2') {
    $record.manual_checks += @(
        'Enable via explicit local recovery switch and exact version/class only after checking profile.'
        'Compile the alpha.2 source in real Windhawk; test Ctrl+Shift+F12, modifier rejection, diagnostics, About, Escape and ordinary shortcuts.'
        'Check focus, key repeat, different DPI/themes, agent offline/reconnect, and manual refresh.'
        'Dismiss modal UI before disabling mod; verify rollback and ordinary Task Manager shutdown.'
        'Record a negative result if DispatchMessageW never receives the shortcut. Do not claim compatibility.'
    )
}
$path = Join-Path $folder ("$($Stage.ToLowerInvariant())-evidence.json")
$record | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $path -Encoding UTF8
Write-Output "Preliminary evidence recorded: $path"
Write-Output 'Manual Windhawk and Task Manager verification remains REQUIRED.'
