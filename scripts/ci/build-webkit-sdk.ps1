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

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

function Assert-ClangCl2018 {
    $candidates = @(
        'C:\Program Files\LLVM\bin\clang-cl.exe',
        (Join-Path $env:LLVM_DIR 'bin\clang-cl.exe')
    )
    $clang = $null
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) { $clang = $c; break }
    }
    if (-not $clang) {
        $cmd = Get-Command clang-cl.exe -ErrorAction SilentlyContinue
        if ($cmd) { $clang = $cmd.Source }
    }
    if (-not $clang) {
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
$pin = Get-GorkWebKitPin
$ref = Resolve-GorkWebKitRefToSha -RequestedRef $WebKitRef
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $root 'webkit-sdk-stage'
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
$env:Path = "$llvmBin;$env:Path"

$overlayPort = Join-Path $root 'ports\webkit-win\portfile.cmake'
$useOverlay = Test-Path $overlayPort
Write-Host "WebKit ref: $ref"
Write-Host "Build path: $(if ($useOverlay) { 'vcpkg overlay ports/webkit-win' } else { 'direct upstream WebKit/WebKit + WebKitRequirements' })"

$buildRoot = 'C:\wkb'
New-Item -ItemType Directory -Force -Path $buildRoot | Out-Null
$env:WEBKIT_OUTPUTDIR = $buildRoot

if ($useOverlay) {
    $vcpkgRoot = $env:VCPKG_ROOT
    if (-not $vcpkgRoot) { $vcpkgRoot = 'C:\vcpkg' }
    $vcpkgExe = Join-Path $vcpkgRoot 'vcpkg.exe'
    if (-not (Test-Path $vcpkgExe)) {
        throw "vcpkg.exe not found at $vcpkgExe"
    }

    $manifest = Join-Path $root 'vcpkg.json'
    $installArgs = @('install', '--triplet', 'x64-windows', "--overlay-ports=$(Join-Path $root 'ports')")
    $triplets = Join-Path $root 'triplets'
    if (Test-Path $triplets) {
        $installArgs += "--overlay-triplets=$triplets"
    }
    if (-not (Test-Path $manifest)) {
        $installArgs = @('install', 'webkit-win:x64-windows', "--overlay-ports=$(Join-Path $root 'ports')")
        if (Test-Path $triplets) { $installArgs += "--overlay-triplets=$triplets" }
    }
    Invoke-Native -File $vcpkgExe -ArgumentList $installArgs -WorkingDirectory $root

    $installed = Join-Path $root 'vcpkg_installed\x64-windows'
    if (-not (Test-Path $installed)) {
        $installed = Join-Path $vcpkgRoot 'installed\x64-windows'
    }
    if (-not (Test-Path (Join-Path $installed 'bin\WebKit2.dll')) -and -not (Test-Path (Join-Path $installed 'bin'))) {
        throw "vcpkg overlay build did not produce an installed tree at $installed"
    }

    if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    foreach ($sub in @('include', 'lib', 'bin')) {
        $src = Join-Path $installed $sub
        if (Test-Path $src) {
            Copy-Item -Recurse -Force $src (Join-Path $OutDir $sub)
        }
    }
    $shareRes = Join-Path $installed 'share\webkit\WebKit.resources'
    if (Test-Path $shareRes) {
        $dstRes = Join-Path $OutDir 'bin\WebKit.resources'
        Copy-Item -Recurse -Force $shareRes $dstRes
    }
}
else {
    $webkitSrc = 'C:\WebKit'
    if (Test-Path $webkitSrc) { Remove-Item -Recurse -Force $webkitSrc }
    Write-Host "Shallow-fetching $($pin.webkit_repo) @ $ref"
    git clone --filter=blob:none --no-checkout $pin.webkit_repo $webkitSrc
    if ($LASTEXITCODE -ne 0) { throw "git clone WebKit failed" }
    git -C $webkitSrc fetch --depth 1 origin $ref
    if ($LASTEXITCODE -ne 0) { throw "git fetch WebKit ref $ref failed" }
    git -C $webkitSrc checkout --force FETCH_HEAD
    if ($LASTEXITCODE -ne 0) { throw "git checkout WebKit $ref failed" }

    $reqDir = 'C:\WebKitRequirements'
    if (-not (Test-Path $reqDir)) {
        git clone --depth 1 $pin.webkit_requirements_repo $reqDir
        if ($LASTEXITCODE -ne 0) { throw "git clone WebKitRequirements failed" }
    }

    $vcpkgRoot = $env:VCPKG_ROOT
    if (-not $vcpkgRoot) { $vcpkgRoot = 'C:\vcpkg' }
    $toolchain = Join-Path $vcpkgRoot 'scripts\buildsystems\vcpkg.cmake'
    if (-not (Test-Path $toolchain)) {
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
        (Join-Path $buildRoot 'bin\WebKit2.dll'),
        (Join-Path $buildRoot 'Release\bin\WebKit2.dll'),
        (Join-Path $buildRoot 'bin64\WebKit2.dll')
    )
    $webkit2 = $webkit2Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $webkit2) {
        Write-Host "Primary ninja build did not produce WebKit2.dll (exit $($ninja.ExitCode)); retrying with ninja -k 0"
        $ninja2 = Start-Process -FilePath 'ninja' -ArgumentList @('-C', $buildRoot, '-k', '0') -Wait -PassThru -NoNewWindow
        $webkit2 = $webkit2Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
        if (-not $webkit2) {
            throw "WebKit2.dll was not produced (ninja exit $($ninja.ExitCode)/$($ninja2.ExitCode))"
        }
    }

    $binDir = Split-Path -Parent $webkit2
    $libDirCandidates = @(
        (Join-Path $buildRoot 'lib'),
        (Join-Path $buildRoot 'Release\lib'),
        (Join-Path (Split-Path -Parent $binDir) 'lib')
    )
    $libDir = $libDirCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1

    if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
    New-Item -ItemType Directory -Force -Path (Join-Path $OutDir 'include') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $OutDir 'lib') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $OutDir 'bin') | Out-Null

    Copy-Item -Force (Join-Path $binDir '*') (Join-Path $OutDir 'bin') -ErrorAction SilentlyContinue
    Get-ChildItem $binDir -Directory | ForEach-Object {
        Copy-Item -Recurse -Force $_.FullName (Join-Path $OutDir "bin\$($_.Name)")
    }
    if ($libDir) {
        Copy-Item -Force (Join-Path $libDir '*.lib') (Join-Path $OutDir 'lib') -ErrorAction SilentlyContinue
    }

    $headerRoots = @(
        (Join-Path $buildRoot 'WebKit\Headers'),
        (Join-Path $buildRoot 'JavaScriptCore\Headers'),
        (Join-Path $buildRoot 'WebCore\PrivateHeaders'),
        (Join-Path $buildRoot 'WTF\Headers'),
        (Join-Path $buildRoot 'bmalloc\Headers'),
        (Join-Path $webkitSrc 'Source\WebKit\UIProcess\API\C')
    )
    foreach ($hr in $headerRoots) {
        if (Test-Path $hr) {
            Copy-Item -Recurse -Force (Join-Path $hr '*') (Join-Path $OutDir 'include')
        }
    }
}

# Strip PDBs from the published SDK.
Get-ChildItem -Path $OutDir -Recurse -Filter '*.pdb' -ErrorAction SilentlyContinue | Remove-Item -Force

# Clean intermediates to protect runner disk.
$cleanup = @(
    'C:\wkb',
    (Join-Path $root 'vcpkg_installed'),
    (Join-Path $root 'buildtrees'),
    'C:\vcpkg\buildtrees',
    'C:\vcpkg\packages'
)
foreach ($c in $cleanup) {
    if (Test-Path $c) {
        Write-Host "Cleaning $c"
        Remove-Item -Recurse -Force $c -ErrorAction SilentlyContinue
    }
}

if (-not (Test-Path (Join-Path $OutDir 'bin\WebKit2.dll'))) {
    throw "Staged SDK is missing bin\WebKit2.dll"
}

Write-GorkOutput -Name 'sdk_stage' -Value $OutDir
Write-Host "WebKit SDK staged at $OutDir"
exit 0
