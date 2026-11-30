@echo off
rem On the Windows build machine: the x64 installers of the source in C:\b\fabelica.
rem   build.cmd RUMOCA_CACHE_KEY [test]     (test: the Rust tests first, an hour or more under emulation)
cd /d C:\b\fabelica
set RUMOCA_CACHE_KEY=%1
set NGSPICE_LIB=C:\b\fabelica\src-tauri\ngspice\dll-vs\ngspice.dll
call pnpm install --frozen-lockfile || exit /b 1
call pnpm exec tsc --noEmit || exit /b 1
if "%2"=="test" (
  cd src-tauri
  cargo test --release --target x86_64-pc-windows-msvc || exit /b 1
  cd ..
)
call pnpm tauri build --target x86_64-pc-windows-msvc || exit /b 1
echo == built
