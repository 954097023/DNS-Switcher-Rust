@echo off
setlocal
cd /d "%~dp0"

set "RUSTUP_TC=%USERPROFILE%\.rustup\toolchains\stable-x86_64-pc-windows-gnu"
if exist "%RUSTUP_TC%\bin" (
    set "PATH=%RUSTUP_TC%\bin;%RUSTUP_TC%\lib\rustlib\x86_64-pc-windows-gnu\bin;%PATH%"
)
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
)

where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERROR] Rust toolchain (cargo) was not found.
    echo Please install Rust from https://rustup.rs and try again.
    pause
    exit /b 1
)

echo [1/2] Building JoJiu DNS Switcher (Rust + egui, Release mode)...
cargo build --release
if errorlevel 1 (
    echo [FAILED] Cargo build failed.
    pause
    exit /b 1
)

echo [2/2] Copying executable to root and dist\...
if not exist "dist" mkdir "dist"
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ver = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*\"([^\"]+)\"' | Select-Object -First 1).Matches.Groups[1].Value; $name = ('DNS' + [char]0x5207 + [char]0x6362 + [char]0x5DE5 + [char]0x5177 + '-V' + $ver + '.exe'); $dst = Join-Path 'dist' $name; Copy-Item -LiteralPath 'target\release\dns_switcher.exe' -Destination $name -Force; Copy-Item -LiteralPath 'target\release\dns_switcher.exe' -Destination $dst -Force; Write-Host ('Done: ' + (Resolve-Path $dst).Path)"
if errorlevel 1 (
    echo [FAILED] Could not copy output executable.
    pause
    exit /b 1
)

pause
