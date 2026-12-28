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

function Update-GorkProcessPath {
    # Keep the current process PATH (msvc-dev-cmd, GITHUB_PATH, LLVM) and append
    # Machine/User so Chocolatey shims become visible without dropping Ninja.
    $machine = [System.Environment]::GetEnvironmentVariable('Path', 'Machine')
    $user = [System.Environment]::GetEnvironmentVariable('Path', 'User')
    $parts = @($env:Path, $machine, $user) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
    $env:Path = ($parts -join ';')
}

function Install-GperfIfMissing {
    if (Get-Command gperf.exe -ErrorAction SilentlyContinue) { return }
    Write-Host "gperf not on PATH; installing via Chocolatey"
    choco install -y --no-progress gperf
    if ($LASTEXITCODE -ne 0) {
        throw "choco install gperf failed with exit $LASTEXITCODE"
    }
    Update-GorkProcessPath
    if (-not (Get-Command gperf.exe -ErrorAction SilentlyContinue)) {
        throw "gperf is required to build WebKit and could not be installed."
    }
}

function ConvertTo-GorkCMakePath {
    param([Parameter(Mandatory = $true)][string]$Path)
    return ($Path -replace '\\', '/')
}

function Write-GorkDiskFree {
    param([Parameter(Mandatory = $true)][string]$Stage)
    Write-Host "=== Disk free ($Stage) ==="
    foreach ($letter in @('C', 'D')) {
        $drive = Get-PSDrive -Name $letter -ErrorAction SilentlyContinue
        if (-not $drive) {
            Write-Host ("{0}: not present" -f $letter)
            continue
        }
        $freeGb = [math]::Round(($drive.Free / 1GB), 2)
        $usedGb = [math]::Round(($drive.Used / 1GB), 2)
        Write-Host ("{0}: free={1} GiB used={2} GiB" -f $letter, $freeGb, $usedGb)
    }
}

function Get-GorkWebKitDriveRoot {
    if (Test-GorkFsPath 'D:\') { return 'D:\' }
    return 'C:\'
}

function ConvertTo-GorkNativeArgumentLog {
    param([AllowEmptyString()][string]$Argument)
    if ($null -eq $Argument) { return '""' }
    if ($Argument -notmatch '[\s"]') { return $Argument }
    return ('"{0}"' -f ($Argument -replace '"', '\"'))
}

function Resolve-GorkNativeCommand {
    param([Parameter(Mandatory = $true)][string]$File)
    if (Test-GorkFsPath $File) {
        return (Resolve-Path -LiteralPath $File).Path
    }
    $cmd = Get-Command $File -ErrorAction SilentlyContinue
    if ($cmd -and -not [string]::IsNullOrWhiteSpace($cmd.Source)) {
        return $cmd.Source
    }
    throw "Unable to resolve native command: $File"
}

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$File,
        [string[]]$ArgumentList = @(),
        [string]$WorkingDirectory,
        [switch]$AllowFailure
    )
    $resolved = Resolve-GorkNativeCommand -File $File
    $loggedArgs = @($ArgumentList | ForEach-Object { ConvertTo-GorkNativeArgumentLog $_ })
    Write-Host ("+ {0} {1}" -f (ConvertTo-GorkNativeArgumentLog $resolved), ($loggedArgs -join ' '))

    # Direct invocation preserves arguments that contain spaces. Start-Process
    # -ArgumentList joins tokens with spaces and does not quote them, which
    # split C:\Program Files\... compiler and vcpkg toolchain paths on Windows.
    # Native non-zero exits are not terminating errors unless
    # $PSNativeCommandUseErrorActionPreference is $true (PowerShell 7.3+), so
    # always inspect $LASTEXITCODE. Disable that preference around the call so
    # AllowFailure retries can observe the real exit code.
    $prevNativeErrorPref = $null
    $nativePrefVar = Get-Variable -Name PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue
    if ($nativePrefVar) {
        $prevNativeErrorPref = [bool]$nativePrefVar.Value
        $PSNativeCommandUseErrorActionPreference = $false
    }

    $pushed = $false
    try {
        if (-not [string]::IsNullOrWhiteSpace($WorkingDirectory)) {
            Push-Location -LiteralPath $WorkingDirectory
            $pushed = $true
        }
        # Stream native stdout to the host so callers can capture a clean
        # integer exit code. Without Out-Host, cmake/ninja output becomes part
        # of this function's success stream and `$null = Invoke-Native` hides it.
        & $resolved @ArgumentList | Out-Host
        $code = $LASTEXITCODE
        if ($null -eq $code) { $code = 0 }
        $code = [int]$code
        if ($code -ne 0 -and -not $AllowFailure) {
            throw "$File exited $code"
        }
        return $code
    }
    finally {
        if ($pushed) { Pop-Location }
        if ($null -ne $prevNativeErrorPref) {
            $PSNativeCommandUseErrorActionPreference = $prevNativeErrorPref
        }
    }
}

function Get-GorkCxxFunctionBody {
    param(
        [Parameter(Mandatory = $true)][string]$SourceText,
        [Parameter(Mandatory = $true)][string]$FunctionName
    )
    $pattern = [regex]::Escape($FunctionName) + '\s*\('
    $match = [regex]::Match($SourceText, $pattern)
    if (-not $match.Success) { return $null }
    $brace = $SourceText.IndexOf('{', $match.Index)
    if ($brace -lt 0) { return $null }
    $depth = 0
    for ($i = $brace; $i -lt $SourceText.Length; $i++) {
        $ch = $SourceText[$i]
        if ($ch -eq '{') { $depth++ }
        elseif ($ch -eq '}') {
            $depth--
            if ($depth -eq 0) {
                return $SourceText.Substring($brace, $i - $brace + 1)
            }
        }
    }
    return $null
}

