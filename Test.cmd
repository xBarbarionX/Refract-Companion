@echo off
cd /d "%~dp0"
cargo test --locked
set RESULT=%ERRORLEVEL%
echo Test exit code: %RESULT%
pause
exit /b %RESULT%
