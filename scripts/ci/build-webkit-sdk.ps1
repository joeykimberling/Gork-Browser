#Requires -Version 5.1
<#
.SYNOPSIS
  Build the Windows WebKit SDK (PORT=Win, Release, clang-cl 20.1.8).
  Uses ports/webkit-win when present; otherwise clones upstream WebKit/WebKit
  and builds with WebKitForWindows/WebKitRequirements via CMake/Ninja.
#>
[CmdletBinding()]
param(
    [string]$WebKitRef,
    [string]$OutDir = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# Capture these at script scope. Inside a function, $MyInvocation refers to the function.
$script:GorkSdkScriptRootHint = $PSScriptRoot
$script:GorkSdkCommandPathHint = $MyInvocation.MyCommand.Path

function Get-GorkSdkScriptRoot {
    if (-not [string]::IsNullOrWhiteSpace($script:GorkSdkScriptRootHint)) {
        return $script:GorkSdkScriptRootHint
    }
    if (-not [string]::IsNullOrWhiteSpace($script:GorkSdkCommandPathHint)) {
        $parent = Split-Path -Parent $script:GorkSdkCommandPathHint
        if (-not [string]::IsNullOrWhiteSpace($parent)) { return $parent }
    }
    if (-not [string]::IsNullOrWhiteSpace($env:GITHUB_WORKSPACE)) {
        $fromWorkspace = Join-Path $env:GITHUB_WORKSPACE 'scripts\ci'
        if (Test-Path -LiteralPath $fromWorkspace) { return $fromWorkspace }
    }
    $cwd = (Get-Location).Path
    if (-not [string]::IsNullOrWhiteSpace($cwd)) {
        $cwdScripts = Join-Path $cwd 'scripts\ci'
        if (Test-Path -LiteralPath $cwdScripts) { return $cwdScripts }
    }
    throw 'Unable to resolve the directory containing build-webkit-sdk.ps1 (PSScriptRoot, GITHUB_WORKSPACE, and ./scripts/ci were empty or missing).'
}

function Test-GorkFsPath {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return $false }
    return (Test-Path -LiteralPath $Path)
}

function Join-GorkRequiredPath {
    param(
        [string]$Base,
        [Parameter(Mandatory = $true)][string]$Child,
        [string]$Name = 'Path'
    )
    if ([string]::IsNullOrWhiteSpace($Base)) {
        throw "$Name is empty; cannot join '$Child'."
    }
    return (Join-Path $Base $Child)
}

$sdkScriptRoot = Get-GorkSdkScriptRoot
Import-Module (Join-GorkRequiredPath -Base $sdkScriptRoot -Child 'GorkCi.psm1' -Name 'script root') -Force

function Assert-ClangCl2018 {
    $candidates = New-Object System.Collections.Generic.List[string]
    $candidates.Add('C:\Program Files\LLVM\bin\clang-cl.exe') | Out-Null
    # windows-latest does not set LLVM_DIR. Join-Path throws if Path is $null.
    if (-not [string]::IsNullOrWhiteSpace($env:LLVM_DIR)) {
        $candidates.Add((Join-Path $env:LLVM_DIR 'bin\clang-cl.exe')) | Out-Null
    }
    $clang = $null
    foreach ($c in $candidates) {
        if (Test-GorkFsPath $c) { $clang = $c; break }
    }
    if (-not $clang) {
        $cmd = Get-Command clang-cl.exe -ErrorAction SilentlyContinue
        if ($cmd -and -not [string]::IsNullOrWhiteSpace($cmd.Source)) { $clang = $cmd.Source }
    }
    if ([string]::IsNullOrWhiteSpace($clang)) {
        throw "clang-cl 20.1.8 is required but clang-cl.exe was not found."
    }
    $verLine = (& $clang --version 2>&1 | Select-Object -First 1).ToString()
    Write-Host "Using $clang :: $verLine"
    if ($verLine -notmatch '20\.1\.8') {
        throw "clang-cl must be pinned to 20.1.8 (Clang 21+ has a WebKit mangling regression). Found: $verLine"
    }
    return $clang
}

