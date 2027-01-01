param([string]$AppArgs = '--tour --slow', [string]$Frames, [int]$Seconds = 34, [string]$Exe = 'D:\glint-apps-build\debug\reel.exe')
# Records only the app's own window: grabs frames as fast as it can, with the time of each, into
# $Frames (a folder) and writes times.txt for ffmpeg. Sample data; the folder is throwaway.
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
New-Item -ItemType Directory -Force $Frames | Out-Null
Remove-Item "$Frames\*" -Force
$app = Start-Process -FilePath $Exe -ArgumentList $AppArgs -PassThru
$clock = [Diagnostics.Stopwatch]::StartNew()
$times = New-Object System.Collections.Generic.List[double]
$codec = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
$q = New-Object Drawing.Imaging.EncoderParameters(1)
$q.Param[0] = New-Object Drawing.Imaging.EncoderParameter([Drawing.Imaging.Encoder]::Quality, [long]95)
$n = 0
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
  $app.Refresh()
  if ($app.HasExited) { break }
  if ($app.MainWindowHandle -eq 0) { Start-Sleep -Milliseconds 50; continue }
  $rect = New-Object Win+RECT
  [void][Win]::GetWindowRect($app.MainWindowHandle, [ref]$rect)
  $bmp = New-Object Drawing.Bitmap(($rect.R - $rect.L), ($rect.B - $rect.T))
  $g = [Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
  [void][Win]::PrintWindow($app.MainWindowHandle, $dc, 2)
  $g.ReleaseHdc($dc); $g.Dispose()
  $times.Add($clock.Elapsed.TotalSeconds)
  $c = Get-Visible $app.MainWindowHandle $rect
  $crop = $bmp.Clone((New-Object Drawing.Rectangle($c[0], $c[1], $c[2], $c[3])), $bmp.PixelFormat)
  $crop.Save(("{0}\f{1:D5}.jpg" -f $Frames, $n), $codec, $q); $crop.Dispose(); $bmp.Dispose(); $n++
}
if (-not $app.HasExited) { [void]$app.CloseMainWindow(); if (-not $app.WaitForExit(4000)) { Stop-Process -Id $app.Id -Confirm:$false } }
$lines = for ($i = 0; $i -lt $times.Count; $i++) {
  $d = if ($i + 1 -lt $times.Count) { $times[$i + 1] - $times[$i] } else { 0.1 }
  "file 'f{0:D5}.jpg'`nduration {1:N4}" -f $i, $d
}
$lines | Set-Content -Encoding ascii "$Frames\times.txt"
"frames=$n seconds=$([math]::Round($clock.Elapsed.TotalSeconds,1)) fps=$([math]::Round($n / $clock.Elapsed.TotalSeconds,1))"
