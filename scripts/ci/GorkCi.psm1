# Shared helpers for Gork Browser Windows CI / QA plumbing.
# Keep this module free of browser application logic.

Set-StrictMode -Version Latest

$script:GorkExitPass = 0
$script:GorkExitAssert = 1
$script:GorkExitInfra = 2
$script:GorkExitCrash = 3
$script:GorkExitTelemetry = 4
$script:GorkExitRam = 5

function Get-GorkRepoRoot {
    if (-not [string]::IsNullOrWhiteSpace($env:GITHUB_WORKSPACE) -and (Test-Path -LiteralPath $env:GITHUB_WORKSPACE)) {
        return (Resolve-Path -LiteralPath $env:GITHUB_WORKSPACE).Path
    }
    $here = $PSScriptRoot
    if ([string]::IsNullOrWhiteSpace($here)) {
        throw 'Cannot resolve Gork repo root: GITHUB_WORKSPACE is unset or missing, and PSScriptRoot is empty.'
    }
    $repoRoot = Join-Path $here '..\..'
    if (-not (Test-Path -LiteralPath $repoRoot)) {
        throw "Cannot resolve Gork repo root from '$here'."
    }
    return (Resolve-Path -LiteralPath $repoRoot).Path
}

function Write-GorkStepSummary {
    param(
        [Parameter(Mandatory = $true)][string]$Markdown
    )
    if ($env:GITHUB_STEP_SUMMARY) {
        Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value $Markdown -Encoding utf8
    }
    Write-Host $Markdown
}

function Write-GorkOutput {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][AllowEmptyString()][string]$Value
    )
    if ($env:GITHUB_OUTPUT) {
        Add-Content -Path $env:GITHUB_OUTPUT -Value "$Name=$Value" -Encoding utf8
    }
    Write-Host "output $Name=$Value"
}

function Test-GorkTruthy {
    param([AllowNull()][string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) { return $false }
    switch -Regex ($Value.Trim().ToLowerInvariant()) {
        '^(1|true|yes|on)$' { return $true }
        default { return $false }
    }
}

function Get-GorkSha256File {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Get-FileHash -Algorithm SHA256 -Path $Path).Hash.ToLowerInvariant()
}

function Get-GorkSha256Text {
    param([Parameter(Mandatory = $true)][AllowEmptyString()][string]$Text)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($Text)
        return ([BitConverter]::ToString($sha.ComputeHash($bytes)) -replace '-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function Get-GorkWebKitPin {
    $root = Get-GorkRepoRoot
    if ([string]::IsNullOrWhiteSpace($root)) {
        throw 'Get-GorkRepoRoot returned an empty path; cannot locate webkit-sdk-pin.json.'
    }
    $pinPath = Join-Path $root 'scripts\ci\webkit-sdk-pin.json'
    if (-not (Test-Path -LiteralPath $pinPath)) {
        throw "Missing pin file: $pinPath"
    }
    return (Get-Content -Raw -Path $pinPath | ConvertFrom-Json)
}

function Resolve-GorkWebKitRef {
    param([string]$RequestedRef)

    $root = Get-GorkRepoRoot
    if ([string]::IsNullOrWhiteSpace($root)) {
        throw 'Get-GorkRepoRoot returned an empty path; cannot resolve WebKit ref.'
    }
    $pin = Get-GorkWebKitPin
    $overlayRefFile = Join-Path $root 'ports\webkit-win\WEBKIT_REF'

    if (-not [string]::IsNullOrWhiteSpace($RequestedRef)) {
        return $RequestedRef.Trim()
    }
    if (Test-Path $overlayRefFile) {
        $fromPort = (Get-Content -Raw -Path $overlayRefFile).Trim()
        if ($fromPort) { return $fromPort }
    }
    return [string]$pin.webkit_ref
}

function Resolve-GorkWebKitRefToSha {
    param([string]$RequestedRef)
    $pin = Get-GorkWebKitPin
    $ref = Resolve-GorkWebKitRef -RequestedRef $RequestedRef
    if ($ref -match '^[0-9a-fA-F]{40}$') {
        return $ref.ToLowerInvariant()
    }
    $repo = [string]$pin.webkit_repo
    Write-Host "Resolving $ref against $repo"
    $listed = git ls-remote $repo $ref "refs/heads/$ref" "refs/tags/$ref" "refs/tags/$ref^{}"
    $sha = $null
    foreach ($line in @($listed)) {
        if ("$line" -match '^([0-9a-fA-F]{40})\s+') {
            $sha = $Matches[1].ToLowerInvariant()
        }
    }
    if (-not $sha) {
        throw "Unable to resolve WebKit ref '$ref' via git ls-remote"
    }
    return $sha
}

function Get-GorkMsvcVersion {
    $programFilesX86 = ${env:ProgramFiles(x86)}
    if ([string]::IsNullOrWhiteSpace($programFilesX86)) {
        $programFilesX86 = $env:ProgramFiles
    }
    if ([string]::IsNullOrWhiteSpace($programFilesX86)) {
        if ($env:VCToolsVersion) { return $env:VCToolsVersion }
        return 'unknown-msvc'
    }
    $vswhere = Join-Path $programFilesX86 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere)) {
        if ($env:VCToolsVersion) { return $env:VCToolsVersion }
        return 'unknown-msvc'
    }
    $install = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $install) {
        if ($env:VCToolsVersion) { return $env:VCToolsVersion }
        return 'unknown-msvc'
    }
    $msvcRoot = Join-Path $install 'VC\Tools\MSVC'
    if (Test-Path $msvcRoot) {
        $latest = Get-ChildItem $msvcRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($latest) { return $latest.Name }
    }
    if ($env:VCToolsVersion) { return $env:VCToolsVersion }
    return 'unknown-msvc'
}

