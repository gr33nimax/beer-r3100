<#
.SYNOPSIS
Builds Tequila v0.7.1 + R3 3100 (Zen 2) optimizations:
  1. native/tequila_native.dll + native/tequila-native.exe (-C target-cpu=znver2)
  2. tequila.exe (--features native-pack, embedding native parts + D3D12Core.dll)
.PARAMETER Lto
LTO mode: 'fat' (default, codegen-units=1) or 'thin' (faster iteration).
.PARAMETER D3D12Core
Path to Agility SDK 1.620.2 D3D12Core.dll (with LICENSE.txt beside it).
.PARAMETER PipelineList
Optional path to carried render.pipelines (VICPSOS1) file for precompiling 83k+ pipelines.
#>
[CmdletBinding()]
param(
    [ValidateSet('fat', 'thin')][string]$Lto = 'fat',
    [string]$D3D12Core = $env:TEQUILA_D3D12CORE,
    [string]$PipelineList = $env:TEQUILA_NATIVE_LIST,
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

function Invoke-InEnv([string]$WorkDir, [hashtable]$Vars, [scriptblock]$Cmd) {
    $saved = @{}
    foreach ($k in $Vars.Keys) {
        $saved[$k] = [Environment]::GetEnvironmentVariable($k, 'Process')
        [Environment]::SetEnvironmentVariable($k, $Vars[$k], 'Process')
    }
    Push-Location -LiteralPath $WorkDir
    try {
        & $Cmd
        if ($LASTEXITCODE -ne 0) {
            throw "Command in '$WorkDir' failed with exit code $LASTEXITCODE."
        }
    } finally {
        Pop-Location
        foreach ($k in $saved.Keys) {
            [Environment]::SetEnvironmentVariable($k, $saved[$k], 'Process')
        }
    }
}

$repo = Split-Path -Parent $PSScriptRoot
$dxc = Find-Dxc

if (-not $D3D12Core) {
    $candidates = @(
        (Join-Path $repo 'D3D12\D3D12Core.dll'),
        (Join-Path $repo 'target\release\D3D12\D3D12Core.dll'),
        (Join-Path $repo 'target\release\native\D3D12\D3D12Core.dll')
    )
    $D3D12Core = $candidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
}
if (-not $D3D12Core -or -not (Test-Path -LiteralPath $D3D12Core -PathType Leaf)) {
    throw "Missing D3D12Core.dll (Agility SDK 1.620.2). Pass -D3D12Core <path>."
}
$expectedHash = '70A6D47D335B4A15180544C01A35B84474522A369DC582D85FE057313A3AEAA0'
if ((Get-FileHash -LiteralPath $D3D12Core -Algorithm SHA256).Hash -ne $expectedHash) {
    throw "'$D3D12Core' does not match Agility SDK 1.620.2 SHA-256 ($expectedHash)."
}

if ($PipelineList) {
    $PipelineList = (Resolve-Path -LiteralPath $PipelineList).Path
}

$commit = (& git -C $repo rev-parse --short=12 HEAD 2>$null).Trim()
if ($LASTEXITCODE -ne 0 -or -not $commit) { $commit = '000000000000' }
$buildId = "$commit-r3100-$((Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss'))"

$rustFlags = '-C target-cpu=znver2'
if ($ExtraRustFlags.Trim()) {
    $rustFlags = "$rustFlags $($ExtraRustFlags.Trim())"
}

$targetDir = Join-Path $repo 'target'
$nativeTargetDir = Join-Path $targetDir 'native'
$nativeOutput = Join-Path $nativeTargetDir 'release'
$releaseDir = Join-Path $targetDir 'release'
$codegenUnits = if ($Lto -eq 'fat') { '1' } else { '16' }

Write-Host "Building tequila-r3100 ($buildId)"
Write-Host "  DXC       : $dxc"
Write-Host "  D3D12Core : $D3D12Core"
Write-Host "  LTO       : $Lto (codegen-units=$codegenUnits)"
Write-Host "  RUSTFLAGS : $rustFlags"
if ($PipelineList) { Write-Host "  Pipelines : $PipelineList" }

# 1. Native workspace: library and tool must be built sequentially (both use crate name tequila_native).
$nativeEnv = @{
    DXC = $dxc
    RUSTFLAGS = $rustFlags
    CARGO_ENCODED_RUSTFLAGS = $null
    CARGO_TARGET_DIR = $nativeTargetDir
    CARGO_PROFILE_RELEASE_LTO = $Lto
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $codegenUnits
    TEQUILA_BUILD_ID = $buildId
}
Write-Host "`n[1/3] Building native/tequila_native.dll ..."
Invoke-InEnv (Join-Path $repo 'native') $nativeEnv {
    cargo build --release --locked -p tequila-game --lib
}
Write-Host "`n[2/3] Building native/tequila-native.exe ..."
Invoke-InEnv (Join-Path $repo 'native') $nativeEnv {
    cargo build --release --locked -p tequila-game --bin tequila-native
}

foreach ($name in @('tequila_native.dll', 'tequila-native.exe')) {
    $p = Join-Path $nativeOutput $name
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
        throw "Expected native artifact missing: $p"
    }
}

