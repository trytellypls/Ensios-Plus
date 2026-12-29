@echo off
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 (
    echo Rust is not installed. Get it from https://rustup.rs and run this again.
    pause
    exit /b 1
)
cargo test --release
if errorlevel 1 goto failed
cargo build --release
if errorlevel 1 goto failed
copy /y target\release\ensios.exe ensios.exe >nul
echo.
echo Done. Try:  .\ensios.exe run examples\hello.ens
pause
exit /b 0
:failed
echo.
echo The build failed. Copy the messages above and send them for fixing.
pause
exit /b 1
