# SPDX-License-Identifier: GPL-3.0-only
#requires -Version 7.0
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
# Keep non-zero native exit codes available for the evidence record.
$PSNativeCommandUseErrorActionPreference = $false
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) {
    throw 'Requires Windows 11 x64.'
}
if (-not [Environment]::Is64BitProcess -or
    [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64' -or
    [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Requires Windows x64.'
}
$os = Get-CimInstance Win32_OperatingSystem
if ([int]$os.ProductType -ne 1 -or [int]$os.BuildNumber -lt 22000) {
    throw 'Windows 11 client build 22000 or newer required; server CI is not host acceptance.'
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
    os = [ordered]@{ build = $os.BuildNumber; architecture = $os.OSArchitecture; caption = $os.Caption }
    executable_sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    source_sha256 = [ordered]@{}
    taskmgr = $null
    windhawk_version = 'RECORD MANUALLY'
    commands = @()
    manual_checks = @()
}
try {
    $record.taskmgr = (& (Join-Path $PSScriptRoot 'Get-TaskManagerProfile.ps1') | ConvertFrom-Json)
} catch {
    $record.manual_checks += "OS/profile discovery failed: $($_.Exception.Message)"
}
$repo = Split-Path $PSScriptRoot -Parent
foreach ($source in @('native\windhawk\proclayer-foundation.wh.cpp', 'native\windhawk\proclayer-integration-lab.wh.cpp')) {
    $sourcePath = Join-Path $repo $source
    if (Test-Path -LiteralPath $sourcePath -PathType Leaf) {
        $record.source_sha256[$source] = (Get-FileHash -LiteralPath $sourcePath -Algorithm SHA256).Hash
    }
}
function Invoke-Recorded([string]$Name, [string[]]$Arguments) {
    $output = (& $exe @Arguments 2>&1 | Out-String)
    $exit = $LASTEXITCODE
    $record.commands += [ordered]@{ command = "proclayer $($Arguments -join ' ')"; exit_code = $exit; output = $output.Trim() }
    if ($exit -ne 0) { $record.manual_checks += "$Name returned exit code $exit." }
}
Invoke-Recorded 'Version' @('version','--json')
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
$stamp = [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ')
$path = Join-Path $folder ("$($Stage.ToLowerInvariant())-$stamp-evidence.json")
$record | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $path -Encoding UTF8
Write-Output "Preliminary evidence recorded: $path"
Write-Output 'Manual Windhawk and Task Manager verification remains REQUIRED.'
