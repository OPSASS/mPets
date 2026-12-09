@echo off
setlocal
cd /d "%~dp0"

rem The running app locks mpets.exe, so close it before building.
taskkill /IM mpets.exe /F >nul 2>&1

cargo build --release
if errorlevel 1 (
    echo.
    echo Build loi, xem thong bao o tren.
    pause
    exit /b 1
)

echo.
echo Build xong: %~dp0target\release\mpets.exe
start "" "%~dp0target\release\mpets.exe"
pause
