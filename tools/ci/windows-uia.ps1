# タスク帳を非アクティブで開き、UIA で見える部品と操作の往復を確かめる。
# NVDA の読み上げ音声は確かめない。前面へのキーやマウスの入力は送らない。
param(
    [string]$Exe = "$PSScriptRoot\..\..\target\debug\taskbook-kargui.exe",
    [string]$OutDir = "$PSScriptRoot\..\..\logs\windows-uia"
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$binary = (Resolve-Path -LiteralPath $Exe).Path
$dir = (New-Item -ItemType Directory -Force -Path (Join-Path $OutDir ([guid]::NewGuid().ToString('N')))).FullName
$log = Join-Path $dir 'taskbook.log'
$p = Start-Process -FilePath $binary -ArgumentList "--items 3 --no-focus --log `"$log`"" -PassThru
Write-Output "UIA evidence: $dir"

function Wait-For($description, [scriptblock]$probe) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    do {
        $p.Refresh()
        if ($p.HasExited) { throw "Taskbook exited ($($p.ExitCode)) before $description. See $log" }
        $value = & $probe
        if ($value) { return $value }
        Start-Sleep -Milliseconds 100
    } while ($sw.Elapsed.TotalSeconds -lt 12)
    throw "Timed out waiting for $description. See $log"
}

function Find-Named($root, [string]$name) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $name)
    $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
}

function Count-DeleteButtons($root) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::Button)
    $nodes = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
    @($nodes | Where-Object { $_.Current.Name.StartsWith('削除: ', [StringComparison]::Ordinal) }).Count
}

try {
    $hwnd = Wait-For 'initial window and render' {
        if ($p.MainWindowHandle -ne [IntPtr]::Zero -and
            (Test-Path -LiteralPath $log) -and
            (Select-String -LiteralPath $log -Pattern ' event=ready ' -SimpleMatch -Quiet)) {
            $p.MainWindowHandle
        }
    }
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $edit = Wait-For 'the accessible task input' { Find-Named $root '新しいタスクを入力して Enter' }
    if ($edit.Current.ControlType -ne [System.Windows.Automation.ControlType]::Edit -or
        -not $edit.Current.IsKeyboardFocusable -or $edit.Current.BoundingRectangle.IsEmpty) {
        throw 'The named task input is not exposed as a focusable, visible UIA Edit.'
    }
    $clear = Wait-For 'the accessible clear button' { Find-Named $root 'すべて消す' }
    if ($clear.Current.ControlType -ne [System.Windows.Automation.ControlType]::Button -or (Count-DeleteButtons $root) -ne 3) {
        throw 'The clear action or the three named row buttons are missing from UIA.'
    }
    $invoke = $clear.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $invoke.Invoke()
    $null = Wait-For 'the Invoke effect in the app and in UIA' {
        (Select-String -LiteralPath $log -Pattern ' event=clear args="" result="removed=3"' -SimpleMatch -Quiet) -and
        ((Count-DeleteButtons $root) -eq 0)
    }
    Write-Output 'PASS Windows UIA: named focusable edit, Invoke, three rows removed from the app and accessibility tree.'
} finally {
    if (-not $p.HasExited -and (-not $p.CloseMainWindow() -or -not $p.WaitForExit(2500))) {
        if (-not $p.HasExited) { $p.Kill(); $null = $p.WaitForExit(2500) }
    }
    $p.Dispose()
}
