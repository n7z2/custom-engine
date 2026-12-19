@echo off
rem Build and run natively on Windows (real GPU). From WSL use ./run.sh.
rem   run                  editor with the test level (extra arguments are passed on)
rem   run game             the test level as a standalone game
rem   run engine           editor with no game, on crates\editor\assets
rem   run test             unit tests
rem The editor and the game are the engine's own, opening the project in the
rem folder GAME names; its C++ is built first. (--bin without -p, so cargo builds
rem the same libraries for each as for the tests.)
rem The editor can play in nos_game too (In Its Own Program), so that's built with it.
rem It ends with cargo's exit code: at "end", as a bare "exit /b" in a block or
rem after || gives 0 when started with "cmd /c" (as run.sh does).
setlocal
cd /d "%~dp0"
set "GAME=test_level"
set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
if not exist "%CARGO%" set "CARGO=cargo"

if /i "%~1"=="engine" (
    "%CARGO%" run --bin editor -- %2 %3 %4 %5 %6 %7 %8 %9
    goto end
)
if /i "%~1"=="test" (
    "%CARGO%" test --workspace --lib --bins --tests
    goto end
)
set "BINS=--bin editor --bin nos_game"
if /i "%~1"=="game" set "BINS=--bin nos_game"
"%CARGO%" build %BINS% --bin nos_header_tool --bin nos_build_tool || goto end
"%CARGO%" run -q --bin nos_build_tool -- "%GAME%" || goto end
if /i "%~1"=="game" (
    "%CARGO%" run --bin nos_game -- --project "%GAME%" %2 %3 %4 %5 %6 %7 %8 %9
) else (
    "%CARGO%" run --bin editor -- --project "%GAME%" %*
)
:end
exit /b %ERRORLEVEL%
