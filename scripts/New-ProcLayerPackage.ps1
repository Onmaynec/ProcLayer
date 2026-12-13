# SPDX-License-Identifier: GPL-3.0-only
[CmdletBinding()]
param([string]$OutputDirectory = (Join-Path $PSScriptRoot '..\out'))
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $repo 'target\release\proclayer.exe'
$metadata = cargo metadata --manifest-path (Join-Path $repo 'Cargo.toml') --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
$version = ($metadata.packages | Where-Object name -eq 'proclayer-cli').version
if ($version -notmatch '^\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?
    throw 'Build the current executable before packaging.'
}
$files = [ordered]@{
    'proclayer.exe' = 'target\release\proclayer.exe'
    'proclayer-integration-lab.wh.cpp' = 'native\windhawk\proclayer-integration-lab.wh.cpp'
    'Get-TaskManagerProfile.ps1' = 'scripts\Get-TaskManagerProfile.ps1'
    'Manage-ProcLayerLab.ps1' = 'scripts\Manage-ProcLayerLab.ps1'
    'Get-ProcLayerDoctor.ps1' = 'scripts\Get-ProcLayerDoctor.ps1'
    'README.md' = 'README.md'
    'compat-recovery.md' = 'docs\compat-recovery.md'
    'foundation-acceptance.md' = 'docs\foundation-acceptance.md'
    'native-ipc.md' = 'docs\native-ipc.md'
    'integration-lab.md' = 'docs\integration-lab.md'
    'LICENSE' = 'LICENSE'
}
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$zip = Join-Path $OutputDirectory "ProcLayer-$version-windows-x64.zip"
if (Test-Path -LiteralPath $zip) { throw 'Output archive already exists.' }
$stage = Join-Path $OutputDirectory ('stage-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
try {
    foreach ($name in $files.Keys) {
        Copy-Item -LiteralPath (Join-Path $repo $files[$name]) -Destination (Join-Path $stage $name)
    }
    $manifest = @(foreach ($name in $files.Keys) {
        $hash = (Get-FileHash -LiteralPath (Join-Path $stage $name) -Algorithm SHA256).Hash.ToLowerInvariant()
        [pscustomobject]@{ path = $name; sha256 = $hash }
    })
    [pscustomobject]@{ release = $version; files = $manifest } | ConvertTo-Json -Depth 4 |
        Set-Content -LiteralPath (Join-Path $stage 'manifest.json') -Encoding UTF8
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
    (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($zip) |
        Set-Content -LiteralPath ($zip + '.sha256') -Encoding ASCII
    Write-Output $zip
} finally {
    foreach ($name in @($files.Keys) + @('manifest.json')) {
        $path = Join-Path $stage $name
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path }
    }
    if (@(Get-ChildItem -LiteralPath $stage -Force).Count -eq 0) { [IO.Directory]::Delete($stage, $false) }
}
) { throw 'Invalid workspace version' }
if ((& $exe version) -cne "ProcLayer $version" -or $LASTEXITCODE -ne 0) {
    throw 'Build the RC1 executable before packaging.'
}
$files = [ordered]@{
    'proclayer.exe' = 'target\release\proclayer.exe'
    'proclayer-integration-lab.wh.cpp' = 'native\windhawk\proclayer-integration-lab.wh.cpp'
    'Get-TaskManagerProfile.ps1' = 'scripts\Get-TaskManagerProfile.ps1'
    'Manage-ProcLayerLab.ps1' = 'scripts\Manage-ProcLayerLab.ps1'
    'Get-ProcLayerDoctor.ps1' = 'scripts\Get-ProcLayerDoctor.ps1'
    'README.md' = 'README.md'
    'compat-recovery.md' = 'docs\compat-recovery.md'
    'foundation-acceptance.md' = 'docs\foundation-acceptance.md'
    'native-ipc.md' = 'docs\native-ipc.md'
    'integration-lab.md' = 'docs\integration-lab.md'
    'LICENSE' = 'LICENSE'
}
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$zip = Join-Path $OutputDirectory 'ProcLayer-0.1.0-rc.1-windows-x64.zip'
if (Test-Path -LiteralPath $zip) { throw 'Output archive already exists.' }
$stage = Join-Path $OutputDirectory ('stage-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
try {
    foreach ($name in $files.Keys) {
        Copy-Item -LiteralPath (Join-Path $repo $files[$name]) -Destination (Join-Path $stage $name)
    }
    $manifest = @(foreach ($name in $files.Keys) {
        $hash = (Get-FileHash -LiteralPath (Join-Path $stage $name) -Algorithm SHA256).Hash.ToLowerInvariant()
        [pscustomobject]@{ path = $name; sha256 = $hash }
    })
    [pscustomobject]@{ release = '0.1.0-rc.1'; files = $manifest } | ConvertTo-Json -Depth 4 |
        Set-Content -LiteralPath (Join-Path $stage 'manifest.json') -Encoding UTF8
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
    (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($zip) |
        Set-Content -LiteralPath ($zip + '.sha256') -Encoding ASCII
    Write-Output $zip
} finally {
    foreach ($name in @($files.Keys) + @('manifest.json')) {
        $path = Join-Path $stage $name
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path }
    }
    if (@(Get-ChildItem -LiteralPath $stage -Force).Count -eq 0) { [IO.Directory]::Delete($stage, $false) }
}
