@echo off
rem Build and run natively on Windows (real GPU). From WSL use ./run.sh.
rem   run                  editor with the test level (extra arguments are passed on)
rem   run game             the test level as a standalone game
rem   run engine           editor with no game, on crates\editor\assets
rem   run test             unit tests
setlocal
cd /d "%~dp0"
set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
if not exist "%CARGO%" set "CARGO=cargo"

if /i "%~1"=="game" (
    "%CARGO%" run -p test_level --bin apartment -- %2 %3 %4 %5 %6 %7 %8 %9
) else if /i "%~1"=="engine" (
    "%CARGO%" run -p editor -- %2 %3 %4 %5 %6 %7 %8 %9
) else if /i "%~1"=="test" (
    "%CARGO%" test --workspace --lib --bins --tests
) else (
    "%CARGO%" run -p test_level --bin apartment-editor -- %*
)
exit /b %ERRORLEVEL%
