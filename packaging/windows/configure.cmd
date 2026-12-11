@echo off
rem Chocolate setup: picks the folder of your own copy of the game and keeps
rem your settings, saves and mods. Safe to run again.
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\configure.ps1" %*
set "code=%ERRORLEVEL%"
echo.
pause
exit /b %code%
