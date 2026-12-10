# 使い方: powershell -NoProfile -ExecutionPolicy Bypass -File tools/design-compare.ps1 -Exe <design_compare.exe> -OutDir <出力先> [-Pairs 5]
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$OutDir,
    [ValidateRange(1, 2147483647)][int]$Pairs = 5
)

$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) { throw 'This runner requires Windows.' }
function Get-BinaryHash([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    try {
        $sha = [Security.Cryptography.SHA256]::Create()
        try { [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '') }
        finally { $sha.Dispose() }
    } finally { $stream.Dispose() }
}

$exeFile = Get-Item -LiteralPath $Exe
if ($exeFile -isnot [IO.FileInfo] -or $exeFile.Extension -ne '.exe') { throw '-Exe must be a Windows executable file.' }
$exePath = $exeFile.FullName
$exeHash = Get-BinaryHash $exePath
$outPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutDir)
[void][IO.Directory]::CreateDirectory($outPath)
$artifacts = @('before.png', 'after.png', 'metrics.json')
foreach ($name in $artifacts) {
    if (Test-Path -LiteralPath (Join-Path $outPath $name)) {
        throw "Output already exists: $name. Use a fresh -OutDir."
    }
}

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.dll,System.Drawing.dll -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Threading.Tasks;

public static class KarguiDesignWindow {
    [StructLayout(LayoutKind.Sequential)]
    private struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    private struct Point { public int X, Y; }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")]
    private static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool ClientToScreen(IntPtr hwnd, ref Point point);
    [DllImport("user32.dll")]
    private static extern bool PrintWindow(IntPtr hwnd, IntPtr dc, uint flags);

    public sealed class Geometry {
        public uint Dpi;
        public int Width, Height, ClientWidth, ClientHeight, ClientX, ClientY;
    }

    private static void CheckWindow(IntPtr hwnd, int pid) {
        uint owner;
        if (GetWindowThreadProcessId(hwnd, out owner) == 0 || owner != (uint)pid ||
            !IsWindowVisible(hwnd) || IsIconic(hwnd)) {
            throw new InvalidOperationException("No visible, non-minimized window owned by the launched process.");
        }
    }

    public static Geometry Inspect(IntPtr hwnd, int pid) {
        CheckWindow(hwnd, pid);
        // 外枠の座標をクライアントと同じ物理ピクセルで取る。
        IntPtr old = SetThreadDpiAwarenessContext(new IntPtr(-4));
        if (old == IntPtr.Zero) throw new Win32Exception();
        try {
            Rect outer, client;
            Point origin = new Point();
            uint dpi = GetDpiForWindow(hwnd);
            if (dpi == 0 || !GetWindowRect(hwnd, out outer) || !GetClientRect(hwnd, out client) ||
                !ClientToScreen(hwnd, ref origin)) throw new Win32Exception();
            var size = new Geometry {
                Dpi = dpi, Width = outer.Right - outer.Left, Height = outer.Bottom - outer.Top,
                ClientWidth = client.Right, ClientHeight = client.Bottom,
                ClientX = origin.X - outer.Left, ClientY = origin.Y - outer.Top
            };
            if (size.ClientWidth <= 0 || size.ClientHeight <= 0 || size.ClientX < 0 || size.ClientY < 0 ||
                size.ClientX + size.ClientWidth > size.Width || size.ClientY + size.ClientHeight > size.Height) {
                throw new InvalidOperationException("Invalid native window dimensions.");
            }
            return size;
        } finally {
            SetThreadDpiAwarenessContext(old);
        }
    }

