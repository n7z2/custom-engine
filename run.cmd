@echo off
rem Build and run natively on Windows (real GPU). From WSL use ./run.sh.
rem   run                  editor            (extra arguments are passed on)
rem   run game             standalone game
rem   run test             unit tests
setlocal
cd /d "%~dp0"
set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
if not exist "%CARGO%" set "CARGO=cargo"

if /i "%~1"=="game" (
    "%CARGO%" run --example third_person -- %2 %3 %4 %5 %6 %7 %8 %9
) else if /i "%~1"=="test" (
    "%CARGO%" test --workspace --lib --bins
) else (
    "%CARGO%" run -p editor -- %*
)
exit /b %ERRORLEVEL%
