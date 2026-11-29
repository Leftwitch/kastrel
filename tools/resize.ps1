# Test helper: resize.ps1 -W 1100 -H 800 [-X 100 -Y 50] sets the Kastrel window's outer size (physical pixels).
param([int]$W, [int]$H, [int]$X = -1, [int]$Y = -1, [string]$ProcName = "Kastrel")
Add-Type @"
using System; using System.Runtime.InteropServices;
public class RZ { [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
[DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
public struct RECT { public int L, T, R, B; } }
"@
[RZ]::SetProcessDPIAware() | Out-Null
$p = Get-Process $ProcName | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $p) { Write-Error "no window"; exit 1 }
$h = $p.MainWindowHandle
[RZ]::ShowWindow($h, 9) | Out-Null  # SW_RESTORE
$r = New-Object RZ+RECT; [RZ]::GetWindowRect($h, [ref]$r) | Out-Null
if ($X -lt 0) { $X = $r.L }; if ($Y -lt 0) { $Y = $r.T }
[RZ]::MoveWindow($h, $X, $Y, $W, $H, $true) | Out-Null
