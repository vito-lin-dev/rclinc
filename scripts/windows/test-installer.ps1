# Installs rclinc, tries it, installs it again over the running one, and removes it. For
# scripts/test-package-gui.sh.
param([string]$Setup, [string]$Version)
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:TEMP 'rclinc installed here'
$data = Join-Path $env:TEMP 'rclinc-test'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Wait-For([string]$What, [scriptblock]$Condition) {
    $end = (Get-Date).AddSeconds(60)
    while (-not (& $Condition)) {
        if ((Get-Date) -gt $end) { throw "$What takes too long" }
        Start-Sleep -Milliseconds 200
    }
}
# `Start-Process -Wait` would also wait for the background service that the installer starts.
function Run([string]$Program, [string]$Arguments) {
    $process = Start-Process $Program -ArgumentList $Arguments -PassThru
    # Without this, there is no exit code later.
    $null = $process.Handle
    if (-not $process.WaitForExit(120000)) { throw "$Program takes too long" }
    if ($process.ExitCode -ne 0) { throw "$Program ends with $($process.ExitCode)" }
}
function Install {
    # The last option is the directory, without quotation marks even if it has spaces.
    Run $Setup "/S /D=$folder"
    foreach ($name in 'rclinc.exe', 'rclinc-background.exe', 'rclinc-gui.exe') {
        if (-not (Test-Path (Join-Path $folder $name))) { throw "$name is missing" }
    }
}

Install
Get-ChildItem $folder | Format-Table Name, Length
$rclinc = Join-Path $folder 'rclinc.exe'
$says = & $rclinc --version | Select-Object -First 1
if ($says -ne "rclinc $Version") { throw "unexpected version: $says" }
if (-not (& $rclinc --version | Select-String '^commit [0-9a-f]{7}$')) { throw 'no commit' }

$gui = Join-Path $folder 'rclinc-gui.exe'
Run $gui "--self-test --data-dir `"$data`""
'the self-test is fine'

# From here on with the default data directory, which only exists on this machine for this.
# The service of the background runs from the folder that the next installation writes to.
$interface = 'io.github.vito-lin-dev.rclinc'
function Get-Entry([string]$Name) { (Get-ItemProperty $run).$Name }
function Assert-Running([string]$When) {
    $state = & $rclinc service status --json | ConvertFrom-Json
    if (-not ($state.installed -and $state.running)) { throw "the service does not run $When" }
}
function Uninstall([string]$Arguments) {
    Run (Join-Path $folder 'uninstall.exe') $Arguments
    # It may copy itself elsewhere and go on there, also after the programs are gone.
    Wait-For 'the uninstaller' { -not (Get-Process | Where-Object Path -Like '*\~nsu*') }
    Wait-For 'removing the programs' { -not (Test-Path $rclinc) }
}

# Nothing here may use the public servers.
$settings = New-Item -ItemType Directory -Force (Join-Path $env:LOCALAPPDATA 'rclinc\data')
$local = "[discovery]`ndns = false`n[relay]`nmode = `"disabled`"`n"
[IO.File]::WriteAllText((Join-Path $settings 'config.toml'), $local)

& $rclinc service install
if ($LASTEXITCODE -ne 0) { throw 'the service cannot be set up' }
Set-ItemProperty $run $interface "`"$gui`" --background"
$entry = Get-Entry rclinc
$open = Start-Process $gui -ArgumentList '--background' -PassThru
$lock = Join-Path $settings 'gui\lock'
Wait-For 'starting the interface' { $open.HasExited -or (Test-Path $lock) }
if ($open.HasExited) { throw "the interface ends with $($open.ExitCode)" }
Install
if (-not $open.HasExited) { throw 'the interface was not closed for the update' }
if ((Get-Entry rclinc) -ne $entry) { throw 'installing again has changed the service' }
Assert-Running 'after installing again'
'installing again keeps the service'

# This is what the installer does by default if the version is newer.
Uninstall "/S _?=$folder"
if (Get-Entry rclinc) { throw 'there is a service without a program' }
Remove-Item (Join-Path $folder 'uninstall.exe')
Install
if ((Get-Entry rclinc) -ne $entry) { throw 'the update has turned off the service' }
if (-not (Get-Entry $interface)) { throw 'the update has turned off the interface at login' }
Assert-Running 'after the update'
'an update keeps the service'

Uninstall '/S'
if (-not (Test-Path (Join-Path $settings 'identity.key'))) { throw 'the key is gone' }
if ((Get-Entry rclinc) -or (Get-Entry $interface)) { throw 'something still starts at login' }
if (Get-Process rclinc, rclinc-background -ErrorAction SilentlyContinue) {
    throw 'the daemon is still running'
}
Install
if (Get-Entry rclinc) { throw 'a new installation has set up a service' }
'the uninstaller removes the service for good'

# Somebody else's copy of the programs, with the service.
$other = New-Item -ItemType Directory (Join-Path $env:TEMP 'another rclinc')
Copy-Item (Join-Path $folder 'rclinc.exe'), (Join-Path $folder 'rclinc-background.exe') $other
$ours = $rclinc
$rclinc = Join-Path $other 'rclinc.exe'
& $rclinc service install
if ($LASTEXITCODE -ne 0) { throw 'the other service cannot be set up' }
$entry = Get-Entry rclinc
$process = (Get-Process rclinc).Id
Install
$rclinc = $ours
Uninstall '/S'
$rclinc = Join-Path $other 'rclinc.exe'
if ((Get-Entry rclinc) -ne $entry) { throw 'the service of another copy has been changed' }
if ((Get-Process rclinc).Id -ne $process) { throw 'the service of another copy was stopped' }
Assert-Running 'if it belongs to another copy'
& $rclinc service uninstall
'the service of another copy is left alone'

Install
$rclinc = $ours
Uninstall '/S /DELETEAPPDATA'
if (Test-Path $settings) { throw 'the data is still there' }
'the data is removed on request'
exit 0
