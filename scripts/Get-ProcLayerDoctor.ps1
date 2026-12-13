# SPDX-License-Identifier: GPL-3.0-only
[CmdletBinding()]
param([string]$BinaryPath = $(if (Test-Path (Join-Path $PSScriptRoot 'proclayer.exe')) { Join-Path $PSScriptRoot 'proclayer.exe' } else { Join-Path $PSScriptRoot '..\target\release\proclayer.exe' }))
$ErrorActionPreference = 'Stop'
$core = $null
$agent = $null
$errorsFound = @()
if (Test-Path -LiteralPath $BinaryPath -PathType Leaf) {
    $raw = & $BinaryPath doctor --json
    $code = $LASTEXITCODE
    try { $core = ($raw -join "`n") | ConvertFrom-Json } catch { $errorsFound += 'Invalid core diagnostic output' }
    if ($code -ne 0) { $errorsFound += 'Core diagnostic failed' }
    $raw = & $BinaryPath status --json 2>$null
    if ($LASTEXITCODE -eq 0) {
        try { $agent = ($raw -join "`n") | ConvertFrom-Json } catch { $errorsFound += 'Invalid agent status' }
    }
} else { $errorsFound += 'Core executable not found; build first' }
$local = & (Join-Path $PSScriptRoot 'Manage-ProcLayerLab.ps1') -Action Status | ConvertFrom-Json
$hostProfile = & (Join-Path $PSScriptRoot 'Get-TaskManagerProfile.ps1') | ConvertFrom-Json
[pscustomobject]@{
    schema = 1; release = '0.1.0-alpha.4'; core = $core; agent = $agent
    agent_reachable = ($null -ne $agent); local_opt_in = $local.local_opt_in
    os_build = $hostProfile.os_build; os_architecture = $hostProfile.os_architecture
    taskmgr = @($hostProfile.taskmgr); native_verified = $false; errors = $errorsFound
    note = 'Local diagnostic report. Review before sharing. No process names, command lines, or SID collected by this report.'
} | ConvertTo-Json -Depth 8
