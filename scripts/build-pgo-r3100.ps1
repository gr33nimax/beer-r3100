<#
.SYNOPSIS
Two-stage Profile-Guided Optimization (PGO) build for vodka-r3100 (target-cpu=znver2).
.DESCRIPTION
Stage 'Instrument': ensures llvm-tools is installed, clears old .profraw files, and builds
an instrumented target\release\vodka.exe. Run launch-vodka-r3100.cmd, drive through the
city for 2-3 minutes, and exit cleanly to write .profraw data.
Stage 'Finalize': merges .profraw files via llvm-profdata and rebuilds target\release\vodka.exe
with -C profile-use.
#>
[CmdletBinding()]
param(
    [ValidateSet('Instrument', 'Finalize')]
    [string]$Stage = 'Instrument'
)

$ErrorActionPreference = 'Stop'

function Get-LlvmProfdata {
    $sysroot = (& rustc --print sysroot).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $sysroot) {
        throw 'rustc --print sysroot failed.'
    }
    $hostTuple = (& rustc -vV | Select-String '^host:\s*(.+)$').Matches[0].Groups[1].Value.Trim()
    $tool = Join-Path $sysroot "lib\rustlib\$hostTuple\bin\llvm-profdata.exe"
    if (-not (Test-Path -LiteralPath $tool -PathType Leaf)) {
        Write-Host 'Installing rustup component llvm-tools...'
        & rustup component add llvm-tools
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $tool -PathType Leaf)) {
            throw "llvm-profdata.exe not found at '$tool'. Run 'rustup component add llvm-tools'."
        }
    }
    return $tool
}

$pgoDir = Join-Path $env:LOCALAPPDATA 'larp\pgo-r3100'
New-Item -ItemType Directory -Path $pgoDir -Force | Out-Null

$llvmProfdata = Get-LlvmProfdata
$buildScript = Join-Path $PSScriptRoot 'build-r3100.ps1'

if ($Stage -eq 'Instrument') {
    Get-ChildItem -LiteralPath $pgoDir -Filter '*.profraw' -ErrorAction SilentlyContinue | Remove-Item -Force
    Remove-Item -LiteralPath (Join-Path $pgoDir 'merged.profdata') -ErrorAction SilentlyContinue

    & $buildScript -ExtraRustFlags "-C profile-generate=$pgoDir"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    # Discard any compile-time build.rs/proc-macro .profraw files so Finalize merges only vodka.exe gameplay data.
    Get-ChildItem -LiteralPath $pgoDir -Filter '*.profraw' -ErrorAction SilentlyContinue | Remove-Item -Force

    Write-Host ''
    Write-Host 'Next steps for PGO Stage 1 -> Stage 2:'
    Write-Host '  1. Run launch-vodka-r3100.cmd and drive around the city for 2-3 minutes.'
    Write-Host '  2. Close the game cleanly so LLVM flushes .profraw files to:'
    Write-Host "     $pgoDir"
    Write-Host '  3. Run: powershell -ExecutionPolicy Bypass -File .\scripts\build-pgo-r3100.ps1 -Stage Finalize'
} else {
    $rawFiles = @(Get-ChildItem -LiteralPath $pgoDir -Filter '*.profraw' -File -ErrorAction SilentlyContinue)
    if ($rawFiles.Count -eq 0) {
        throw "No .profraw files found in '$pgoDir'. Run -Stage Instrument and play through launch-vodka-r3100.cmd first."
    }

    $merged = Join-Path $pgoDir 'merged.profdata'
    Write-Host "Merging $($rawFiles.Count) .profraw file(s) via $llvmProfdata..."
    & $llvmProfdata merge -o $merged @($rawFiles.FullName)
    if ($LASTEXITCODE -ne 0) {
        throw "llvm-profdata merge failed with exit code $LASTEXITCODE."
    }

    & $buildScript -ExtraRustFlags "-C profile-use=$merged -C llvm-args=-pgo-warn-missing-function=false"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host ''
    Write-Host "PGO-optimized build ready using profile: $merged"
}
