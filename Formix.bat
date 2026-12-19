@echo off
setlocal
cd /d "%~dp0"

set "EXE_RELEASE=%~dp0target\release\formix.exe"
set "EXE_DEBUG=%~dp0target\debug\formix.exe"

if exist "%EXE_RELEASE%" (
    start "" "%EXE_RELEASE%" %*
    exit /b 0
)

if exist "%EXE_DEBUG%" (
    start "" "%EXE_DEBUG%" %*
    exit /b 0
)

echo Building Formix IDE...
cargo build
if errorlevel 1 (
    pause
    exit /b 1
)

start "" "%EXE_DEBUG%" %*
exit /b 0