# 2. Classic engine + native-pack (embeds native artifacts + D3D12Core.dll).
Write-Host "`n[3/3] Building tequila.exe (--features native-pack) ..."
$classicEnv = @{
    DXC = $dxc
    RUSTFLAGS = $rustFlags
    CARGO_ENCODED_RUSTFLAGS = $null
    CARGO_TARGET_DIR = $targetDir
    CARGO_PROFILE_RELEASE_LTO = $Lto
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $codegenUnits
    TEQUILA_BUILD_ID = $buildId
    TEQUILA_NATIVE_DIR = $nativeOutput
    TEQUILA_NATIVE_D3D12 = $D3D12Core
    TEQUILA_NATIVE_LIST = if ($PipelineList) { $PipelineList } else { $null }
}
Invoke-InEnv $repo $classicEnv {
    cargo build --release --locked -p larp --features native-pack --bin tequila
}

# 3. Ensure target\release\D3D12 and target\release\native contain runtime files too.
$dstD3d12 = Join-Path $releaseDir 'D3D12'
if (-not (Test-Path -LiteralPath $dstD3d12)) {
    New-Item -ItemType Directory -Path $dstD3d12 -Force | Out-Null
}
$srcD3d12Dir = Split-Path -Parent $D3D12Core
Get-ChildItem -LiteralPath $srcD3d12Dir -File | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $dstD3d12 $_.Name) -Force
}

$dstNative = Join-Path $releaseDir 'native'
$dstNativeD3d12 = Join-Path $dstNative 'D3D12'
New-Item -ItemType Directory -Path $dstNativeD3d12 -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $nativeOutput 'tequila_native.dll') -Destination (Join-Path $dstNative 'tequila_native.dll') -Force
Copy-Item -LiteralPath (Join-Path $nativeOutput 'tequila-native.exe') -Destination (Join-Path $dstNative 'tequila-native.exe') -Force
Copy-Item -LiteralPath $D3D12Core -Destination (Join-Path $dstNativeD3d12 'D3D12Core.dll') -Force

# 4. Stage compiled replacement shaders (excluding retired).
$shaderSrc = Join-Path $targetDir 'shader-replace'
$shaderDst = Join-Path $releaseDir 'shader-replace'
if (Test-Path -LiteralPath $shaderSrc -PathType Container) {
    $rs = Get-Content -Raw -LiteralPath (Join-Path $repo 'crates\larp-gpu\src\retired_shaders.rs')
    $m = [regex]::Match(($rs -replace '(?m)//.*$', ''), '(?ms)const RETIRED:\s*&\[&str\]\s*=\s*&\[(.*?)\];')
    $retired = if ($m.Success) {
        @($m.Groups[1].Value.Split(',') | ForEach-Object { $_.Trim().Trim('"').ToLowerInvariant() } | Where-Object { $_ })
    } else { @() }

    if (Test-Path -LiteralPath $shaderDst) {
        Remove-Item -LiteralPath $shaderDst -Recurse -Force
    }
    New-Item -ItemType Directory -Path $shaderDst -Force | Out-Null
    $copiedShaders = 0
    Get-ChildItem -LiteralPath $shaderSrc -File -Recurse | ForEach-Object {
        $rel = $_.FullName.Substring($shaderSrc.Length).TrimStart('\', '/')
        $nameLower = $_.Name.ToLowerInvariant()
        $stem = [IO.Path]::GetFileNameWithoutExtension($nameLower)
        if ($_.Extension -eq '.part' -or ($retired -contains $nameLower) -or ($retired -contains $stem)) {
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
}

$exe = Join-Path $releaseDir 'tequila.exe'
$dll = Join-Path $dstNative 'tequila_native.dll'
$dllText = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($dll))
if ($dllText.IndexOf($buildId, [StringComparison]::Ordinal) -lt 0) {
    throw "Verification failed: BUILD_ID '$buildId' missing from $dll."
}

$exeMb = [Math]::Round((Get-Item $exe).Length / 1MB, 2)
$dllMb = [Math]::Round((Get-Item $dll).Length / 1MB, 2)
Write-Host "`nBuild succeeded:"
Write-Host "  tequila.exe        : $exe ($exeMb MiB)"
Write-Host "  tequila_native.dll : $dll ($dllMb MiB)"
Write-Host "  Build ID           : $buildId"
Write-Host "  shader-replace     : $copiedShaders files staged"
