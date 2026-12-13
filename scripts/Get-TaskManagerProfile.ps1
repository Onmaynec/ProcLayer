# SPDX-License-Identifier: GPL-3.0-only
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
if (-not ('ProcLayer.WindowProbe' -as [type])) {
    Add-Type -Namespace ProcLayer -Name WindowProbe -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet=System.Runtime.InteropServices.CharSet.Unicode)]
public static extern int GetClassName(System.IntPtr hwnd, System.Text.StringBuilder name, int count);
'@
}
$os = Get-CimInstance Win32_OperatingSystem
$rows = @(Get-Process -Name Taskmgr -ErrorAction SilentlyContinue | ForEach-Object {
    $p = $_
    $class = $null
    $version = $null
    if ($p.MainWindowHandle -ne [IntPtr]::Zero) {
        $buf = New-Object System.Text.StringBuilder 256
        if ([ProcLayer.WindowProbe]::GetClassName($p.MainWindowHandle, $buf, $buf.Capacity) -gt 0) { $class = $buf.ToString() }
    }
    try {
        $v = $p.MainModule.FileVersionInfo
        $version = '{0}.{1}.{2}.{3}' -f $v.FileMajorPart,$v.FileMinorPart,$v.FileBuildPart,$v.FilePrivatePart
    } catch { }
    [pscustomobject]@{ pid = $p.Id; exactVersion = $version; exactClass = $class }
})
[pscustomobject]@{
    os_build = $os.BuildNumber
    os_architecture = $os.OSArchitecture
    taskmgr = $rows
    compatible = $null
    note = 'Discovery only. Open Task Manager first; use Windhawk probe logs if fields are null. Never implies verified compatibility.'
} | ConvertTo-Json -Depth 4
