@echo off
rem Builds StatRacers.exe and StatRacers-Updater.exe and puts both beside this file.
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Rust is not installed. Get it from https://rustup.rs, then start this file again. & pause & exit /b 1)
rem The program first: the updater carries it. Never both at once with --workspace: that builds the program a second,
rem slightly different time. The last test checks that the updater carries exactly the program beside it.
cargo test --release || (pause & exit /b 1)
cargo build --release || (pause & exit /b 1)
cargo build --release -p updater || (pause & exit /b 1)
cargo test --release -p updater || (pause & exit /b 1)
copy /y target\release\StatRacers.exe . || (pause & exit /b 1)
copy /y target\release\StatRacers-Updater.exe . || (pause & exit /b 1)
echo.
echo Done: StatRacers.exe and StatRacers-Updater.exe are ready.
pause
