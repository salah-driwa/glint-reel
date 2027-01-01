param([string]$Exe = 'D:\glint-apps-build\debug\reel.exe', [string]$AppArgs, [string]$Out, [int]$Seconds = 8)
# Starts one app, captures only its own window, reports memory, then closes it.
Add-Type -AssemblyName System.Drawing
# The window's visible edge (DWM extended frame bounds) leaves out the invisible resize border.
function Get-Visible($h, $rect) {
  $v = New-Object Win+RECT
  if ([Win]::DwmGetWindowAttribute($h, 9, [ref]$v, 16) -ne 0) { $v = $rect }
  # One more pixel in: the system draws a thin border line on the edge.
  @(($v.L - $rect.L + 1), ($v.T - $rect.T + 1), ($v.R - $v.L - 2), ($v.B - $v.T - 2))
}
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
}
'@
[void][Win]::SetProcessDPIAware()
Add-Type -AssemblyName System.Windows.Forms
# Park the pointer in a corner so it does not hover anything in the window.
[System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point(2, 2)
$env:GLINT_DATA = 'D:\glint-apps-build\test-data'
$start = @{ FilePath = $Exe; PassThru = $true }
if ($AppArgs) { $start.ArgumentList = $AppArgs }
$app = Start-Process @start
Start-Sleep -Seconds $Seconds
$app.Refresh()
if ($app.HasExited) { "exited early with code $($app.ExitCode)"; return }
$rect = New-Object Win+RECT
[void][Win]::GetWindowRect($app.MainWindowHandle, [ref]$rect)
$bitmap = New-Object System.Drawing.Bitmap(($rect.R - $rect.L), ($rect.B - $rect.T))
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$dc = $graphics.GetHdc()
$ok = [Win]::PrintWindow($app.MainWindowHandle, $dc, 2)
$graphics.ReleaseHdc($dc); $graphics.Dispose()
$c = Get-Visible $app.MainWindowHandle $rect
$crop = $bitmap.Clone((New-Object System.Drawing.Rectangle($c[0], $c[1], $c[2], $c[3])), $bitmap.PixelFormat)
$crop.Save($Out); $crop.Dispose(); $bitmap.Dispose()
"captured=$ok size=$($c[2])x$($c[3]) app_memory_MB=$([math]::Round($app.WorkingSet64 / 1MB))"
[void]$app.CloseMainWindow()
if (-not $app.WaitForExit(5000)) { Stop-Process -Id $app.Id -Confirm:$false; "had to stop it" }