function Get-GorkEnableContentExtensions {
    $pin = Get-GorkWebKitPin
    $prop = $pin.PSObject.Properties['enable_content_extensions']
    if (-not $prop) { return $false }
    if ($prop.Value -is [bool]) { return [bool]$prop.Value }
    return (Test-GorkTruthy ([string]$prop.Value))
}

function Get-GorkPortManifestHash {
    $root = Get-GorkRepoRoot
    $parts = New-Object System.Collections.Generic.List[string]
    $candidates = @(
        'ports\webkit-win',
        'triplets',
        'vcpkg.json',
        'vcpkg-configuration.json',
        'vcpkg-tools.json'
    )
    $found = $false
    foreach ($rel in $candidates) {
        $path = Join-Path $root $rel
        if (-not (Test-Path $path)) { continue }
        $found = $true
        if (Test-Path $path -PathType Container) {
            Get-ChildItem -Path $path -Recurse -File | Sort-Object FullName | ForEach-Object {
                $relFile = $_.FullName.Substring($root.Length).TrimStart('\', '/')
                $parts.Add("$relFile=$(Get-GorkSha256File $_.FullName)")
            }
        }
        else {
            $parts.Add("$rel=$(Get-GorkSha256File $path)")
        }
    }
    if (-not $found) {
        return 'direct-upstream'
    }
    return (Get-GorkSha256Text ($parts -join "`n")).Substring(0, 16)
}

function Get-GorkSha256NormalizedFile {
    param([Parameter(Mandatory = $true)][string]$Path)
    # Hash LF-normalized UTF-8 so Windows CRLF checkouts produce the same
    # patches/webkit digest as Linux and as a raw LF blob.
    $raw = [System.IO.File]::ReadAllBytes($Path)
    $text = [System.Text.Encoding]::UTF8.GetString($raw)
    $normalized = $text -replace "`r`n", "`n" -replace "`r", "`n"
    return (Get-GorkSha256Text $normalized)
}

function Get-GorkWebKitPatchHash {
    $root = Get-GorkRepoRoot
    $patchDir = Join-Path $root 'patches\webkit'
    if (-not (Test-Path -LiteralPath $patchDir)) {
        return 'none'
    }
    $files = @(Get-ChildItem -LiteralPath $patchDir -Recurse -File | Sort-Object FullName)
    if ($files.Count -eq 0) {
        return 'none'
    }
    $parts = New-Object System.Collections.Generic.List[string]
    foreach ($file in $files) {
        $relFile = $file.FullName.Substring($root.Length).TrimStart('\', '/').Replace('\', '/')
        $parts.Add("$relFile=$(Get-GorkSha256NormalizedFile $file.FullName)")
    }
    return (Get-GorkSha256Text ($parts -join "`n")).Substring(0, 16)
}

function Get-GorkWebKitSdkKey {
    param(
        [Parameter(Mandatory = $true)][string]$WebKitRef,
        [string]$MsvcVersion,
        [string]$ClangClVersion = '20.1.8'
    )
    if ([string]::IsNullOrWhiteSpace($MsvcVersion)) {
        $MsvcVersion = Get-GorkMsvcVersion
    }
    $portHash = Get-GorkPortManifestHash
    # webkit-sdk-pin.json is not hashed by Get-GorkPortManifestHash (direct
    # upstream builds hash nothing under ports/). Include the content-extensions
    # flag so ENABLE_CONTENT_EXTENSIONS=ON produces a distinct SDK key/tag.
    $contentExtensions = if (Get-GorkEnableContentExtensions) { 'true' } else { 'false' }
    $pin = Get-GorkWebKitPin
    $compileFix = ''
    $compileFixProp = $pin.PSObject.Properties['windows_content_extensions_compile_fix']
    if ($compileFixProp -and -not [string]::IsNullOrWhiteSpace([string]$compileFixProp.Value)) {
        $compileFix = [string]$compileFixProp.Value
    }
    $cacCompileFix = ''
    $cacCompileFixProp = $pin.PSObject.Properties['windows_cac_mtls_compile_fix']
    if ($cacCompileFixProp -and -not [string]::IsNullOrWhiteSpace([string]$cacCompileFixProp.Value)) {
        $cacCompileFix = [string]$cacCompileFixProp.Value
    }
    # Hash patches/webkit so applying the Windows CAC/mTLS patch publishes a
    # new SDK instead of reusing the unpatched e95ddcc346e6 release.
    $patchHash = Get-GorkWebKitPatchHash
    $material = @(
        "webkit_ref=$WebKitRef"
        "msvc=$MsvcVersion"
        "clang_cl=$ClangClVersion"
        "port=Win"
        "config=Release"
        "triplet=x64-windows-webkit"
        "manifest=$portHash"
        "enable_content_extensions=$contentExtensions"
        "windows_content_extensions_compile_fix=$compileFix"
        "windows_cac_mtls_compile_fix=$cacCompileFix"
        "webkit_patches=$patchHash"
    ) -join "`n"
    $digest = Get-GorkSha256Text $material
    $shortRef = if ($WebKitRef.Length -ge 12) { $WebKitRef.Substring(0, 12) } else { $WebKitRef }
    $msvcSafe = ($MsvcVersion -replace '[^0-9A-Za-z\.]', '')
    $clangSafe = ($ClangClVersion -replace '[^0-9A-Za-z\.]', '')
    return [pscustomobject]@{
        Key           = "wk-$shortRef-msvc$msvcSafe-clang$clangSafe-$($digest.Substring(0, 12))"
        Digest        = $digest
        WebKitRef     = $WebKitRef
        MsvcVersion   = $MsvcVersion
        ClangCl       = $ClangClVersion
        ManifestHash  = $portHash
        EnableContentExtensions = $contentExtensions
        PatchHash     = $patchHash
        Material      = $material
        ReleaseTag    = $null
        AssetName     = $null
    }
}

function Complete-GorkWebKitSdkKey {
    param([Parameter(Mandatory = $true)]$KeyInfo)
    $KeyInfo.ReleaseTag = "webkit-sdk-$($KeyInfo.Key)"
    $KeyInfo.AssetName = "webkit-sdk-win-x64-$($KeyInfo.Key).zip"
    return $KeyInfo
}

function Get-GorkQaArtifactRoot {
    param([string]$Root)
    if ([string]::IsNullOrWhiteSpace($Root)) {
        $Root = Join-Path (Get-GorkRepoRoot) 'qa-artifacts'
    }
    return $Root
}

function Initialize-GorkQaArtifacts {
    param([string]$Root)
    $Root = Get-GorkQaArtifactRoot -Root $Root
    $dirs = @(
        $Root,
        (Join-Path $Root 'screenshots'),
        (Join-Path $Root 'screenshots\diffs'),
        (Join-Path $Root 'network-audit'),
        (Join-Path $Root 'crash-dumps'),
        (Join-Path $Root 'logs'),
        (Join-Path $Root 'results'),
        (Join-Path $Root 'feedback-mock'),
        (Join-Path $Root 'feedback-mock\attachments'),
        (Join-Path $Root 'tier-b')
    )
    foreach ($d in $dirs) {
        New-Item -ItemType Directory -Force -Path $d | Out-Null
    }

    $baselineSrc = Join-Path (Get-GorkRepoRoot) 'qa\ram-baseline.json'
    $baselineDst = Join-Path $Root 'ram-baseline.json'
    if (Test-Path $baselineSrc) {
        Copy-Item -Force $baselineSrc $baselineDst
    }
    else {
        '{"mode":"record_only","checkpoints":{}}' | Set-Content -Path $baselineDst -Encoding utf8
    }

    $requests = Join-Path $Root 'feedback-mock\requests.json'
    if (-not (Test-Path $requests)) {
        '[]' | Set-Content -Path $requests -Encoding utf8
    }
    return $Root
}

function Get-GorkRamBaseline {
    $path = Join-Path (Get-GorkRepoRoot) 'qa\ram-baseline.json'
    if (-not (Test-Path $path)) {
        return [pscustomobject]@{ mode = 'record_only'; checkpoints = [pscustomobject]@{} }
    }
    return (Get-Content -Raw -Path $path | ConvertFrom-Json)
}

function Test-GorkRamBaselineReady {
    $baseline = Get-GorkRamBaseline
    if ($baseline.mode -eq 'record_only') { return $false }
    if (-not $baseline.checkpoints) { return $false }
    $names = @($baseline.checkpoints.PSObject.Properties.Name)
    return ($names.Count -gt 0)
}

function Write-GorkQaSummary {
    param(
        [Parameter(Mandatory = $true)][string]$ArtifactRoot,
        [Parameter(Mandatory = $true)][hashtable]$Summary
    )
    $path = Join-Path $ArtifactRoot 'summary.json'
    ($Summary | ConvertTo-Json -Depth 8) | Set-Content -Path $path -Encoding utf8
}

function Write-GorkHarnessLog {
    param(
        [Parameter(Mandatory = $true)][string]$ArtifactRoot,
        [Parameter(Mandatory = $true)][string]$Message
    )
    $line = '{0} {1}' -f (Get-Date).ToString('o'), $Message
    Add-Content -Path (Join-Path $ArtifactRoot 'logs\harness.log') -Value $line -Encoding utf8
    Write-Host $line
}

function Find-GorkBrowserExe {
    param([Parameter(Mandatory = $true)][string]$PackageRoot)
    $direct = Join-Path $PackageRoot 'gork-browser.exe'
    if (Test-Path $direct) { return (Resolve-Path $direct).Path }
    $found = Get-ChildItem -Path $PackageRoot -Recurse -Filter 'gork-browser.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($found) { return $found.FullName }
    return $null
}

function Get-GorkForbiddenEngineNames {
    return @('libcef.dll', 'OrionEngineB.dll', 'chrome_elf.dll')
}

Export-ModuleMember -Function @(
    'Get-GorkRepoRoot',
    'Write-GorkStepSummary',
    'Write-GorkOutput',
    'Test-GorkTruthy',
    'Get-GorkSha256File',
    'Get-GorkSha256NormalizedFile',
    'Get-GorkSha256Text',
    'Get-GorkWebKitPin',
    'Resolve-GorkWebKitRef',
    'Resolve-GorkWebKitRefToSha',
    'Get-GorkMsvcVersion',
    'Get-GorkEnableContentExtensions',
    'Get-GorkPortManifestHash',
    'Get-GorkWebKitPatchHash',
    'Get-GorkWebKitSdkKey',
    'Complete-GorkWebKitSdkKey',
    'Get-GorkQaArtifactRoot',
    'Initialize-GorkQaArtifacts',
    'Get-GorkRamBaseline',
    'Test-GorkRamBaselineReady',
    'Write-GorkQaSummary',
    'Write-GorkHarnessLog',
    'Find-GorkBrowserExe',
    'Get-GorkForbiddenEngineNames'
)
