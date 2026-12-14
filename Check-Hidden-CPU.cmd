@echo off
setlocal
cd /d "%~dp0"
echo Open Refract Companion, then use Desktop ^> Hide to system tray.
echo Leave it hidden until the 30-second benchmark is done.
pause
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Benchmark.ps1" -Mode Hidden -Seconds 30
set "RESULT=%ERRORLEVEL%"
echo.
if "%RESULT%"=="0" echo Now restore Refract Companion from the tray and check its history has advanced.
if "%RESULT%"=="2" echo The CPU target was not met. Keep the CSV for investigation.
pause
exit /b %RESULT%