    public static void Save(IntPtr hwnd, int pid, Geometry size, string path, int timeoutMs) {
        // PrintWindow は同期なので、固まった窓を待ち続けないよう別スレッドで撮る。
        Task<Bitmap> capture = Task.Factory.StartNew(() => {
            CheckWindow(hwnd, pid);
            var bitmap = new Bitmap(size.Width, size.Height, PixelFormat.Format24bppRgb);
            try {
                using (Graphics graphics = Graphics.FromImage(bitmap)) {
                    IntPtr dc = graphics.GetHdc();
                    try {
                        IntPtr old = SetThreadDpiAwarenessContext(new IntPtr(-4));
                        if (old == IntPtr.Zero) throw new Win32Exception();
                        try {
                            // PW_RENDERFULLCONTENT: デスクトップではなく指定した窓だけを撮る。
                            if (!PrintWindow(hwnd, dc, 2)) throw new InvalidOperationException("PrintWindow(2) failed.");
                        } finally {
                            SetThreadDpiAwarenessContext(old);
                        }
                    } finally {
                        graphics.ReleaseHdc(dc);
                    }
                }
                CheckWindow(hwnd, pid);
                // 枠だけが撮れて中身が単色の画像を成功として残さない。
                int x0 = size.ClientX + size.ClientWidth / 20;
                int y0 = size.ClientY + size.ClientHeight / 20;
                int x1 = size.ClientX + size.ClientWidth - size.ClientWidth / 20;
                int y1 = size.ClientY + size.ClientHeight - size.ClientHeight / 20;
                int first = bitmap.GetPixel(x0, y0).ToArgb();
                int step = Math.Max(1, Math.Min(size.ClientWidth, size.ClientHeight) / 120);
                for (int y = y0; y < y1; y += step)
                    for (int x = x0; x < x1; x += step)
                        if (bitmap.GetPixel(x, y).ToArgb() != first) return bitmap;
                throw new InvalidOperationException("PrintWindow(2) returned a blank client area.");
            } catch {
                bitmap.Dispose();
                throw;
            }
        });
        if (!capture.Wait(timeoutMs)) {
            capture.ContinueWith(task => {
                if (task.Status == TaskStatus.RanToCompletion) task.Result.Dispose();
                else GC.KeepAlive(task.Exception);
            });
            throw new TimeoutException("PrintWindow(2) timed out.");
        }
        using (Bitmap bitmap = capture.Result) bitmap.Save(path, ImageFormat.Png);
    }
}
'@

$position = '32,32'
$readyTimeoutMs = 15000
$pollMs = 20
$settleMs = 750
$captureTimeoutMs = 5000
$exitTimeoutMs = 5000
$stage = Join-Path $outPath ('.design-compare-' + [Guid]::NewGuid().ToString('N'))

function Wait-Ready([Diagnostics.Process]$Process, [string]$Path) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $readyTimeoutMs) {
        if ($Process.HasExited) { throw "Process exited before readiness (code $($Process.ExitCode))." }
        if ([IO.File]::Exists($Path)) {
            try { $text = [IO.File]::ReadAllText($Path) }
            catch [IO.IOException] { $text = '' }  # 作成直後の書き込み中は次の確認を待つ。
            $match = [regex]::Match($text, '\A([0-9]+)\r?\n\z')
            if ($match.Success) {
                $micros = 0L
                if ([long]::TryParse($match.Groups[1].Value, [ref]$micros)) { return $micros }
                throw 'Ready time does not fit in an Int64.'
            }
        }
        Start-Sleep -Milliseconds $pollMs
    }
    throw "No valid first-present marker within ${readyTimeoutMs} ms."
}

