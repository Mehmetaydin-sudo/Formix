# Formix Windows Uninstaller
# Removes %LOCALAPPDATA%\Formix, Start Menu shortcut, and User PATH entry.
#
# Usage:
#   irm https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/uninstall-windows.ps1 | iex

$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "Formix"
$ShortcutPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Formix IDE.lnk"

if (Test-Path $ShortcutPath) {
    Remove-Item -Force $ShortcutPath
    Write-Host "==> Removed Start Menu shortcut."
}

if (Test-Path $InstallDir) {
    Remove-Item -Recurse -Force $InstallDir
    Write-Host "==> Removed $InstallDir."
}

$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath) {
    $Filtered = ($UserPath -split ';' | Where-Object { $_ -and ($_ -ne $InstallDir) }) -join ';'
    if ($Filtered -ne $UserPath) {
        [Environment]::SetEnvironmentVariable("Path", $Filtered, "User")
        Write-Host "==> Removed $InstallDir from User PATH."
    }
}

Write-Host "Formix uninstalled successfully." -ForegroundColor Green
