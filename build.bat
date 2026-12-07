@echo off
rem Builds the portable Windows exe. Needs Rust (MSVC toolchain) and Node.js.
setlocal
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if not exist node_modules call npm ci || exit /b 1
call npx tauri build --no-bundle || exit /b 1
echo.
echo Built: target\release\colormony.exe
