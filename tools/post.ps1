# Test helper: post.ps1 -Actions "click:500,350;wait:800;wheel:900,700,-600" sends mouse input to the Kastrel
# window as window messages (window-relative physical pixels) without moving the cursor or taking focus.
param([string]$Actions, [string]$ProcName = "Kastrel")
Add-Type @"
using System; using System.Runtime.InteropServices;
public class PM { [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
[DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
public struct RECT { public int L, T, R, B; } public struct POINT { public int X, Y; } }
"@
[PM]::SetProcessDPIAware() | Out-Null
$p = Get-Process $ProcName | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $p) { Write-Error "no window"; exit 1 }
$h = $p.MainWindowHandle
$r = New-Object PM+RECT; [PM]::GetWindowRect($h, [ref]$r) | Out-Null
function New-LParam($x, $y) { [IntPtr](($y -shl 16) -bor ($x -band 0xffff)) }
foreach ($a in $Actions.Split(';')) {
  if (-not $a) { continue }
  $kv = $a.Split(':', 2); $v = $kv[1].Split(',')
  switch ($kv[0]) {
    'click' { $pt = New-Object PM+POINT; $pt.X = $r.L + [int]$v[0]; $pt.Y = $r.T + [int]$v[1]; [PM]::ScreenToClient($h, [ref]$pt) | Out-Null
              $l = New-LParam $pt.X $pt.Y; [PM]::PostMessage($h, 0x200, [IntPtr]0, $l) | Out-Null; Start-Sleep -Milliseconds 60
              [PM]::PostMessage($h, 0x201, [IntPtr]1, $l) | Out-Null; Start-Sleep -Milliseconds 60; [PM]::PostMessage($h, 0x202, [IntPtr]0, $l) | Out-Null }
    'wheel' { $sx = $r.L + [int]$v[0]; $sy = $r.T + [int]$v[1]; $pt = New-Object PM+POINT; $pt.X = $sx; $pt.Y = $sy; [PM]::ScreenToClient($h, [ref]$pt) | Out-Null
              [PM]::PostMessage($h, 0x200, [IntPtr]0, (New-LParam $pt.X $pt.Y)) | Out-Null; Start-Sleep -Milliseconds 60
              $w = [IntPtr]([int64]([int]$v[2]) -shl 16); [PM]::PostMessage($h, 0x20A, $w, (New-LParam $sx $sy)) | Out-Null }
    'wait'  { Start-Sleep -Milliseconds ([int]$v[0]) }
  }
  Start-Sleep -Milliseconds 120
}