function Invoke-Design([string]$Design, [string]$Marker, [string]$Image = '') {
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = $exePath
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.Arguments = "--design $Design --position $position --ready `"$Marker`""
    $child = [Diagnostics.Process]::Start($info)
    try {
        # PID が再利用されても、計測と終了処理は起動したプロセスだけに対して行う。
        $null = $child.Handle
        $firstPresent = Wait-Ready $child $Marker
        if ($child.WaitForExit($settleMs)) { throw "Process exited during settling (code $($child.ExitCode))." }
        $child.Refresh()
        $privateBytes = if (!$Image) { $child.PrivateMemorySize64 }
        $hwnd = $child.MainWindowHandle
        $size = [KarguiDesignWindow]::Inspect($hwnd, $child.Id)
        $result = [ordered]@{
            dpi = $size.Dpi
            window_width_px = $size.Width
            window_height_px = $size.Height
            client_width_px = $size.ClientWidth
            client_height_px = $size.ClientHeight
        }
        if ($Image) { [KarguiDesignWindow]::Save($hwnd, $child.Id, $size, $Image, $captureTimeoutMs) }
        else {
            if ($privateBytes -le 0) { throw 'Process returned an invalid private-byte count.' }
            $result.first_present_us = $firstPresent
            $result.private_bytes = $privateBytes
        }
        if ($child.HasExited) { throw "Process exited during sampling or capture (code $($child.ExitCode))." }
        [pscustomobject]$result
    } catch {
        throw "${Design}: $_"
    } finally {
        try {
            if (!$child.HasExited) {
                try { $child.Kill() }
                catch [InvalidOperationException] { if (!$child.HasExited) { throw } }
                if (!$child.WaitForExit($exitTimeoutMs)) { throw "Could not stop the launched $Design process." }
            }
        } finally { $child.Dispose() }
    }
}

function Assert-Geometry($Expected, $Actual) {
    foreach ($field in @('dpi', 'window_width_px', 'window_height_px', 'client_width_px', 'client_height_px')) {
        if ($Actual.$field -ne $Expected.$field) {
            throw "Native geometry mismatch for ${field}: expected $($Expected.$field), got $($Actual.$field)."
        }
    }
}

function Get-Median($Values) {
    $sorted = @($Values | Sort-Object)
    $mid = $sorted.Count -shr 1
    if ($sorted.Count % 2) { return $sorted[$mid] }
    return ([double]$sorted[$mid - 1] + $sorted[$mid]) / 2
}

[void][IO.Directory]::CreateDirectory($stage)
try {
    $trials = New-Object 'System.Collections.Generic.List[object]'
    $geometry = $null
    for ($pair = 0; $pair -lt $Pairs; $pair++) {
        $order = if ($pair % 2 -eq 0) { 'before', 'after' } else { 'after', 'before' }
        for ($slot = 0; $slot -lt $order.Count; $slot++) {
            $design = $order[$slot]
            $trial = Invoke-Design $design (Join-Path $stage "$pair-$design.ready")
            if ($null -eq $geometry) { $geometry = $trial }
            Assert-Geometry $geometry $trial
            $trial | Add-Member -NotePropertyMembers @{ pair = $pair + 1; sequence_in_pair = $slot + 1; design = $design }
            $trials.Add($trial)
        }
    }
    $p50 = [ordered]@{}
    foreach ($design in @('before', 'after')) {
        $group = @($trials | Where-Object { $_.design -eq $design })
        $p50[$design] = [ordered]@{
            first_present_us = Get-Median $group.first_present_us
            private_bytes = Get-Median $group.private_bytes
        }
        # 写真用の起動は全計測の後。PrintWindow の負荷を計測へ混ぜない。
        $shot = Invoke-Design $design (Join-Path $stage "capture-$design.ready") (Join-Path $stage "$design.png")
        Assert-Geometry $geometry $shot
    }
    if ((Get-BinaryHash $exePath) -ne $exeHash) {
        throw 'The executable changed during the comparison.'
    }
    $report = [ordered]@{
        executable = $exePath
        executable_sha256 = $exeHash
        pairs = $Pairs
        position = $position
        ready_poll_ms = $pollMs
        settle_ms_after_observed_ready = $settleMs
        first_present_definition = 'Microseconds from main entry to the first App::presented callback (not a compositor timing measurement).'
        p50 = $p50
        trials = $trials.ToArray()
    }
    $json = ConvertTo-Json -InputObject $report -Depth 5
    [IO.File]::WriteAllText((Join-Path $stage 'metrics.json'), $json + [Environment]::NewLine)
    # JSON は最後に公開し、不完全な結果を成功として残さない。
    foreach ($name in $artifacts) { [IO.File]::Move((Join-Path $stage $name), (Join-Path $outPath $name)) }
    Write-Output (Join-Path $outPath 'metrics.json')
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
