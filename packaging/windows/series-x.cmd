@echo off
rem Starts the game as a Series X.
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch.ps1" -Console series-x %*
set "code=%ERRORLEVEL%"
rem AmericasLauncher stops this window when it sees the "exit N" line.
echo exit %code%
pause
exit /b %code%
