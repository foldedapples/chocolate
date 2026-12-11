@echo off
rem chocolate-next runtimes: what is installed, and install or repair. Options:
rem   runtimes.cmd                                   status
rem   runtimes.cmd -Action All                       everything this PC can use
rem   runtimes.cmd -Action All -Optional MFG         with an optional one
rem   runtimes.cmd -Action Repair -Components DLSS   one runtime again
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\runtimes.ps1" %*
set "code=%ERRORLEVEL%"
echo.
pause
exit /b %code%
