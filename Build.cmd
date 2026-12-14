@echo off
cd /d "%~dp0"
where cargo >nul 2>&1 || (echo Install Rust from https://rustup.rs/ and reopen this window. & pause & exit /b 1)
pwsh -NoProfile -File scripts\Build-Release.ps1
if errorlevel 1 (pause & exit /b 1)
if errorlevel 1 exit /b 1
echo Build successful.
start "" "%~dp0target\release\Refract-Companion.exe"
