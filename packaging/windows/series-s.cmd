@echo off
rem chocolate-next: starts the game as a Series S (less memory, lower picture settings).
rem   series-s.cmd "D:\Games\Title\game_scarlett_master.exe"   the first time (remembered)
rem   series-s.cmd                                                then
rem Anything after the exe goes to the title. It travels in a variable:
rem powershell -File cannot pass "--" or "-Debug" through.
setlocal
set "CHOCOLATE_NEXT_ARGS=%*"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch.ps1" -Console series-s
set "code=%ERRORLEVEL%"
echo exit %code%
pause
exit /b %code%
