# UI automation helper for testing: ui.ps1 -Actions "click:120,190;wait:800;key:^z;shot:path.png"
# coordinates are relative to the Kastrel window's top-left (physical pixels)
param([string]$Actions, [string]$ProcName = "Kastrel")
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class U { [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, int d, UIntPtr e);
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
public struct RECT { public int L, T, R, B; } }
"@
[U]::SetProcessDPIAware() | Out-Null
$p = Get-Process $ProcName | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $p) { Write-Error "no window"; exit 1 }
$h = $p.MainWindowHandle
if ([U]::GetForegroundWindow() -ne $h) { [U]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [U]::keybd_event(0x12,0,2,[UIntPtr]::Zero); [U]::SetForegroundWindow($h) | Out-Null }
Start-Sleep -Milliseconds 300
$r = New-Object U+RECT; [U]::GetWindowRect($h, [ref]$r) | Out-Null
foreach ($a in $Actions.Split(';')) {
  if (-not $a) { continue }
  $kv = $a.Split(':', 2); $cmd = $kv[0]; $arg = $kv[1]
  switch ($cmd) {
    'click' { $xy = $arg.Split(','); [U]::SetCursorPos($r.L + [int]$xy[0], $r.T + [int]$xy[1]); Start-Sleep -Milliseconds 60; [U]::mouse_event(2,0,0,0,[UIntPtr]::Zero); [U]::mouse_event(4,0,0,0,[UIntPtr]::Zero) }
    'dbl'   { $xy = $arg.Split(','); [U]::SetCursorPos($r.L + [int]$xy[0], $r.T + [int]$xy[1]); 1..2 | % { [U]::mouse_event(2,0,0,0,[UIntPtr]::Zero); [U]::mouse_event(4,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 50 } }
    'rclick' { $xy = $arg.Split(','); [U]::SetCursorPos($r.L + [int]$xy[0], $r.T + [int]$xy[1]); Start-Sleep -Milliseconds 60; [U]::mouse_event(8,0,0,0,[UIntPtr]::Zero); [U]::mouse_event(16,0,0,0,[UIntPtr]::Zero) }
    'move'  { $xy = $arg.Split(','); [U]::SetCursorPos($r.L + [int]$xy[0], $r.T + [int]$xy[1]) }
    'drag'  { $xy = $arg.Split(','); [U]::SetCursorPos($r.L + [int]$xy[0], $r.T + [int]$xy[1]); [U]::mouse_event(2,0,0,0,[UIntPtr]::Zero); for ($i=1; $i -le 10; $i++) { [U]::SetCursorPos($r.L + [int]$xy[0] + ([int]$xy[2]-[int]$xy[0])*$i/10, $r.T + [int]$xy[1] + ([int]$xy[3]-[int]$xy[1])*$i/10); Start-Sleep -Milliseconds 40 }; [U]::mouse_event(4,0,0,0,[UIntPtr]::Zero) }
    'scroll' { $xy = $arg.Split(','); [U]::SetCursorPos($r.L + [int]$xy[0], $r.T + [int]$xy[1]); [U]::mouse_event(0x800,0,0,[int]$xy[2],[UIntPtr]::Zero) }
    'key'   { [System.Windows.Forms.SendKeys]::SendWait($arg) }
    'wait'  { Start-Sleep -Milliseconds ([int]$arg) }
    'shot'  { [U]::GetWindowRect($h, [ref]$r) | Out-Null; $w=$r.R-$r.L; $hh=$r.B-$r.T; $bmp = New-Object System.Drawing.Bitmap $w, $hh; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.L,$r.T,0,0,$bmp.Size); $bmp.Save($arg); "shot $arg" }
  }
  Start-Sleep -Milliseconds 120
}
