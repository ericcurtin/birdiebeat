# SPDX-License-Identifier: Apache-2.0
# Keeps the window of one process above all others and fails if something still covers it.
param([int]$Id)
$ErrorActionPreference = 'Stop'
$user = Add-Type -Name User -Namespace Demo -PassThru -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(long point);
[DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr window, uint kind);
'@
$app = Get-Process -Id $Id
for ($i = 0; $i -lt 150 -and $app.MainWindowHandle -eq 0; $i++) {
    Start-Sleep -Milliseconds 100
    $app.Refresh()
}
$window = $app.MainWindowHandle
# Topmost, with the same place and size.
if (-not $user::SetWindowPos($window, [IntPtr](-1), 0, 0, 0, 0, 3)) { throw 'the app has no window' }
Start-Sleep -Milliseconds 500
Add-Type -AssemblyName System.Windows.Forms
$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
foreach ($column in 1..5) {
    foreach ($row in 1..5) {
        $x = [long]($area.X + $column * $area.Width / 6)
        $y = [long]($area.Y + $row * $area.Height / 6)
        $found = $user::GetAncestor($user::WindowFromPoint($x -bor ($y -shl 32)), 2)
        if ($found -ne $window) { throw "another window covers the app at $x,$y" }
    }
}
