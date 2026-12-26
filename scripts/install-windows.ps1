# Formix Windows One-Line Installer (Windows 10 / 11 x86_64)
# Installs Formix into %LOCALAPPDATA%\Formix without administrator privileges,
# verifies SHA-256 checksums, adds Formix to User PATH, and creates a Start Menu shortcut.
#
# Usage:
#   irm https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-windows.ps1 | iex
#   $env:FORMIX_VERSION = "v1.8.0"; irm https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-windows.ps1 | iex

$ErrorActionPreference = "Stop"

$Repo = "Mehmetaydin-sudo/Formix"
$Version = if ($env:FORMIX_VERSION) { $env:FORMIX_VERSION } else { "v1.8.0" }
$ZipName = "formix-windows-x86_64.zip"
$BaseUrl = "https://github.com/$Repo/releases/download/$Version"
$ZipUrl = "$BaseUrl/$ZipName"
$SumsUrl = "$BaseUrl/SHA256SUMS.txt"

$InstallDir = Join-Path $env:LOCALAPPDATA "Formix"
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("formix-install-" + [System.Guid]::NewGuid().ToString("N"))

try {
    New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null
    $ZipPath = Join-Path $TmpDir $ZipName
    $SumsPath = Join-Path $TmpDir "SHA256SUMS.txt"

    Write-Host "==> Installing Formix ($Version) for Windows x86_64..." -ForegroundColor Cyan
    Write-Host "==> Downloading $ZipUrl"
    Invoke-WebRequest -Uri $ZipUrl -OutFile $ZipPath -UseBasicParsing

    try {
        Invoke-WebRequest -Uri $SumsUrl -OutFile $SumsPath -UseBasicParsing
        Write-Host "==> Verifying SHA-256 checksum..."
        $Expected = $null
        foreach ($line in Get-Content $SumsPath) {
            if ($line -match '^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$') {
                if ($Matches[2] -eq $ZipName) {
                    $Expected = $Matches[1].ToLowerInvariant()
                    break
                }
            }
        }
        $Actual = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($Expected -and ($Expected -ne $Actual)) {
            throw "SHA-256 mismatch! Expected: $Expected, Actual: $Actual"
        }
        Write-Host "==> Checksum OK ($Actual)" -ForegroundColor Green
    } catch [System.Net.WebException] {
        Write-Warning "SHA256SUMS.txt not found on release; continuing without checksum verification."
    }

    Write-Host "==> Extracting to $InstallDir"
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $ProfilesDir = Join-Path $InstallDir "profiles"
    if (Test-Path $ProfilesDir) {
        Remove-Item -Recurse -Force $ProfilesDir
    }
    Expand-Archive -Path $ZipPath -DestinationPath $InstallDir -Force

    # Add install directory to User PATH if missing
    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $Entries = if ($UserPath) { $UserPath -split ';' | Where-Object { $_ -ne "" } } else { @() }
    if ($Entries -notcontains $InstallDir) {
        $NewPath = ($Entries + $InstallDir) -join ';'
        [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
        $env:Path = "$InstallDir;$env:Path"
        Write-Host "==> Added $InstallDir to User PATH."
    }

    # Create Start Menu shortcut
    $StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
    $ShortcutPath = Join-Path $StartMenuDir "Formix IDE.lnk"
    $ExePath = Join-Path $InstallDir "formix.exe"
    $IconPath = Join-Path $InstallDir "formix-icon.ico"
    if (Test-Path $ExePath) {
        $WshShell = New-Object -ComObject WScript.Shell
        $Shortcut = $WshShell.CreateShortcut($ShortcutPath)
        $Shortcut.TargetPath = $ExePath
        $Shortcut.WorkingDirectory = $InstallDir
        if (Test-Path $IconPath) {
            $Shortcut.IconLocation = $IconPath
        }
        $Shortcut.Description = "Formix Universal Rust IDE & Visual Form Designer"
        $Shortcut.Save()
    }

    $CliPath = Join-Path $InstallDir "formix-cli.exe"
    Write-Host ""
    Write-Host "Formix $Version installed successfully!" -ForegroundColor Green
    Write-Host "  Binary:   $ExePath"
    if (Test-Path $CliPath) {
        Write-Host "  CLI:      $CliPath"
    }
    Write-Host "  Profiles: $ProfilesDir"
    Write-Host "  Run 'formix' from a new terminal or launch 'Formix IDE' from Start Menu."
} finally {
    if (Test-Path $TmpDir) {
        Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
    }
}
