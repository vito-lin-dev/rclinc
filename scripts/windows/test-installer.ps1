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
function Install {
    # The last option is the directory, without quotation marks even if it has spaces.
    $process = Start-Process $Setup -ArgumentList "/S /D=$folder" -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "the installer ends with $($process.ExitCode)" }
    foreach ($name in 'rclinc.exe', 'rclinc-background.exe', 'rclinc-gui.exe') {
        if (-not (Test-Path (Join-Path $folder $name))) { throw "$name is missing" }
    }
}

Install
Get-ChildItem $folder | Format-Table Name, Length
$rclinc = Join-Path $folder 'rclinc.exe'
$says = & $rclinc --version | Select-Object -First 1
if ($says -ne "rclinc $Version") { throw "unexpected version: $says" }

$gui = Join-Path $folder 'rclinc-gui.exe'
$test = Start-Process $gui -ArgumentList "--self-test --data-dir `"$data`"" -Wait -PassThru
if ($test.ExitCode -ne 0) { throw "the self-test ends with $($test.ExitCode)" }
'the self-test is fine'

# From here on with the default data directory, which only exists on this machine for this.
# The service of the background runs from the folder that the next installation writes to.
& $rclinc service install
if ($LASTEXITCODE -ne 0) { throw 'the service cannot be set up' }
Install
if (-not (Get-ItemProperty $run).rclinc) { throw 'the update has removed the service' }
& $rclinc service restart
if ($LASTEXITCODE -ne 0) { throw 'the service does not start after the update' }

$uninstall = Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait -PassThru
if ($uninstall.ExitCode -ne 0) { throw "the uninstaller ends with $($uninstall.ExitCode)" }
# It copies itself elsewhere and goes on there.
Wait-For 'removing the programs' { -not (Test-Path $rclinc) }
if ((Get-ItemProperty $run).rclinc) { throw 'the service is still set up' }
if (Get-Process rclinc, rclinc-background -ErrorAction SilentlyContinue) {
    throw 'the daemon is still running'
}
'the uninstaller has removed everything'
exit 0