function Install-GperfIfMissing {
    if (Get-Command gperf.exe -ErrorAction SilentlyContinue) { return }
    Write-Host "gperf not on PATH; installing via Chocolatey"
    choco install -y --no-progress gperf
    $env:Path = [System.Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [System.Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not (Get-Command gperf.exe -ErrorAction SilentlyContinue)) {
        throw "gperf is required to build WebKit and could not be installed."
    }
}

function Invoke-Native {
    param([string]$File, [string[]]$ArgumentList, [string]$WorkingDirectory)
    Write-Host ("+ {0} {1}" -f $File, ($ArgumentList -join ' '))
    $p = Start-Process -FilePath $File -ArgumentList $ArgumentList -WorkingDirectory $WorkingDirectory -Wait -PassThru -NoNewWindow
    if ($p.ExitCode -ne 0) {
        throw "$File exited $($p.ExitCode)"
    }
}

$root = Get-GorkRepoRoot
if ([string]::IsNullOrWhiteSpace($root)) {
    throw 'Get-GorkRepoRoot returned an empty path.'
}
$pin = Get-GorkWebKitPin
$ref = Resolve-GorkWebKitRefToSha -RequestedRef $WebKitRef
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-GorkRequiredPath -Base $root -Child 'webkit-sdk-stage' -Name 'repo root'
}

$clang = Assert-ClangCl2018
Install-GperfIfMissing

# windows-latest currently ships MSVC STL that expects Clang 22+, while WebKit
# requires clang-cl 20.1.8. Allow the mismatch rather than silently switching
# to the VS-bundled Clang 22.
$env:CC = $clang
$env:CXX = $clang
$env:CFLAGS = "$($env:CFLAGS) -D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH"
$env:CXXFLAGS = "$($env:CXXFLAGS) -D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH"
$env:CL = "$($env:CL) /D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH"
$llvmBin = Split-Path -Parent $clang
if ([string]::IsNullOrWhiteSpace($llvmBin)) {
    throw "Unable to resolve the directory that contains clang-cl: $clang"
}
$env:Path = "$llvmBin;$env:Path"

$overlayPort = Join-GorkRequiredPath -Base $root -Child 'ports\webkit-win\portfile.cmake' -Name 'repo root'
$useOverlay = Test-GorkFsPath $overlayPort
Write-Host "WebKit ref: $ref"
Write-Host "Build path: $(if ($useOverlay) { 'vcpkg overlay ports/webkit-win' } else { 'direct upstream WebKit/WebKit + WebKitRequirements' })"

$buildRoot = 'C:\wkb'
New-Item -ItemType Directory -Force -Path $buildRoot | Out-Null
$env:WEBKIT_OUTPUTDIR = $buildRoot

