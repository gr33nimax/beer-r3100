@echo off
setlocal

set "ROOT=%~dp0"
set "RELEASE_DIR=%ROOT%target\release"
if not "%~1"=="" (
    set "GAME_EXE=%~1"
    shift
) else if not defined GAME_EXE (
    set "GAME_EXE=%ROOT%..\..\..\Game\game_scarlett_master.exe"
)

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
if not defined LARP_THIN_THREADS set "LARP_THIN_THREADS=3"
if not defined LARP_THIN_PRIORITY set "LARP_THIN_PRIORITY=highest"
if not defined LARP_THIN_CHUNK set "LARP_THIN_CHUNK=512"
if not defined LARP_HEAP_SCATTER set "LARP_HEAP_SCATTER=1"
if not defined LARP_BEER_RT_BVH_CADENCE set "LARP_BEER_RT_BVH_CADENCE=1"
if not defined LARP_BEER_RT_BVH_SKIN_CAP set "LARP_BEER_RT_BVH_SKIN_CAP=48"
if not defined LARP_BEER_REFL_SKY_CADENCE set "LARP_BEER_REFL_SKY_CADENCE=1"
if not defined LARP_BEER_PARABOLOID_CADENCE set "LARP_BEER_PARABOLOID_CADENCE=1"
if not defined LARP_BEER_SHADOW_CASCADE_CADENCE set "LARP_BEER_SHADOW_CASCADE_CADENCE=1,1,1,1"
if not defined LARP_BEER_DEP_WORKERS set "LARP_BEER_DEP_WORKERS=4,2"
if not defined LARP_BEER_PRIORITY_BOOST set "LARP_BEER_PRIORITY_BOOST=1"
if not defined LARP_BEER_REACTIVE_SYNC set "LARP_BEER_REACTIVE_SYNC=1"
if not defined LARP_BEER_SUBRENDER_SPIN_CAP set "LARP_BEER_SUBRENDER_SPIN_CAP=31"
if not defined LARP_BEER_TREE_SCREEN_CULL set "LARP_BEER_TREE_SCREEN_CULL=2.5"
if not defined LARP_BEER_ADAPTIVE set "LARP_BEER_ADAPTIVE=1"
for %%I in ("%ROOT%..\..\..\ACache") do set "ACACHE_DIR=%%~fI"
if not defined LARP_CACHE_DIR if exist "%ACACHE_DIR%\." (
    if not exist "%ACACHE_DIR%\larp-cache" mkdir "%ACACHE_DIR%\larp-cache"
    set "LARP_CACHE_DIR=%ACACHE_DIR%\larp-cache"
)
if not defined LARP_LOG_FILE set "LARP_LOG_FILE=%LOCALAPPDATA%\larp\vodka-r3100-last-run.log"

pushd "%RELEASE_DIR%"
"%RELEASE_DIR%\vodka.exe" run "%GAME_EXE%" --execute --console series-s %*
set "EXIT_CODE=%ERRORLEVEL%"
popd

exit /b %EXIT_CODE%