function Assert-GorkContentExtensionsSource {
    param([Parameter(Mandatory = $true)][string]$WebKitSrc)
    $storePath = Join-Path $WebKitSrc 'Source\WebKit\UIProcess\API\C\WKUserContentExtensionStoreRef.cpp'
    $controllerPath = Join-Path $WebKitSrc 'Source\WebKit\UIProcess\API\C\WKUserContentControllerRef.cpp'
    foreach ($path in @($storePath, $controllerPath)) {
        if (-not (Test-GorkFsPath $path)) {
            throw "Pinned WebKit source is missing $path; cannot confirm CONTENT_EXTENSIONS C API guards."
        }
    }

    $storeText = Get-Content -Raw -LiteralPath $storePath
    $controllerText = Get-Content -Raw -LiteralPath $controllerPath
    $checks = @(
        @{
            Name = 'WKUserContentExtensionStoreCompile'
            Path = $storePath
            Text = $storeText
            RealToken = 'compileContentRuleList'
            RequireEnableGuard = $true
        },
        @{
            Name = 'WKUserContentControllerAddUserContentFilter'
            Path = $controllerPath
            Text = $controllerText
            RealToken = 'addContentRuleList'
            RequireEnableGuard = $true
        },
        @{
            Name = 'WKUserContentControllerAddUserScript'
            Path = $controllerPath
            Text = $controllerText
            RealToken = 'addUserScript'
            RequireEnableGuard = $false
        }
    )

    Write-Host "=== CONTENT_EXTENSIONS source guards ($WebKitSrc) ==="
    foreach ($check in $checks) {
        $body = Get-GorkCxxFunctionBody -SourceText $check.Text -FunctionName $check.Name
        if ([string]::IsNullOrWhiteSpace($body)) {
            throw "$($check.Name) was not found in $($check.Path)"
        }
        $hasGuard = $body -match 'ENABLE\s*\(\s*CONTENT_EXTENSIONS\s*\)'
        $hasReal = $body -match [regex]::Escape($check.RealToken)
        $stubOnly = (-not $hasReal) -and (
            $body -match 'UNUSED_PARAM' -or
            $body -match 'return nullptr' -or
            $body -match 'CompileFailed'
        )
        Write-Host ("{0}: enable_guard={1} real_impl={2} ({3})" -f $check.Name, $hasGuard, $hasReal, $check.RealToken)
        if ($check.RequireEnableGuard -and -not $hasGuard) {
            throw "$($check.Name) is not guarded by #if ENABLE(CONTENT_EXTENSIONS) in $($check.Path)"
        }
        if (-not $hasReal -or $stubOnly) {
            throw "$($check.Name) looks unconditionally stubbed in $($check.Path); expected a real implementation when ENABLE_CONTENT_EXTENSIONS=ON"
        }
        if ($hasGuard) {
            Write-Host ("  confirmed {0} is compiled from the ENABLE(CONTENT_EXTENSIONS) branch" -f $check.Name)
        }
        else {
            Write-Host ("  confirmed {0} is a real implementation (not stubbed); this WebKit revision does not wrap it in ENABLE(CONTENT_EXTENSIONS)" -f $check.Name)
        }
    }
}