if ($useOverlay) {
    $vcpkgRoot = $env:VCPKG_ROOT
    if ([string]::IsNullOrWhiteSpace($vcpkgRoot)) { $vcpkgRoot = 'C:\vcpkg' }
    $vcpkgExe = Join-GorkRequiredPath -Base $vcpkgRoot -Child 'vcpkg.exe' -Name 'VCPKG_ROOT'
    if (-not (Test-GorkFsPath $vcpkgExe)) {
        throw "vcpkg.exe not found at $vcpkgExe"
    }

    $manifest = Join-GorkRequiredPath -Base $root -Child 'vcpkg.json' -Name 'repo root'
    $portsDir = Join-GorkRequiredPath -Base $root -Child 'ports' -Name 'repo root'
    $installArgs = @('install', '--triplet', 'x64-windows', "--overlay-ports=$portsDir")
    $triplets = Join-GorkRequiredPath -Base $root -Child 'triplets' -Name 'repo root'
    if (Test-GorkFsPath $triplets) {
        $installArgs += "--overlay-triplets=$triplets"
    }
    if (-not (Test-GorkFsPath $manifest)) {
        $installArgs = @('install', 'webkit-win:x64-windows', "--overlay-ports=$portsDir")
        if (Test-GorkFsPath $triplets) { $installArgs += "--overlay-triplets=$triplets" }
    }
    Invoke-Native -File $vcpkgExe -ArgumentList $installArgs -WorkingDirectory $root

    $installed = Join-GorkRequiredPath -Base $root -Child 'vcpkg_installed\x64-windows' -Name 'repo root'
    if (-not (Test-GorkFsPath $installed)) {
        $installed = Join-GorkRequiredPath -Base $vcpkgRoot -Child 'installed\x64-windows' -Name 'VCPKG_ROOT'
    }
    $installedBin = Join-GorkRequiredPath -Base $installed -Child 'bin' -Name 'vcpkg installed tree'
    $installedWebKit2 = Join-GorkRequiredPath -Base $installed -Child 'bin\WebKit2.dll' -Name 'vcpkg installed tree'
    if (-not (Test-GorkFsPath $installedWebKit2) -and -not (Test-GorkFsPath $installedBin)) {
        throw "vcpkg overlay build did not produce an installed tree at $installed"
    }

    if (Test-GorkFsPath $OutDir) { Remove-Item -Recurse -Force $OutDir }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    foreach ($sub in @('include', 'lib', 'bin')) {
        $src = Join-GorkRequiredPath -Base $installed -Child $sub -Name 'vcpkg installed tree'
        if (Test-GorkFsPath $src) {
            Copy-Item -Recurse -Force $src (Join-GorkRequiredPath -Base $OutDir -Child $sub -Name 'OutDir')
        }
    }
    $shareRes = Join-GorkRequiredPath -Base $installed -Child 'share\webkit\WebKit.resources' -Name 'vcpkg installed tree'
    if (Test-GorkFsPath $shareRes) {
        $dstRes = Join-GorkRequiredPath -Base $OutDir -Child 'bin\WebKit.resources' -Name 'OutDir'
        Copy-Item -Recurse -Force $shareRes $dstRes
    }
}
else {
    $webkitSrc = 'C:\WebKit'
    if (Test-GorkFsPath $webkitSrc) { Remove-Item -Recurse -Force $webkitSrc }
    Write-Host "Shallow-fetching $($pin.webkit_repo) @ $ref"
    git clone --filter=blob:none --no-checkout $pin.webkit_repo $webkitSrc
    if ($LASTEXITCODE -ne 0) { throw "git clone WebKit failed" }
    git -C $webkitSrc fetch --depth 1 origin $ref
    if ($LASTEXITCODE -ne 0) { throw "git fetch WebKit ref $ref failed" }
    git -C $webkitSrc checkout --force FETCH_HEAD
    if ($LASTEXITCODE -ne 0) { throw "git checkout WebKit $ref failed" }

    $reqDir = 'C:\WebKitRequirements'
    if (-not (Test-GorkFsPath $reqDir)) {
        git clone --depth 1 $pin.webkit_requirements_repo $reqDir
        if ($LASTEXITCODE -ne 0) { throw "git clone WebKitRequirements failed" }
    }

    $vcpkgRoot = $env:VCPKG_ROOT
    if ([string]::IsNullOrWhiteSpace($vcpkgRoot)) { $vcpkgRoot = 'C:\vcpkg' }
    $toolchain = Join-GorkRequiredPath -Base $vcpkgRoot -Child 'scripts\buildsystems\vcpkg.cmake' -Name 'VCPKG_ROOT'
    if (-not (Test-GorkFsPath $toolchain)) {
        throw "vcpkg toolchain not found at $toolchain"
    }

    $cmakeArgs = @(
        '-S', $webkitSrc,
        '-B', $buildRoot,
        '-G', 'Ninja',
        '-DPORT=Win',
        '-DCMAKE_BUILD_TYPE=Release',
        "-DCMAKE_C_COMPILER=$clang",
        "-DCMAKE_CXX_COMPILER=$clang",
        "-DCMAKE_TOOLCHAIN_FILE=$toolchain",
        '-DVCPKG_TARGET_TRIPLET=x64-windows-webkit',
        "-DVCPKG_MANIFEST_FEATURES=$($pin.vcpkg_manifest_features)",
        '-DENABLE_EXPERIMENTAL_FEATURES=ON',
        '-DUSE_SKIA=ON',
        '-DENABLE_MINIBROWSER=ON',
        '-DCMAKE_NINJA_FORCE_RESPONSE_FILE=ON'
    )
    Invoke-Native -File 'cmake' -ArgumentList $cmakeArgs -WorkingDirectory $webkitSrc

    $ninjaArgs = @('-C', $buildRoot)
    $ninja = Start-Process -FilePath 'ninja' -ArgumentList $ninjaArgs -Wait -PassThru -NoNewWindow
    $webkit2Candidates = @(
        (Join-GorkRequiredPath -Base $buildRoot -Child 'bin\WebKit2.dll' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'Release\bin\WebKit2.dll' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'bin64\WebKit2.dll' -Name 'WEBKIT_OUTPUTDIR')
    )
    $webkit2 = $webkit2Candidates | Where-Object { Test-GorkFsPath $_ } | Select-Object -First 1
    if (-not $webkit2) {
        Write-Host "Primary ninja build did not produce WebKit2.dll (exit $($ninja.ExitCode)); retrying with ninja -k 0"
        $ninja2 = Start-Process -FilePath 'ninja' -ArgumentList @('-C', $buildRoot, '-k', '0') -Wait -PassThru -NoNewWindow
        $webkit2 = $webkit2Candidates | Where-Object { Test-GorkFsPath $_ } | Select-Object -First 1
        if (-not $webkit2) {
            throw "WebKit2.dll was not produced (ninja exit $($ninja.ExitCode)/$($ninja2.ExitCode))"
        }
    }

    $binDir = Split-Path -Parent $webkit2
    if ([string]::IsNullOrWhiteSpace($binDir)) {
        throw "Unable to resolve the directory that contains WebKit2.dll: $webkit2"
    }
    $binParent = Split-Path -Parent $binDir
    $libDirCandidates = @(
        (Join-GorkRequiredPath -Base $buildRoot -Child 'lib' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'Release\lib' -Name 'WEBKIT_OUTPUTDIR')
    )
    if (-not [string]::IsNullOrWhiteSpace($binParent)) {
        $libDirCandidates += (Join-Path $binParent 'lib')
    }
    $libDir = $libDirCandidates | Where-Object { Test-GorkFsPath $_ } | Select-Object -First 1

    if (Test-GorkFsPath $OutDir) { Remove-Item -Recurse -Force $OutDir }
    New-Item -ItemType Directory -Force -Path (Join-GorkRequiredPath -Base $OutDir -Child 'include' -Name 'OutDir') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-GorkRequiredPath -Base $OutDir -Child 'lib' -Name 'OutDir') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-GorkRequiredPath -Base $OutDir -Child 'bin' -Name 'OutDir') | Out-Null

    Copy-Item -Force (Join-Path $binDir '*') (Join-GorkRequiredPath -Base $OutDir -Child 'bin' -Name 'OutDir') -ErrorAction SilentlyContinue
    Get-ChildItem -LiteralPath $binDir -Directory | ForEach-Object {
        Copy-Item -Recurse -Force $_.FullName (Join-GorkRequiredPath -Base $OutDir -Child "bin\$($_.Name)" -Name 'OutDir')
    }
    if ($libDir) {
        Copy-Item -Force (Join-Path $libDir '*.lib') (Join-GorkRequiredPath -Base $OutDir -Child 'lib' -Name 'OutDir') -ErrorAction SilentlyContinue
    }

    $headerRoots = @(
        (Join-GorkRequiredPath -Base $buildRoot -Child 'WebKit\Headers' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'JavaScriptCore\Headers' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'WebCore\PrivateHeaders' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'WTF\Headers' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'bmalloc\Headers' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $webkitSrc -Child 'Source\WebKit\UIProcess\API\C' -Name 'WebKit source')
    )
    foreach ($hr in $headerRoots) {
        if (Test-GorkFsPath $hr) {
            Copy-Item -Recurse -Force (Join-Path $hr '*') (Join-GorkRequiredPath -Base $OutDir -Child 'include' -Name 'OutDir')
        }
    }
}

