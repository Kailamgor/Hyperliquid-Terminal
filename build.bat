@echo off
REM Hyperliquid Terminal one-click build for Windows 11.
REM Prerequisite: Rust via https://rustup.rs (MSVC toolchain +
REM Visual Studio Build Tools, Desktop development with C++).
REM NOTE: keep this file pure ASCII with CRLF line endings.
REM cmd.exe mis-parses LF-only batch files and non-ASCII text
REM inside parenthesised blocks under legacy code pages.
setlocal
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 goto :nocargo
where rustc >nul 2>nul
if errorlevel 1 goto :nocargo

echo Building Hyperliquid Terminal release...
cargo build --release --bin HyperliquidTerminal
if errorlevel 1 goto :buildfail

copy /Y "target\release\HyperliquidTerminal.exe" ".\HyperliquidTerminal.exe" >nul
if errorlevel 1 goto :copyfail

echo.
echo Done: %~dp0HyperliquidTerminal.exe
echo Double-click HyperliquidTerminal.exe to run. First launch may
echo show SmartScreen: click More info, then Run anyway.
echo If it does not start, check hyperliquid-terminal.log next to the exe.
pause
exit /b 0

:nocargo
echo [ERROR] cargo/rustc not found in PATH.
echo Install Rust first: https://rustup.rs
echo Then close this window, reopen it, and run build.bat again.
pause
exit /b 1

:buildfail
echo [ERROR] Build failed. Scroll up for the first error.
echo Common cause: MSVC linker missing - install Visual Studio
echo Build Tools with the Desktop development with C++ workload.
pause
exit /b 1

:copyfail
echo [ERROR] Build succeeded but copying the exe failed.
echo Is HyperliquidTerminal.exe still running? Close it and retry.
pause
exit /b 1
