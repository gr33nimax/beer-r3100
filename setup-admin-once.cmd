@echo off
setlocal

net session >nul 2>&1
if not "%ERRORLEVEL%"=="0" (
    echo Requesting administrator privileges...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b %ERRORLEVEL%
)

set "EXE=%~dp0target\release\vodka.exe"
if not exist "%EXE%" (
    echo [ERROR] "%EXE%" not found. Build vodka-r3100 first via scripts\build-r3100.ps1.
    pause
    exit /b 1
)

echo [1/2] Applying NVIDIA shader heap driver profile via vodka.exe nvprofile...
"%EXE%" nvprofile
set "NV_EXIT=%ERRORLEVEL%"
echo nvprofile exit code: %NV_EXIT% (0 = applied, 3 = already set)

echo.
echo [2/2] Setting Windows Hardware-Accelerated GPU Scheduling (HwSchMode=2)...
reg add "HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers" /v HwSchMode /t REG_DWORD /d 2 /f
set "HAGS_EXIT=%ERRORLEVEL%"

echo.
if "%NV_EXIT%"=="0" set "NV_OK=1"
if "%NV_EXIT%"=="3" set "NV_OK=1"
if defined NV_OK if "%HAGS_EXIT%"=="0" (
    echo [DONE] NVIDIA profile and HAGS configured.
    echo Note: If HwSchMode was newly changed, reboot Windows once for HAGS to take effect.
) else (
    echo [WARN] One of the steps returned an unexpected code: nvprofile=%NV_EXIT%, HwSchMode=%HAGS_EXIT%.
)
pause
