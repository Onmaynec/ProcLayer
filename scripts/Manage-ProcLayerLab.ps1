# SPDX-License-Identifier: GPL-3.0-only
[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidateSet('Status','Discover','Validate','EnableLab','SafeMode')]
    [string]$Action = 'Status',
    [string]$ProfilePath
)
$ErrorActionPreference = 'Stop'
if (-not [Environment]::Is64BitProcess -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Run in 64-bit PowerShell on Windows x64.'
}
$key = 'HKCU:\Software\ProcLayer\Lab'
$name = 'EnableProcessAlpha1'
function Get-LabGate {
    try {
        $k = Get-Item -LiteralPath $key -ErrorAction Stop
        if ($k.GetValueKind($name) -ne [Microsoft.Win32.RegistryValueKind]::DWord) { return $false }
        return $k.GetValue($name) -eq 1
    } catch { return $false }
}
function Get-Discovery {
    & (Join-Path $PSScriptRoot 'Get-TaskManagerProfile.ps1') | ConvertFrom-Json
}
function Assert-Profile($p) {
    if ($null -eq $p -or $p.schema -ne 1 -or $p.release -cne '0.2.0-alpha.1' -or
        $p.architecture -cne 'x64' -or $p.evidence -cne 'experimental' -or
        $p.os_build -isnot [string] -or $p.os_build -notmatch '^\d{5}$' -or
        [int]$p.os_build -lt 22000 -or
        $p.exactVersion -isnot [string] -or $p.exactVersion -notmatch '^\d{1,5}(\.\d{1,5}){3}$' -or
        $p.exactClass -isnot [string] -or [string]::IsNullOrWhiteSpace($p.exactClass) -or
        $p.exactClass.Length -ge 256 -or $p.exactClass -match '[\x00-\x1f]') {
        throw 'Invalid experimental Process Alpha 1 profile.'
    }
}
function Read-Profile {
    if (-not $ProfilePath) { throw '-ProfilePath is required.' }
    $f = Get-Item -LiteralPath $ProfilePath
    if ($f.PSIsContainer -or $f.Length -gt 16384) { throw 'Profile must be a JSON file <=16 KiB.' }
    $p = Get-Content -LiteralPath $f.FullName -Raw | ConvertFrom-Json
    Assert-Profile $p
    $p
}
function Assert-LiveMatch($p) {
    $d = Get-Discovery
    $matches = @($d.taskmgr | Where-Object { $_.exactVersion -ceq $p.exactVersion -and $_.exactClass -ceq $p.exactClass })
    if ([string]$d.os_build -cne $p.os_build -or $matches.Count -ne 1) {
        throw 'Profile does not uniquely match a visible Task Manager. Open Task Manager and rediscover; keep safe mode.'
    }
}
switch ($Action) {
    'Status' {
        [pscustomobject]@{ release = '0.2.0-alpha.1'; local_opt_in = (Get-LabGate); native_verified = $false
            note = 'Registry switch only; not proof that Windhawk is enabled or a hook is active.' } | ConvertTo-Json
    }
    'Discover' {
        $d = Get-Discovery
        $rows = @($d.taskmgr | Where-Object { $_.exactVersion -and $_.exactClass })
        if ($rows.Count -ne 1) { throw 'Open exactly one accessible Task Manager window first.' }
        $p = [pscustomobject]@{ schema = 1; release = '0.2.0-alpha.1'; architecture = 'x64'; evidence = 'experimental'
            os_build = [string]$d.os_build; exactVersion = $rows[0].exactVersion; exactClass = $rows[0].exactClass }
        Assert-Profile $p
        $p | ConvertTo-Json
    }
    'Validate' {
        $p = Read-Profile
        Assert-LiveMatch $p
        [pscustomobject]@{ valid = $true; live_match = $true; certified = $false; profile = $p } | ConvertTo-Json -Depth 4
    }
    'EnableLab' {
        $p = Read-Profile
        Assert-LiveMatch $p
        if ($PSCmdlet.ShouldProcess($key, 'Enable experimental Process Alpha 1 local opt-in')) {
            New-Item -Path $key -Force | Out-Null
            New-ItemProperty -LiteralPath $key -Name $name -PropertyType DWord -Value 1 -Force | Out-Null
            Write-Host 'Local opt-in set. Copy exactVersion and exactClass into Windhawk, enableMenu=true, restart Task Manager.'
            Write-Host 'No build is certified. Use a VM for initial validation.'
        }
    }
    'SafeMode' {
        if ($PSCmdlet.ShouldProcess($key, 'Disable Process Alpha 1 local opt-in')) {
            New-Item -Path $key -Force | Out-Null
            New-ItemProperty -LiteralPath $key -Name $name -PropertyType DWord -Value 0 -Force | Out-Null
            Write-Host 'Safe mode requested. Dismiss any menu/dialog, disable the mod in Windhawk, close and reopen Task Manager.'
            Write-Host 'Worker observes revocation on a subsequent poll; this does not forcibly unload hooks.'
        }
    }
}