# Strip PDBs from the published SDK.
if (Test-GorkFsPath $OutDir) {
    Get-ChildItem -LiteralPath $OutDir -Recurse -Filter '*.pdb' -ErrorAction SilentlyContinue | Remove-Item -Force
}

# Clean intermediates to protect runner disk.
$cleanup = @(
    'C:\wkb',
    (Join-GorkRequiredPath -Base $root -Child 'vcpkg_installed' -Name 'repo root'),
    (Join-GorkRequiredPath -Base $root -Child 'buildtrees' -Name 'repo root'),
    'C:\vcpkg\buildtrees',
    'C:\vcpkg\packages'
)
foreach ($c in $cleanup) {
    if (Test-GorkFsPath $c) {
        Write-Host "Cleaning $c"
        Remove-Item -Recurse -Force $c -ErrorAction SilentlyContinue
    }
}

$stagedWebKit2 = Join-GorkRequiredPath -Base $OutDir -Child 'bin\WebKit2.dll' -Name 'OutDir'
if (-not (Test-GorkFsPath $stagedWebKit2)) {
    throw "Staged SDK is missing bin\WebKit2.dll"
}

Write-GorkOutput -Name 'sdk_stage' -Value $OutDir
Write-Host "WebKit SDK staged at $OutDir"
exit 0
