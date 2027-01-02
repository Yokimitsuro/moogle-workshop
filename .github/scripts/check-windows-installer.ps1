# Installs, updates and removes the program in temporary folders, as a player would.
# A copy that was never installed has to stay that way after an update.
param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Program,
    [string]$Product = 'Moogle Workshop'
)
$ErrorActionPreference = 'Stop'

$file = Split-Path $Program -Leaf
$listed = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Product"
$root = Join-Path ([IO.Path]::GetTempPath()) "moogle-installer-$PID"
$loose = New-Item -ItemType Directory (Join-Path $root 'without installer')
$installed = Join-Path $root 'installed'

function Invoke-Setup([string]$Path, [string]$Arguments) {
    $process = Start-Process $Path $Arguments -Wait -PassThru
    if ($process.ExitCode) { throw "$Path $Arguments ended with $($process.ExitCode)" }
}

function Assert-That([bool]$Right, [string]$What) {
    if (-not $Right) { throw "It should be so, and it is not: $What" }
    Write-Host "Right: $What"
}

# The installer writes its own name inside the program, so only the size is the same.
function Test-Updated([string]$Folder) {
    (Get-Item (Join-Path $Folder $file)).Length -eq (Get-Item $Program).Length
}

# The antivirus can be looking at a file that has just been written.
function Set-OlderVersion([string]$Folder) {
    foreach ($try in 1..20) {
        try { return Set-Content (Join-Path $Folder $file) 'an older version' }
        catch [IO.IOException] { if ($try -eq 20) { throw } }
        Start-Sleep -Milliseconds 500
    }
}

$uninstaller = Join-Path $installed 'uninstall.exe'
# Without _? the uninstaller goes on alone in another process.
function Remove-Program { Invoke-Setup $uninstaller "/S _?=$installed" }

try {
    Assert-That (-not (Test-Path $listed)) 'the program is not installed yet'

    Set-OlderVersion $loose
    Set-Content (Join-Path $loose 'something else.txt') 'of the player'
    Invoke-Setup $Installer "/S /UPDATE /D=$loose"
    Assert-That (Test-Updated $loose) 'a copy without an installer is updated'
    Assert-That ((Get-ChildItem $loose).Count -eq 2) 'nothing else appears in its folder'
    Assert-That (-not (Test-Path $listed)) 'Windows does not list it'

    Invoke-Setup $Installer "/S /NS /D=$installed"
    Assert-That (Test-Updated $installed) 'the program is installed'
    Assert-That (Test-Path $uninstaller) 'it can be removed'
    Assert-That (Test-Path $listed) 'Windows lists it'

    Set-OlderVersion $installed
    Invoke-Setup $Installer "/S /UPDATE /D=$installed"
    Assert-That (Test-Updated $installed) 'an installed program is updated'
    Assert-That (Test-Path $uninstaller) 'it can still be removed'

    Remove-Program
    Assert-That (-not (Test-Path (Join-Path $installed $file))) 'the program is removed'
    Assert-That (-not (Test-Path $listed)) 'Windows no longer lists it'
}
finally {
    if (Test-Path $uninstaller) { Remove-Program }
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
}
