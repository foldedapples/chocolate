@echo off
rem Starts the game as a Series S (less memory, lower picture settings).
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch.ps1" -Console series-s %*
set "code=%ERRORLEVEL%"
rem AmericasLauncher stops this window when it sees the "exit N" line.
echo exit %code%
pause
exit /b %code%
