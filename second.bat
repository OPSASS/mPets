@echo off
setlocal
cd /d "%~dp0"

rem A second MPets beside the running one, for testing LAN rooms on one computer.
rem It keeps its own pet and settings in test\second and joins rooms at 127.0.0.1.
if not exist "%~dp0target\release\mpets.exe" (
    echo Chua co ban build, chay build.bat truoc.
    pause
    exit /b 1
)
if not exist "%~dp0test\second" mkdir "%~dp0test\second"
set "MPETS_SECOND=1"
set "APPDATA=%~dp0test\second"
start "" "%~dp0target\release\mpets.exe"