function Repair-GorkWindowsContentExtensionsCompile {
    param([Parameter(Mandatory = $true)][string]$WebKitSrc)
    # Windows PORT=Win uses USE(CURL), so NetworkCache::Data has both
    # Data(Vector<uint8_t>&&) and Data(Variant<...>&&). After Latin1Character
    # became distinct from uint8_t, Data(sourceJSON.span8()) is ambiguous.
    # The 16-bit path already uses asBytes(); apply the same conversion.
    # Also provide ContentRuleListStore::defaultStorePath(), which Cocoa/GLib
    # implement in platform files that PORT=Win does not compile.
    $path = Join-Path $WebKitSrc 'Source\WebKit\UIProcess\API\APIContentRuleListStore.cpp'
    if (-not (Test-GorkFsPath $path)) {
        throw "Pinned WebKit source is missing $path; cannot apply the Windows CONTENT_EXTENSIONS compile fix."
    }
    $text = [System.IO.File]::ReadAllText($path)
    $changed = $false

    $old = 'writeToFile(WebKit::NetworkCache::Data(sourceJSON.span8()));'
    $new = 'writeToFile(WebKit::NetworkCache::Data(asBytes(sourceJSON.span8())));'
    if ($text.Contains($new)) {
        Write-Host "Windows CONTENT_EXTENSIONS asBytes(span8()) fix already present in $path"
    }
    elseif ($text.Contains($old)) {
        $text = $text.Replace($old, $new)
        $changed = $true
        Write-Host "Applied Windows CONTENT_EXTENSIONS compile fix: Data(sourceJSON.span8()) -> Data(asBytes(sourceJSON.span8()))"
    }
    else {
        throw "Expected Windows CONTENT_EXTENSIONS compile site not found in $path"
    }

    if ($text -notmatch '#include\s*<wtf/FileSystem\.h>') {
        $text = $text.Replace("#include `"config.h`"`r`n", "#include `"config.h`"`r`n#include <wtf/FileSystem.h>`r`n")
        if ($text -notmatch '#include\s*<wtf/FileSystem\.h>') {
            $text = $text.Replace("#include `"config.h`"`n", "#include `"config.h`"`n#include <wtf/FileSystem.h>`n")
        }
        if ($text -notmatch '#include\s*<wtf/FileSystem\.h>') {
            throw "Unable to add wtf/FileSystem.h include to $path"
        }
        $changed = $true
    }

    $defaultStoreMarker = 'ContentRuleListStore::defaultStorePath()'
    if ($text.Contains($defaultStoreMarker)) {
        Write-Host "Windows CONTENT_EXTENSIONS defaultStorePath() already present in $path"
    }
    else {
        $impl = @'

WTF::String ContentRuleListStore::defaultStorePath()
{
    auto directory = FileSystem::pathByAppendingComponent(FileSystem::localUserSpecificStorageDirectory(), "ContentRuleLists"_s);
    FileSystem::makeAllDirectories(directory.get());
    return directory;
}

'@
        $needle = "} // namespace API"
        $idx = $text.LastIndexOf($needle)
        if ($idx -lt 0) {
            throw "Unable to find namespace API close in $path"
        }
        $text = $text.Insert($idx, $impl)
        $changed = $true
        Write-Host "Applied Windows CONTENT_EXTENSIONS link fix: ContentRuleListStore::defaultStorePath()"
    }

    if ($changed) {
        [System.IO.File]::WriteAllText($path, $text)
    }
}

function Repair-GorkWindowsCacMtlsCompile {
    param([Parameter(Mandatory = $true)][string]$WebKitSrc)
    # The checked-in CAC/mTLS patch targets older WTF/OpenSSL APIs. PORT=Win
    # builds against this pinned WebKit revision and LibreSSL, so repair the
    # applied CurlWindowsClientCertificate.cpp in the WebKit tree only.
    $path = Join-Path $WebKitSrc 'Source\WebCore\platform\network\curl\CurlWindowsClientCertificate.cpp'
    if (-not (Test-GorkFsPath $path)) {
        throw "Patched WebKit source is missing $path; cannot apply the Windows CAC/mTLS compile fix."
    }
    $text = [System.IO.File]::ReadAllText($path)
    $changed = $false

    $undefMarker = '#undef X509_NAME'
    if ($text.Contains($undefMarker)) {
        Write-Host "Windows CAC/mTLS X509_NAME undef already present in $path"
    }
    else {
        $includeNeedle = "#include <ncrypt.h>"
        if (-not $text.Contains($includeNeedle)) {
            throw "Expected ncrypt.h include not found in $path"
        }
        $undefBlock = @'
#include <ncrypt.h>

#ifdef X509_NAME
#undef X509_NAME
#endif
#ifdef X509_EXTENSIONS
#undef X509_EXTENSIONS
#endif
#ifdef X509_CERT_PAIR
#undef X509_CERT_PAIR
#endif
#ifdef PKCS7_ISSUER_AND_SERIAL
#undef PKCS7_ISSUER_AND_SERIAL
#endif
#ifdef OCSP_REQUEST
#undef OCSP_REQUEST
#endif
#ifdef OCSP_RESPONSE
#undef OCSP_RESPONSE
#endif
'@
        $text = $text.Replace($includeNeedle, $undefBlock.TrimEnd())
        $changed = $true
        Write-Host "Applied Windows CAC/mTLS compile fix: undef wincrypt.h macros that collide with LibreSSL"
    }

    $oldParse = @'
    auto utf8 = normalized.utf8();
    auto hex = [](char c) -> int {
        if (c >= '0' && c <= '9')
            return c - '0';
        if (c >= 'a' && c <= 'f')
            return c - 'a' + 10;
        return -1;
    };
    for (int i = 0; i < 20; ++i) {
        int hi = hex(utf8.data()[i * 2]);
        int lo = hex(utf8.data()[i * 2 + 1]);
'@
    $newParse = @'
    auto hex = [](char16_t c) -> int {
        if (c >= '0' && c <= '9')
            return c - '0';
        if (c >= 'a' && c <= 'f')
            return c - 'a' + 10;
        return -1;
    };
    for (int i = 0; i < 20; ++i) {
        int hi = hex(normalized[i * 2]);
        int lo = hex(normalized[i * 2 + 1]);
'@
    if ($text.Contains($newParse.Trim())) {
        Write-Host "Windows CAC/mTLS thumbprint parse already uses WTF::String indexing in $path"
    }
    elseif ($text.Contains($oldParse.Trim())) {
        $text = $text.Replace($oldParse.Trim(), $newParse.Trim())
        $changed = $true
        Write-Host "Applied Windows CAC/mTLS compile fix: parse thumbprint without removed String::utf8()"
    }
    else {
        throw "Expected Windows CAC/mTLS thumbprint parse site not found in $path"
    }

    $vectorReplacements = @(
        @{ Old = 'signature.data(), needed'; New = 'signature.mutableSpan().data(), needed' },
        @{ Old = 'signature.data(), &sigLen'; New = 'signature.mutableSpan().data(), &sigLen' },
        @{ Old = 'memcpy(sigret, signature.data(), signature.size());'; New = 'memcpy(sigret, signature.span().data(), signature.size());' },
        @{ Old = 'BN_bin2bn(raw.data(), half, nullptr);'; New = 'BN_bin2bn(raw.span().data(), half, nullptr);' },
        @{ Old = 'BN_bin2bn(raw.data() + half, half, nullptr);'; New = 'BN_bin2bn(raw.span().data() + half, half, nullptr);' },
        @{ Old = 'memcpy(sig, signature.data(), signature.size());'; New = 'memcpy(sig, signature.span().data(), signature.size());' }
    )
    foreach ($replacement in $vectorReplacements) {
        if ($text.Contains($replacement.New)) {
            continue
        }
        if (-not $text.Contains($replacement.Old)) {
            throw "Expected Windows CAC/mTLS Vector access site not found in ${path}: $($replacement.Old)"
        }
        $text = $text.Replace($replacement.Old, $replacement.New)
        $changed = $true
    }
    if ($changed) {
        Write-Host "Applied Windows CAC/mTLS compile fix: use Vector span()/mutableSpan() instead of private data()"
    }

    $oldInstall = @'
static void installWindowsRSAPKeyMethod()
{
    static std::once_flag once;
    std::call_once(once, [] {
        const EVP_PKEY_METHOD* original = EVP_PKEY_meth_find(EVP_PKEY_RSA);
        if (!original)
            return;
        int (*signInit)(EVP_PKEY_CTX*) = nullptr;
        EVP_PKEY_meth_get_sign(original, &signInit, &originalRSASign);
        EVP_PKEY_METHOD* method = EVP_PKEY_meth_new(EVP_PKEY_RSA, 0);
        if (!method)
            return;
        EVP_PKEY_meth_copy(method, original);
        EVP_PKEY_meth_set_sign(method, signInit, windowsRSASign);
        EVP_PKEY_meth_add0(method);
    });
}
'@
    $newInstall = @'
static void installWindowsRSAPKeyMethod()
{
    // LibreSSL removed the public EVP_PKEY_METHOD override API. RSA signing
    // stays on the RSA_METHOD sign/priv_enc hooks installed below.
}
'@
    if ($text.Contains('LibreSSL removed the public EVP_PKEY_METHOD override API')) {
        Write-Host "Windows CAC/mTLS LibreSSL EVP_PKEY_METHOD repair already present in $path"
    }
    elseif ($text.Contains($oldInstall.Trim())) {
        $text = $text.Replace($oldInstall.Trim(), $newInstall.Trim())
        $changed = $true
        Write-Host "Applied Windows CAC/mTLS compile fix: drop LibreSSL-removed EVP_PKEY_meth_* overrides"
    }
    else {
        throw "Expected Windows CAC/mTLS EVP_PKEY_METHOD install site not found in $path"
    }

    $oldDecl = 'static int clientCertificateCertCallback(SSL*, void*);'
    $newDecl = 'static int clientCertificateCertCallback(SSL*, X509**, EVP_PKEY**);'
    if ($text.Contains($newDecl)) {
        Write-Host "Windows CAC/mTLS LibreSSL client-cert callback declaration already present in $path"
    }
    elseif ($text.Contains($oldDecl)) {
        $text = $text.Replace($oldDecl, $newDecl)
        $changed = $true
    }
    else {
        throw "Expected Windows CAC/mTLS callback declaration not found in $path"
    }

    $oldSig = 'static int clientCertificateCertCallback(SSL* ssl, void*)'
    $newSig = 'static int clientCertificateCertCallback(SSL* ssl, X509** certificateOut, EVP_PKEY** privateKeyOut)'
    if ($text.Contains($newSig)) {
        Write-Host "Windows CAC/mTLS LibreSSL client-cert callback signature already present in $path"
    }
    elseif ($text.Contains($oldSig)) {
        $text = $text.Replace($oldSig, $newSig)
        $changed = $true
    }
    else {
        throw "Expected Windows CAC/mTLS callback signature not found in $path"
    }

    $oldInstallLeaf = @'
    // Install the leaf first so chain certs attach to that identity.
    if (SSL_use_certificate(ssl, certificate) != 1 || SSL_use_PrivateKey(ssl, pkey) != 1) {
        X509_free(certificate);
        EVP_PKEY_free(pkey);
        for (auto* extra : chain)
            X509_free(extra);
        releaseWindowsClientKey(*material);
        delete material;
        return 0;
    }
    SSL_clear_chain_certs(ssl);
    for (auto* extra : chain)
        SSL_add1_chain_cert(ssl, extra);

    X509_free(certificate);
    EVP_PKEY_free(pkey);
'@
    $newInstallLeaf = @'
    // LibreSSL uses the older client-certificate callback API.
    // Hand the leaf and key to LibreSSL; it SSL_use_* and then frees them.
    if (!certificateOut || !privateKeyOut) {
        X509_free(certificate);
        EVP_PKEY_free(pkey);
        for (auto* extra : chain)
            X509_free(extra);
        releaseWindowsClientKey(*material);
        delete material;
        return 0;
    }
    *certificateOut = certificate;
    *privateKeyOut = pkey;
    SSL_clear_chain_certs(ssl);
    for (auto* extra : chain)
        SSL_add1_chain_cert(ssl, extra);
'@
    if ($text.Contains('LibreSSL uses the older client-certificate callback API')) {
        Write-Host "Windows CAC/mTLS LibreSSL client-cert handoff already present in $path"
    }
    elseif ($text.Contains($oldInstallLeaf.Trim())) {
        $text = $text.Replace($oldInstallLeaf.Trim(), $newInstallLeaf.Trim())
        $changed = $true
        Write-Host "Applied Windows CAC/mTLS compile fix: hand leaf/key to LibreSSL client_cert_cb"
    }
    else {
        throw "Expected Windows CAC/mTLS leaf install site not found in $path"
    }

    $oldSetCb = 'SSL_CTX_set_cert_cb(ctx, clientCertificateCertCallback, nullptr);'
    $newSetCb = 'SSL_CTX_set_client_cert_cb(ctx, clientCertificateCertCallback);'
    if ($text.Contains($newSetCb)) {
        Write-Host "Windows CAC/mTLS LibreSSL SSL_CTX_set_client_cert_cb already present in $path"
    }
    elseif ($text.Contains($oldSetCb)) {
        $text = $text.Replace($oldSetCb, $newSetCb)
        $changed = $true
        Write-Host "Applied Windows CAC/mTLS compile fix: SSL_CTX_set_client_cert_cb"
    }
    else {
        throw "Expected Windows CAC/mTLS SSL_CTX_set_cert_cb site not found in $path"
    }

    $oldRsaFlags = '        RSA_meth_set_sign(method, rsaSignCallback);'
    $newRsaFlags = @'
        RSA_meth_set_flags(method, RSA_meth_get_flags(method) | RSA_METHOD_FLAG_NO_CHECK);
        RSA_meth_set_sign(method, rsaSignCallback);
'@
    if ($text.Contains('RSA_METHOD_FLAG_NO_CHECK')) {
        Write-Host "Windows CAC/mTLS RSA_METHOD_FLAG_NO_CHECK already present in $path"
    }
    elseif ($text.Contains($oldRsaFlags)) {
        $text = $text.Replace($oldRsaFlags, $newRsaFlags.TrimEnd())
        $changed = $true
        Write-Host "Applied Windows CAC/mTLS compile fix: RSA_METHOD_FLAG_NO_CHECK for smart-card keys"
    }
    else {
        throw "Expected Windows CAC/mTLS RSA_meth_set_sign site not found in $path"
    }

    if ($text.Contains('normalized.utf8()') -or $text.Contains('EVP_PKEY_meth_find') -or $text.Contains('signature.data()') -or $text.Contains('raw.data()') -or $text.Contains('SSL_CTX_set_cert_cb(')) {
        throw "Windows CAC/mTLS compile fix did not remove all incompatible APIs from $path"
    }

    if ($changed) {
        [System.IO.File]::WriteAllText($path, $text)
    }
}

function Assert-GorkCMakeContentExtensionsEnabled {
    param([Parameter(Mandatory = $true)][string]$BuildRoot)
    $cachePath = Join-Path $BuildRoot 'CMakeCache.txt'
    if (-not (Test-GorkFsPath $cachePath)) {
        throw "CMakeCache.txt not found at $cachePath; cannot confirm ENABLE_CONTENT_EXTENSIONS"
    }
    Write-Host "=== CMakeCache ENABLE_CONTENT_EXTENSIONS ==="
    $lines = @(Select-String -LiteralPath $cachePath -Pattern 'ENABLE_CONTENT_EXTENSIONS' | ForEach-Object { $_.Line })
    if ($lines.Count -eq 0) {
        throw "CMakeCache.txt has no ENABLE_CONTENT_EXTENSIONS entry at $cachePath"
    }
    foreach ($line in $lines) {
        Write-Host $line
    }
    $on = @($lines | Where-Object { $_ -match 'ENABLE_CONTENT_EXTENSIONS:.*=ON\s*$' })
    $off = @($lines | Where-Object { $_ -match 'ENABLE_CONTENT_EXTENSIONS:.*=OFF\s*$' })
    if ($on.Count -eq 0 -or $off.Count -gt 0) {
        throw "CMake did not keep ENABLE_CONTENT_EXTENSIONS=ON (OptionsWin.cmake / cache resolved OFF or unset). Cache lines: $($lines -join ' | ')"
    }
    Write-Host "CMake kept ENABLE_CONTENT_EXTENSIONS=ON"
}

function Resolve-GorkDumpbin {
    $cmd = Get-Command dumpbin.exe, dumpbin -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd -and -not [string]::IsNullOrWhiteSpace($cmd.Source) -and (Test-GorkFsPath $cmd.Source)) {
        return $cmd.Source
    }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-GorkFsPath $vswhere) {
        $install = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($install) {
            $msvcRoot = Join-Path $install 'VC\Tools\MSVC'
            if (Test-GorkFsPath $msvcRoot) {
                $found = Get-ChildItem -Path $msvcRoot -Recurse -Filter 'dumpbin.exe' -ErrorAction SilentlyContinue |
                    Where-Object { $_.FullName -match '\\Hostx64\\x64\\dumpbin\.exe$' } |
                    Sort-Object FullName -Descending |
                    Select-Object -First 1
                if ($found) { return $found.FullName }
            }
        }
    }
    throw "dumpbin.exe is required to verify WebKit2 C API exports and was not found on PATH."
}

function Get-GorkDumpbinText {
    param(
        [Parameter(Mandatory = $true)][string]$Dumpbin,
        [Parameter(Mandatory = $true)][string[]]$ArgumentList
    )
    $loggedArgs = @($ArgumentList | ForEach-Object { ConvertTo-GorkNativeArgumentLog $_ })
    Write-Host ("+ {0} {1}" -f (ConvertTo-GorkNativeArgumentLog $Dumpbin), ($loggedArgs -join ' '))
    $prevNativeErrorPref = $null
    $nativePrefVar = Get-Variable -Name PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue
    if ($nativePrefVar) {
        $prevNativeErrorPref = [bool]$nativePrefVar.Value
        $PSNativeCommandUseErrorActionPreference = $false
    }
    try {
        $output = & $Dumpbin @ArgumentList 2>&1 | Out-String
        $code = $LASTEXITCODE
        if ($null -eq $code) { $code = 0 }
        return [pscustomobject]@{
            ExitCode = [int]$code
            Text     = [string]$output
        }
    }
    finally {
        if ($null -ne $prevNativeErrorPref) {
            $PSNativeCommandUseErrorActionPreference = $prevNativeErrorPref
        }
    }
}

function Assert-GorkWebKitContentExtensionExports {
    param([Parameter(Mandatory = $true)][string]$OutDir)
    $required = @(
        'WKUserContentExtensionStoreCompile',
        'WKUserContentControllerAddUserContentFilter',
        'WKUserContentControllerAddUserScript',
        'WKWindowsClientCertificateIsAvailable',
        'WKCredentialCreateWithWindowsStoreThumbprint',
        'WKAuthenticationDecisionListenerUseWindowsClientCertificate'
    )
    $dll = Join-GorkRequiredPath -Base $OutDir -Child 'bin\WebKit2.dll' -Name 'OutDir'
    if (-not (Test-GorkFsPath $dll)) {
        throw "Cannot verify WebKit2 C API exports; missing $dll"
    }
    $dumpbin = Resolve-GorkDumpbin
    Write-Host "=== dumpbin /exports $dll ==="
    $dllDump = Get-GorkDumpbinText -Dumpbin $dumpbin -ArgumentList @('/exports', $dll)
    if ($dllDump.ExitCode -ne 0) {
        throw "dumpbin /exports failed for $dll with exit $($dllDump.ExitCode)"
    }
    $missing = New-Object System.Collections.Generic.List[string]
    foreach ($symbol in $required) {
        $match = [regex]::Match($dllDump.Text, ('(?m)^.*\b{0}\b.*$' -f [regex]::Escape($symbol)))
        if ($match.Success) {
            Write-Host ("export ok: {0}" -f $match.Value.Trim())
        }
        else {
            Write-Host ("export MISSING: {0}" -f $symbol)
            $missing.Add($symbol) | Out-Null
        }
    }

    $lib = Join-GorkRequiredPath -Base $OutDir -Child 'lib\WebKit2.lib' -Name 'OutDir'
    if (Test-GorkFsPath $lib) {
        Write-Host "=== dumpbin WebKit2.lib $lib ==="
        $libDump = Get-GorkDumpbinText -Dumpbin $dumpbin -ArgumentList @('/exports', $lib)
        if ($libDump.ExitCode -ne 0 -or [string]::IsNullOrWhiteSpace($libDump.Text)) {
            $libDump = Get-GorkDumpbinText -Dumpbin $dumpbin -ArgumentList @('/symbols', $lib)
        }
        if ($libDump.ExitCode -ne 0) {
            throw "dumpbin failed for $lib with exit $($libDump.ExitCode)"
        }
        foreach ($symbol in $required) {
            $match = [regex]::Match($libDump.Text, ('(?m)^.*\b{0}\b.*$' -f [regex]::Escape($symbol)))
            if ($match.Success) {
                Write-Host ("lib symbol ok: {0}" -f $match.Value.Trim())
            }
            else {
                Write-Host ("lib symbol MISSING: {0}" -f $symbol)
                if (-not $missing.Contains($symbol)) { $missing.Add($symbol) | Out-Null }
            }
        }
    }
    else {
        Write-Host "lib\WebKit2.lib not present; DLL export check is authoritative"
    }

    if ($missing.Count -gt 0) {
        throw ("WebKit SDK is missing required C API exports: {0}" -f ($missing -join ', '))
    }
    Write-Host "All required content-extension and Windows client-certificate C APIs are exported."
}

function Assert-GorkStagedCacMtlsHeaders {
    param([Parameter(Mandatory = $true)][string]$OutDir)
    # The patch adds public C API headers. Existing staging already copies
    # Source\WebKit\UIProcess\API\C and WebKit\Headers into include/; fail if
    # the new Windows client-certificate header did not land in the SDK.
    $candidates = @(
        (Join-GorkRequiredPath -Base $OutDir -Child 'include\WKWindowsClientCertificate.h' -Name 'OutDir'),
        (Join-GorkRequiredPath -Base $OutDir -Child 'include\WebKit\WKWindowsClientCertificate.h' -Name 'OutDir')
    )
    $found = $candidates | Where-Object { Test-GorkFsPath $_ } | Select-Object -First 1
    if (-not $found) {
        throw "Staged SDK is missing public header WKWindowsClientCertificate.h under include/"
    }
    Write-Host "Staged public header ok: $found"
}

function Resolve-GorkNinja {
    # Prefer Visual Studio's bundled ninja.exe over PATH / Chocolatey shims.
    $vsNinja = @(
        Get-Item -Path 'C:\Program Files\Microsoft Visual Studio\*\*\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja\ninja.exe' -ErrorAction SilentlyContinue
    ) | Select-Object -First 1
    if ($vsNinja -and (Test-GorkFsPath $vsNinja.FullName)) {
        return $vsNinja.FullName
    }

    $cmd = Get-Command ninja.exe, ninja -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd -and -not [string]::IsNullOrWhiteSpace($cmd.Source) -and (Test-GorkFsPath $cmd.Source)) {
        return $cmd.Source
    }

    Write-Host "ninja not on PATH or in the Visual Studio CMake tools; installing via Chocolatey"
    choco install ninja -y --no-progress
    if ($LASTEXITCODE -ne 0) {
        throw "choco install ninja failed with exit $LASTEXITCODE"
    }
    Update-GorkProcessPath

    $cmd = Get-Command ninja.exe, ninja -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd -and -not [string]::IsNullOrWhiteSpace($cmd.Source) -and (Test-GorkFsPath $cmd.Source)) {
        return $cmd.Source
    }

    $chocoNinja = 'C:\ProgramData\chocolatey\bin\ninja.exe'
    if (Test-GorkFsPath $chocoNinja) { return $chocoNinja }

    throw "ninja.exe is required for -G Ninja and could not be resolved or installed."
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
$ninjaPath = Resolve-GorkNinja
$ninjaBin = Split-Path -Parent $ninjaPath
if ([string]::IsNullOrWhiteSpace($ninjaBin)) {
    throw "Unable to resolve the directory that contains ninja: $ninjaPath"
}
$env:Path = "$ninjaBin;$env:Path"
Write-Host "Using ninja $ninjaPath"

# windows-latest currently ships MSVC STL that expects Clang 22+, while WebKit
# requires clang-cl 20.1.8. Allow the mismatch rather than silently switching
# to the VS-bundled Clang 22.
# Keep the define in CFLAGS/CXXFLAGS (and CMake flags below). Do not set CL:
# clang-cl honors CL globally, and extra CL flags can change compile/link
# behavior independently of the CMake command line.
$env:CC = $clang
$env:CXX = $clang
$env:CFLAGS = "$($env:CFLAGS) -D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH".Trim()
$env:CXXFLAGS = "$($env:CXXFLAGS) -D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH".Trim()
$env:WK_USE_CCACHE = 'NO'
$env:WEBKIT_USE_SCCACHE = '0'
$llvmBin = Split-Path -Parent $clang
if ([string]::IsNullOrWhiteSpace($llvmBin)) {
    throw "Unable to resolve the directory that contains clang-cl: $clang"
}
$env:Path = "$llvmBin;$env:Path"

$overlayPort = Join-GorkRequiredPath -Base $root -Child 'ports\webkit-win\portfile.cmake' -Name 'repo root'
$useOverlay = Test-GorkFsPath $overlayPort
Write-Host "WebKit ref: $ref"
Write-Host "Build path: $(if ($useOverlay) { 'vcpkg overlay ports/webkit-win' } else { 'direct upstream WebKit/WebKit + WebKitRequirements' })"

$driveRoot = Get-GorkWebKitDriveRoot
$webkitSrc = Join-Path $driveRoot 'WebKit'
$reqDir = Join-Path $driveRoot 'WebKitRequirements'
$buildRoot = Join-Path $driveRoot 'wkb'
if ($driveRoot -eq 'D:\') {
    $tmpRoot = 'D:\tmp'
    New-Item -ItemType Directory -Force -Path $tmpRoot | Out-Null
    $env:TEMP = $tmpRoot
    $env:TMP = $tmpRoot
    Write-Host "Using D:\ build roots; TEMP/TMP=$tmpRoot"
}
else {
    Write-Host "D:\ is not present; falling back to C:\ build roots"
}
Write-Host "WebKit source: $webkitSrc"
Write-Host "WebKitRequirements: $reqDir"
Write-Host "WEBKIT_OUTPUTDIR/build root: $buildRoot"
New-Item -ItemType Directory -Force -Path $buildRoot | Out-Null
$env:WEBKIT_OUTPUTDIR = $buildRoot
Write-GorkDiskFree -Stage 'before configure'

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
    $null = Invoke-Native -File $vcpkgExe -ArgumentList $installArgs -WorkingDirectory $root
    Write-GorkDiskFree -Stage 'after configure'
    Write-GorkDiskFree -Stage 'after build'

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
        # Copy-Item nests the source folder when the destination already exists
        # (bin/ from the loop above may already contain WebKit.resources).
        # Always copy contents into bin\WebKit.resources so future SDK zips stay flat.
        New-Item -ItemType Directory -Force -Path $dstRes | Out-Null
        $shareChildren = @(Get-ChildItem -LiteralPath $shareRes -Force -ErrorAction SilentlyContinue)
        if ($shareChildren.Count -gt 0) {
            Copy-Item -Recurse -Force -Path (Join-Path $shareRes '*') -Destination $dstRes
        }
    }
}
else {
    if (Test-GorkFsPath $webkitSrc) { Remove-Item -Recurse -Force $webkitSrc }
    Write-Host "Shallow-fetching $($pin.webkit_repo) @ $ref"
    git clone --filter=blob:none --no-checkout $pin.webkit_repo $webkitSrc
    if ($LASTEXITCODE -ne 0) { throw "git clone WebKit failed" }
    git -C $webkitSrc fetch --depth 1 origin $ref
    if ($LASTEXITCODE -ne 0) { throw "git fetch WebKit ref $ref failed" }
    git -C $webkitSrc checkout --force FETCH_HEAD
    if ($LASTEXITCODE -ne 0) { throw "git checkout WebKit $ref failed" }

    Assert-GorkContentExtensionsSource -WebKitSrc $webkitSrc
    Repair-GorkWindowsContentExtensionsCompile -WebKitSrc $webkitSrc

    $cacPatch = Join-GorkRequiredPath -Base $root -Child 'patches\webkit\0001-windows-cac-mtls-client-certificate.patch' -Name 'repo root'
    if (-not (Test-GorkFsPath $cacPatch)) {
        throw "Windows CAC/mTLS WebKit patch is missing: $cacPatch"
    }
    Write-Host "Applying Windows CAC/mTLS WebKit patch $cacPatch"
    git -C $webkitSrc apply --check $cacPatch
    if ($LASTEXITCODE -ne 0) {
        throw "git apply --check failed for Windows CAC/mTLS patch $cacPatch (exit $LASTEXITCODE)"
    }
    git -C $webkitSrc apply $cacPatch
    if ($LASTEXITCODE -ne 0) {
        throw "git apply failed for Windows CAC/mTLS patch $cacPatch (exit $LASTEXITCODE)"
    }
    Write-Host "Applied Windows CAC/mTLS WebKit patch"
    Repair-GorkWindowsCacMtlsCompile -WebKitSrc $webkitSrc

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

    $cmakeClang = ConvertTo-GorkCMakePath $clang
    $cmakeToolchain = ConvertTo-GorkCMakePath $toolchain
    $cmakeNinja = ConvertTo-GorkCMakePath $ninjaPath
    $cmakeArgs = @(
        '-S', (ConvertTo-GorkCMakePath $webkitSrc),
        '-B', (ConvertTo-GorkCMakePath $buildRoot),
        '-G', 'Ninja',
        '-DPORT=Win',
        '-DCMAKE_BUILD_TYPE=Release',
        "-DCMAKE_C_COMPILER=$cmakeClang",
        "-DCMAKE_CXX_COMPILER=$cmakeClang",
        "-DCMAKE_TOOLCHAIN_FILE=$cmakeToolchain",
        "-DCMAKE_MAKE_PROGRAM=$cmakeNinja",
        '-DVCPKG_TARGET_TRIPLET=x64-windows-webkit',
        "-DVCPKG_MANIFEST_FEATURES=$($pin.vcpkg_manifest_features)",
        '-DENABLE_EXPERIMENTAL_FEATURES=ON',
        '-DENABLE_CONTENT_EXTENSIONS=ON',
        '-DUSE_SKIA=ON',
        '-DENABLE_MINIBROWSER=ON',
        '-DCMAKE_EXPORT_COMPILE_COMMANDS=ON',
        '-DDEBUG_LINE_TABLES_ONLY=ON',
        '-DCMAKE_C_FLAGS=-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH',
        '-DCMAKE_CXX_FLAGS=-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH'
    )
    $null = Invoke-Native -File 'cmake' -ArgumentList $cmakeArgs -WorkingDirectory $webkitSrc
    Assert-GorkCMakeContentExtensionsEnabled -BuildRoot $buildRoot
    Write-GorkDiskFree -Stage 'after configure'

    $canaryRel = 'Source/JavaScriptCore/CMakeFiles/LLIntSettingsExtractor.dir/llint/LLIntSettingsExtractor.cpp.obj'
    $canaryObj = Join-Path $buildRoot ($canaryRel -replace '/', '\')
    Write-Host "ninja --version"
    $null = Invoke-Native -File $ninjaPath -ArgumentList @('--version')
    Write-Host "ninja -C $buildRoot -t commands $canaryRel"
    $null = Invoke-Native -File $ninjaPath -ArgumentList @('-C', $buildRoot, '-t', 'commands', $canaryRel)
    Write-Host "Building single-object canary $canaryRel"
    $null = Invoke-Native -File $ninjaPath -ArgumentList @('-C', $buildRoot, '-v', $canaryRel)
    $canaryOk = (Test-GorkFsPath $canaryObj) -and ((Get-Item -LiteralPath $canaryObj).Length -gt 0)
    if (-not $canaryOk) {
        Write-Host "Single-object canary failed: $canaryObj is missing or empty"
        $cachePath = Join-Path $buildRoot 'CMakeCache.txt'
        if (Test-GorkFsPath $cachePath) {
            Write-Host "=== CMakeCache compiler/launcher entries ==="
            Select-String -LiteralPath $cachePath -Pattern 'COMPILER|LAUNCHER|CCACHE|SCCACHE|CMAKE_MAKE_PROGRAM|CMAKE_C_COMPILER|CMAKE_CXX_COMPILER' |
                ForEach-Object { Write-Host $_.Line }
        }
        else {
            Write-Host "CMakeCache.txt not found at $cachePath"
        }
        Write-Host "=== Search $buildRoot for LLIntSettingsExtractor* ==="
        Get-ChildItem -LiteralPath $buildRoot -Recurse -Filter 'LLIntSettingsExtractor*' -ErrorAction SilentlyContinue |
            ForEach-Object { Write-Host ("{0} length={1}" -f $_.FullName, $_.Length) }
        throw "Single-object canary did not produce a non-empty $canaryRel"
    }
    Write-Host ("Canary object ok: {0} ({1} bytes)" -f $canaryObj, (Get-Item -LiteralPath $canaryObj).Length)

    # Package WebKit2.dll plus the MiniBrowser runtime bits copied from bin/.
    # Building only these targets skips gtest/API/layout tests from the default all target.
    $ninjaTargets = @('WebKit')
    $targetDump = & $ninjaPath -C $buildRoot -t targets all 2>&1 | Out-String
    if ($targetDump -match '(?m)^MiniBrowser:') {
        $ninjaTargets += 'MiniBrowser'
    }
    else {
        Write-Host "MiniBrowser ninja target not found; building WebKit only"
    }
    Write-Host ("Building ninja targets: {0}" -f ($ninjaTargets -join ', '))
    $ninjaExit = Invoke-Native -File $ninjaPath -ArgumentList (@('-C', $buildRoot) + $ninjaTargets)
    Write-GorkDiskFree -Stage 'after build'
    $webkit2Candidates = @(
        (Join-GorkRequiredPath -Base $buildRoot -Child 'bin\WebKit2.dll' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'Release\bin\WebKit2.dll' -Name 'WEBKIT_OUTPUTDIR'),
        (Join-GorkRequiredPath -Base $buildRoot -Child 'bin64\WebKit2.dll' -Name 'WEBKIT_OUTPUTDIR')
    )
    $webkit2 = $webkit2Candidates | Where-Object { Test-GorkFsPath $_ } | Select-Object -First 1
    if (-not $webkit2) {
        throw "WebKit2.dll was not produced (ninja exit $ninjaExit)"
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
        $dstDir = Join-GorkRequiredPath -Base $OutDir -Child "bin\$($_.Name)" -Name 'OutDir'
        # Copy-Item of bin\* already created these directories. Copying the
        # source folder onto an existing destination nests it
        # (bin\WebKit.resources\WebKit.resources). Copy contents instead.
        New-Item -ItemType Directory -Force -Path $dstDir | Out-Null
        $dirChildren = @(Get-ChildItem -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue)
        if ($dirChildren.Count -gt 0) {
            Copy-Item -Recurse -Force -Path (Join-Path $_.FullName '*') -Destination $dstDir
        }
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

$stagedWebKit2ForVerify = Join-GorkRequiredPath -Base $OutDir -Child 'bin\WebKit2.dll' -Name 'OutDir'
if (-not (Test-GorkFsPath $stagedWebKit2ForVerify)) {
    throw "Staged SDK is missing bin\WebKit2.dll"
}
Assert-GorkWebKitContentExtensionExports -OutDir $OutDir
Assert-GorkStagedCacMtlsHeaders -OutDir $OutDir

# Confirm CONTENT_EXTENSIONS guards again before deleting the pinned source.
if (Test-GorkFsPath $webkitSrc) {
    Assert-GorkContentExtensionsSource -WebKitSrc $webkitSrc
}

# Clean intermediates to protect runner disk.
$vcpkgRootForCleanup = $env:VCPKG_ROOT
if ([string]::IsNullOrWhiteSpace($vcpkgRootForCleanup)) { $vcpkgRootForCleanup = 'C:\vcpkg' }
$cleanup = @(
    $buildRoot,
    $webkitSrc,
    $reqDir,
    (Join-GorkRequiredPath -Base $root -Child 'vcpkg_installed' -Name 'repo root'),
    (Join-GorkRequiredPath -Base $root -Child 'buildtrees' -Name 'repo root'),
    (Join-Path $vcpkgRootForCleanup 'buildtrees'),
    (Join-Path $vcpkgRootForCleanup 'packages')
)
if ($vcpkgRootForCleanup -ne 'C:\vcpkg') {
    $cleanup += @('C:\vcpkg\buildtrees', 'C:\vcpkg\packages')
}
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
