# SPDX-License-Identifier: GPL-3.0-only
[CmdletBinding(SupportsShouldProcess)]
param([ValidateSet('Install','Uninstall','Status')][string]$Action = 'Status')
$ErrorActionPreference = 'Stop'
$root = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'ProcLayer-0.2.0-alpha.1'
$marker = Join-Path $root 'proclayer-package.txt'
$repo = Split-Path $PSScriptRoot -Parent
$files = [ordered]@{
    'proclayer.exe' = 'target\release\proclayer.exe'
    'proclayer-integration-lab.wh.cpp' = 'native\windhawk\proclayer-integration-lab.wh.cpp'
    'Get-TaskManagerProfile.ps1' = 'scripts\Get-TaskManagerProfile.ps1'
    'Manage-ProcLayerLab.ps1' = 'scripts\Manage-ProcLayerLab.ps1'
    'Get-ProcLayerDoctor.ps1' = 'scripts\Get-ProcLayerDoctor.ps1'
    'compat-recovery.md' = 'docs\compat-recovery.md'
    'foundation-acceptance.md' = 'docs\foundation-acceptance.md'
    'LICENSE' = 'LICENSE'
}
function Assert-Ordinary($path) {
    $item = Get-Item -LiteralPath $path -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Refusing reparse point: $path" }
}
function Assert-Owned {
    Assert-Ordinary $root
    Assert-Ordinary $marker
    if ((Get-Content -LiteralPath $marker -Raw).Trim() -cne 'ProcLayer portable Process Alpha 1') {
        throw 'Not a recognized ProcLayer Process Alpha 1 package.'
    }
}
switch ($Action) {
    'Status' {
        [pscustomobject]@{ path = $root; exists = (Test-Path -LiteralPath $root); windhawk_managed = $false } | ConvertTo-Json
    }
    'Install' {
        if (Test-Path -LiteralPath $root) { throw 'Destination exists; uninstall recognized package or use repository directly.' }
        foreach ($rel in $files.Values) {
            $src = Join-Path $repo $rel
            if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { throw "Missing source: $rel (build release first)" }
        }
        if ($PSCmdlet.ShouldProcess($root, 'Install per-user portable files (no automatic Windhawk setup)')) {
            & (Join-Path $PSScriptRoot 'Manage-ProcLayerLab.ps1') -Action SafeMode -Confirm:$false
            $stage = $root + '.staging-' + [Guid]::NewGuid().ToString('N')
            New-Item -ItemType Directory -Path $stage | Out-Null
            try {
                foreach ($name in $files.Keys) {
                    Copy-Item -LiteralPath (Join-Path $repo $files[$name]) -Destination (Join-Path $stage $name)
                }
                Set-Content -LiteralPath (Join-Path $stage 'proclayer-package.txt') -Value 'ProcLayer portable Process Alpha 1' -Encoding ASCII
                [IO.Directory]::Move($stage, $root)
            } finally {
                if (Test-Path -LiteralPath $stage) {
                    # Only remove files this invocation owns; never recurse into user data.
                    foreach ($name in @($files.Keys) + @('proclayer-package.txt')) {
                        $path = Join-Path $stage $name
                        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path }
                    }
                    if (@(Get-ChildItem -LiteralPath $stage -Force).Count -eq 0) { [IO.Directory]::Delete($stage, $false) }
                }
            }
            Write-Host "Installed portable files: $root"
            Write-Host 'Windhawk mod installation is manual. No service, PATH or startup changes.'
        }
    }
    'Uninstall' {
        if (-not (Test-Path -LiteralPath $root)) { return }
        Assert-Owned
        foreach ($name in $files.Keys) {
            $path = Join-Path $root $name
            if (Test-Path -LiteralPath $path) {
                Assert-Ordinary $path
                if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Unexpected directory: $path" }
            }
        }
        if ($PSCmdlet.ShouldProcess($root, 'Remove known portable files only; leave unrelated files')) {
            & (Join-Path $PSScriptRoot 'Manage-ProcLayerLab.ps1') -Action SafeMode -Confirm:$false
            foreach ($name in $files.Keys) {
                $path = Join-Path $root $name
                if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
            }
            Remove-Item -LiteralPath $marker
            if (@(Get-ChildItem -LiteralPath $root -Force).Count -eq 0) { [IO.Directory]::Delete($root, $false) }
            Write-Host 'Portable package removed. Disable/remove the local mod separately in Windhawk.'
        }
    }
}
