<#
.SYNOPSIS
Builds vodka.exe optimized for AMD Zen 2 (Ryzen 3 3100) with Fat LTO and stages shader-replace.
.PARAMETER ExtraRustFlags
Optional additional rustc flags appended after '-C target-cpu=znver2' (used by build-pgo-r3100.ps1).
#>
[CmdletBinding()]
param(
    [string]$ExtraRustFlags = ''
)

$ErrorActionPreference = 'Stop'

function Find-Dxc {
    if ($env:DXC) {
        $cmd = Get-Command -Name $env:DXC -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $cmd) { throw "DXC points to '$env:DXC', which could not be found." }
        return $cmd.Source
    }
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    foreach ($root in @($kits, 'C:\VulkanSDK')) {
        $rel = if ($root -eq $kits) { 'x64\dxc.exe' } else { 'Bin\dxc.exe' }
        $versions = Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue |
            Where-Object Name -Match '^\d+\.\d+(\.\d+){0,2}$' |
            Sort-Object { [version]$_.Name } -Descending
        foreach ($v in $versions) {
            $candidate = Join-Path $v.FullName $rel
            if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
        }
    }
    $cmd = Get-Command -Name dxc.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    throw 'dxc.exe not found. Install Windows SDK or set $env:DXC.'
}

function Get-RetiredShaders([string]$RepoRoot) {
    $rs = Get-Content -Raw -LiteralPath (Join-Path $RepoRoot 'crates\larp-gpu\src\retired_shaders.rs')
    $m = [regex]::Match(($rs -replace '(?m)//.*$', ''), '(?ms)const RETIRED:\s*&\[&str\]\s*=\s*&\[(.*?)\];')
    if (-not $m.Success) { return @() }
    @($m.Groups[1].Value.Split(',') | ForEach-Object { $_.Trim().Trim('"') } | Where-Object { $_ })
}

$repo = Split-Path -Parent $PSScriptRoot
$dxc = Find-Dxc

$commit = (& git -C $repo rev-parse --short=12 HEAD 2>$null).Trim()
if ($LASTEXITCODE -ne 0 -or -not $commit) { $commit = '000000000000' }
$buildId = "$commit-r3100-$((Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss'))"

$rustFlags = '-C target-cpu=znver2'
if ($ExtraRustFlags.Trim()) {
    $rustFlags = "$rustFlags $($ExtraRustFlags.Trim())"
}

Write-Host "Building vodka-r3100 ($buildId)"
Write-Host "  DXC       : $dxc"
Write-Host "  RUSTFLAGS : $rustFlags"

$env:DXC = $dxc
$env:RUSTFLAGS = $rustFlags
$env:VODKA_BUILD_ID = $buildId
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue

Push-Location -LiteralPath $repo
try {
    & cargo build --release --locked -p larp
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release --locked -p larp failed with exit code $LASTEXITCODE."
    }
} finally {
    Pop-Location
}

$releaseDir = Join-Path $repo 'target\release'
$exePath = Join-Path $releaseDir 'vodka.exe'
if (-not (Test-Path -LiteralPath $exePath -PathType Leaf)) {
    throw "Expected binary not found: $exePath"
}

$shaderSrc = Join-Path $repo 'target\shader-replace'
$shaderDst = Join-Path $releaseDir 'shader-replace'
if (-not (Test-Path -LiteralPath $shaderSrc -PathType Container)) {
    throw "Compiled shader-replace output not found: $shaderSrc"
}

$retired = Get-RetiredShaders $repo
if (Test-Path -LiteralPath $shaderDst) {
    Remove-Item -LiteralPath $shaderDst -Recurse -Force
}
New-Item -ItemType Directory -Path $shaderDst -Force | Out-Null

$copiedShaders = 0
Get-ChildItem -LiteralPath $shaderSrc -File -Recurse | ForEach-Object {
    $rel = $_.FullName.Substring($shaderSrc.Length).TrimStart('\', '/')
    $stem = [IO.Path]::GetFileNameWithoutExtension($_.Name).ToLowerInvariant()
    if ($_.Extension -eq '.part' -or ($retired -contains $stem)) {
        return
    }
    $targetFile = Join-Path $shaderDst $rel
    $targetParent = Split-Path -Parent $targetFile
    if (-not (Test-Path -LiteralPath $targetParent)) {
        New-Item -ItemType Directory -Path $targetParent -Force | Out-Null
    }
    Copy-Item -LiteralPath $_.FullName -Destination $targetFile -Force
    $copiedShaders++
}

$bytes = [IO.File]::ReadAllBytes($exePath)
$latin1 = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
if (-not $latin1.Contains('VODKA-CPU:x86-64-v3;')) {
    throw "Verification failed: 'VODKA-CPU:x86-64-v3;' marker missing from $exePath."
}
if (-not $latin1.Contains("VODKA-BUILD-ID:$buildId;")) {
    throw "Verification failed: 'VODKA-BUILD-ID:$buildId;' marker missing from $exePath."
}

$sizeMb = [Math]::Round($bytes.Length / 1MB, 2)
Write-Host "Build succeeded:"
Write-Host "  Binary         : $exePath ($sizeMb MiB)"
Write-Host "  Build ID       : $buildId"
Write-Host "  CPU marker     : VODKA-CPU:x86-64-v3; (verified)"
Write-Host "  shader-replace : $copiedShaders files staged to $shaderDst"
