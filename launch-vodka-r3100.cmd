@echo off
setlocal

set "ROOT=%~dp0"
set "RELEASE_DIR=%ROOT%target\release"
set "GAME_EXE=D:\Downloads\TorrentDownloads\GTA.6.Recomp-InsaneRamZes\Game\game_scarlett_master.exe"

if not exist "%RELEASE_DIR%\vodka.exe" (
    echo [ERROR] "%RELEASE_DIR%\vodka.exe" not found.
    echo Run scripts\build-r3100.ps1 first.
    pause
    exit /b 1
)

if not exist "%GAME_EXE%" (
    echo [ERROR] Game executable not found: "%GAME_EXE%"
    pause
    exit /b 1
)

if not exist "%LOCALAPPDATA%\larp" mkdir "%LOCALAPPDATA%\larp"

set "LARP_DLSS_PATH=%RELEASE_DIR%\dlss"
set "LARP_STREAMLINE_DIR=%RELEASE_DIR%\streamline"
set "LARP_MFG_UNLOCKER=%RELEASE_DIR%\mfg\MFGUnlocker.dll"
set "LARP_FSR_PATH=%RELEASE_DIR%\fsr"
set "LARP_XESS_PATH=%RELEASE_DIR%\xess"

if not defined LARP_RESOLUTION set "LARP_RESOLUTION=1920x1080"
if not defined LARP_MIP_BIAS set "LARP_MIP_BIAS=auto"
if not defined LARP_SL_BUFFERS set "LARP_SL_BUFFERS=3"
if not defined LARP_NO_MODS set "LARP_NO_MODS=0"
if not defined MIMALLOC_ALLOW_LARGE_OS_PAGES set "MIMALLOC_ALLOW_LARGE_OS_PAGES=1"
if not defined LARP_KEEP_GRAPHICS_PIPELINES set "LARP_KEEP_GRAPHICS_PIPELINES=base"
if not defined LARP_LOG_FILE set "LARP_LOG_FILE=%LOCALAPPDATA%\larp\vodka-r3100-last-run.log"

pushd "%RELEASE_DIR%"
"%RELEASE_DIR%\vodka.exe" run "%GAME_EXE%" --execute --console series-s %*
set "EXIT_CODE=%ERRORLEVEL%"
popd

exit /b %EXIT_CODE%
