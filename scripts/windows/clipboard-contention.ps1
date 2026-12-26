# Finds out whether a running rclinc keeps other programs on Windows from copying.
#
#   .\clipboard-contention.ps1 C:\old\rclinc.exe, C:\new\rclinc.exe
#
# Copies like PowerShell and .NET do, without rclinc and then with each of the given
# programs, and prints one line for each. Without rclinc nothing should fail, and with it
# neither. A marked text has to count exactly once and must not get into the history.
#
# This REPLACES WHAT IS IN THE CLIPBOARD. Close other clipboard programs first, also a
# running rclinc. The daemons it starts use temporary data directories and no network, and it
# only stops those.
param(
    [Parameter(Mandatory)][string[]]$Program,
    [int]$Copies = 30
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
if (Get-Process rclinc, rclinc-background -ErrorAction SilentlyContinue) {
    throw 'rclinc is running already. Stop it first.'
}

$settings = @'
[notify]
enabled = false
[discovery]
mdns = false
dns = false
[relay]
mode = "disabled"
[network]
bind = "127.0.0.1:0"
'@

function Measure-Copies([string]$Name) {
    $failed = 0; $slowest = 0
    for ($i = 0; $i -lt $Copies; $i++) {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        try { Set-Clipboard "contention $i" } catch { $failed++ }
        $slowest = [Math]::Max($slowest, $watch.ElapsedMilliseconds)
        Start-Sleep -Milliseconds 150
    }
    $dotnet = 0
    for ($i = 0; $i -lt $Copies; $i++) {
        try { [Windows.Forms.Clipboard]::SetDataObject("dotnet $i", $true) } catch { $dotnet++ }
        Start-Sleep -Milliseconds 150
    }
    "$Name"
    "  Set-Clipboard  failed $failed of $Copies, slowest $slowest ms"
    "  .NET           failed $dotnet of $Copies"
}

function Test-Program([string]$Path) {
    $data = Join-Path ([IO.Path]::GetTempPath()) "rclinc-contention-$([Guid]::NewGuid())"
    New-Item -ItemType Directory $data | Out-Null
    $daemon = $null
    try {
        [IO.File]::WriteAllText("$data\config.toml", $settings)
        & $Path --data-dir $data init --name contention | Out-Null
        $daemon = Start-Process $Path "--data-dir `"$data`" daemon" -WindowStyle Hidden -PassThru `
            -RedirectStandardError "$data\daemon.log"
        $status = { & $Path --data-dir $data status --json | ConvertFrom-Json }
        $until = (Get-Date).AddSeconds(20)
        while (-not (& $status).daemon_running) {
            if ((Get-Date) -gt $until) { throw "the daemon of $Path does not start" }
            Start-Sleep -Milliseconds 100
        }
        Measure-Copies $Path

        $before = (& $status).dropped_sensitive
        $marked = New-Object Windows.Forms.DataObject
        $marked.SetText('contention: marked')
        $zero = New-Object IO.MemoryStream (, [byte[]](0, 0, 0, 0))
        $marked.SetData('ExcludeClipboardContentFromMonitorProcessing', $zero)
        try { [Windows.Forms.Clipboard]::SetDataObject($marked, $true) } catch { '  copying the marked text failed' }
        Start-Sleep 1
        $history = & $Path --data-dir $data history --show | Out-String
        "  marked text    counted $((& $status).dropped_sensitive - $before) times, " +
            "in the history: $($history.Contains('contention: marked'))"
    } finally {
        if ($daemon) { Stop-Process $daemon -Force; $daemon.WaitForExit() }
        Remove-Item -Recurse -Force $data
    }
}

Measure-Copies 'without rclinc'
foreach ($path in $Program) { Test-Program (Resolve-Path $path).Path }
