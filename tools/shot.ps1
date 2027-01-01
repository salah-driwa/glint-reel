param([string]$Exe = 'D:\glint-apps-build\debug\reel.exe', [string]$AppArgs, [string]$Out, [int]$Seconds = 8)
# Starts one app, captures only its own window, reports memory, then closes it.
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
}
'@
[void][Win]::SetProcessDPIAware()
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
$bitmap.Save($Out); $bitmap.Dispose()
"captured=$ok size=$($rect.R - $rect.L)x$($rect.B - $rect.T) app_memory_MB=$([math]::Round($app.WorkingSet64 / 1MB))"
[void]$app.CloseMainWindow()
if (-not $app.WaitForExit(5000)) { Stop-Process -Id $app.Id -Confirm:$false; "had to stop it" }
