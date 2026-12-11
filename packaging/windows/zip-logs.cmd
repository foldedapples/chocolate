@echo off
rem chocolate-next: zips the newest logs, crash and stall notes, settings.ini
rem and bindings.ini (never saves or caches) into %LOCALAPPDATA%\chocolate-next.
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch.ps1" -ZipLogs
set "code=%ERRORLEVEL%"
echo.
pause
exit /b %code%
