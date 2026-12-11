@echo off
rem Starts the game as a Series S (less memory, lower picture settings).
setlocal
rem Anything after the script name goes to the title, as typed. It travels
rem in a variable: powershell -File cannot pass "--" or "-Debug" through.
set "CHOCOLATE_TITLE_ARGS=%*"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch.ps1" -Console series-s
set "code=%ERRORLEVEL%"
rem AmericasLauncher stops this window when it sees the "exit N" line.
echo exit %code%
pause
exit /b %code%
