#Requires -Version 5.1
<#
.SYNOPSIS
  Validate CI YAML and PowerShell plumbing. Safe to run before shell/backend land.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Import-Module (Join-Path $PSScriptRoot 'GorkCi.psm1') -Force

$root = Get-GorkRepoRoot
$failed = $false

function Fail([string]$Message) {
    Write-Host "FAIL: $Message"
    $script:failed = $true
}

$required = @(
    '.github\workflows\ci.yml',
    '.github\workflows\webkit-sdk.yml',
    'scripts\ci\runner-probe.ps1',
    'scripts\ci\capture-window.ps1',
    'scripts\ci\fetch-webkit-sdk.ps1',
    'scripts\ci\check-no-cef.ps1',
    'scripts\ci\GorkCi.psm1',
    'qa\ram-baseline.json'
)
foreach ($rel in $required) {
    $p = Join-Path $root $rel
    if (-not (Test-Path $p)) { Fail "missing $rel" }
    else { Write-Host "ok $rel" }
}

$baseline = Get-Content -Raw (Join-Path $root 'qa\ram-baseline.json') | ConvertFrom-Json
if ($baseline.mode -ne 'record_only') {
    Fail "qa/ram-baseline.json mode must be record_only until a baseline exists"
}

Get-ChildItem -Path (Join-Path $root 'scripts\ci') -Recurse -Include '*.ps1', '*.psm1' | ForEach-Object {
    $errs = $null
    $tokens = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($_.FullName, [ref]$tokens, [ref]$errs)
    if ($errs -and $errs.Count -gt 0) {
        Fail "$($_.FullName) parse errors: $((@($errs) | ForEach-Object { $_.ToString() }) -join '; ')"
    }
    else {
        Write-Host "parse ok $($_.Name)"
    }
}

$python = Get-Command python, python3 -ErrorAction SilentlyContinue | Select-Object -First 1
# Regression: Invoke-Native must stream native stdout and return only an integer exit code.
$buildScript = Join-Path $root 'scripts\ci\build-webkit-sdk.ps1'
$buildTokens = $null
$buildErrs = $null
$buildAst = [System.Management.Automation.Language.Parser]::ParseFile($buildScript, [ref]$buildTokens, [ref]$buildErrs)
$neededFns = @(
    'Test-GorkFsPath',
    'ConvertTo-GorkNativeArgumentLog',
    'Resolve-GorkNativeCommand',
    'Invoke-Native'
)
foreach ($fnName in $neededFns) {
    $fnAst = $buildAst.FindAll({
            param($node)
            $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $fnName
        }, $true) | Select-Object -First 1
    if (-not $fnAst) {
        Fail "build-webkit-sdk.ps1 is missing function $fnName"
    }
}

$pwshHost = [System.Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
if ([string]::IsNullOrWhiteSpace($pwshHost) -or -not (Test-Path -LiteralPath $pwshHost)) {
    $pwshCmd = Get-Command pwsh, powershell -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($pwshCmd) { $pwshHost = $pwshCmd.Source }
}
if ([string]::IsNullOrWhiteSpace($pwshHost)) {
    Fail "Unable to resolve a PowerShell host for the Invoke-Native regression check"
}
else {
    $probePath = Join-Path ([System.IO.Path]::GetTempPath()) 'gork-invoke-native-probe.ps1'
    $probe = @'
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$buildScript = $args[0]
$pwshHost = $args[1]
$tokens = $null
$errs = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($buildScript, [ref]$tokens, [ref]$errs)
foreach ($fnName in @('Test-GorkFsPath','ConvertTo-GorkNativeArgumentLog','Resolve-GorkNativeCommand','Invoke-Native')) {
    $fnAst = $ast.FindAll({
            param($node)
            $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $fnName
        }, $true) | Select-Object -First 1
    if (-not $fnAst) { throw "missing $fnName" }
    Invoke-Expression $fnAst.Extent.Text
}
$success = @(Invoke-Native -File $pwshHost -ArgumentList @('-NoProfile', '-Command', 'Write-Output GORK_NATIVE_STREAM_TOKEN; exit 0'))
if ($success.Count -ne 1) {
    throw "Invoke-Native success stream contained $($success.Count) objects; expected a single integer exit code"
}
$code = $success[0]
if ($code -is [System.Array]) {
    throw "Invoke-Native returned an array instead of an integer exit code"
}
if (-not ($code -is [int] -or $code -is [int32] -or $code -is [long])) {
    throw "Invoke-Native returned $($code.GetType().FullName) instead of an integer"
}
if ([int]$code -ne 0) {
    throw "Invoke-Native returned exit $code, expected 0"
}
$fail = @(Invoke-Native -File $pwshHost -ArgumentList @('-NoProfile', '-Command', 'Write-Output GORK_NATIVE_FAIL_TOKEN; exit 7') -AllowFailure)
if ($fail.Count -ne 1 -or [int]$fail[0] -ne 7) {
    throw "Invoke-Native -AllowFailure did not return integer 7 cleanly"
}
Write-Output 'INVOKE_NATIVE_PROBE_OK'
'@
    Set-Content -Path $probePath -Value $probe -Encoding utf8
    $probeOut = & $pwshHost -NoProfile -File $probePath $buildScript $pwshHost 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) {
        Fail "Invoke-Native regression probe failed: $probeOut"
    }
    elseif ($probeOut -notmatch 'GORK_NATIVE_STREAM_TOKEN') {
        Fail "Invoke-Native did not stream native stdout to the host"
    }
    elseif ($probeOut -notmatch 'INVOKE_NATIVE_PROBE_OK') {
        Fail "Invoke-Native regression probe did not report success: $probeOut"
    }
    else {
        Write-Host "ok Invoke-Native streams output and returns an integer exit code"
    }
}

if ($python) {
    $yamlCheck = @'
import sys, pathlib
try:
    import yaml
except ImportError:
    sys.stderr.write("PyYAML missing\n")
    sys.exit(2)
root = pathlib.Path(sys.argv[1])
for rel in [".github/workflows/ci.yml", ".github/workflows/webkit-sdk.yml"]:
    path = root / rel
    with path.open("r", encoding="utf-8") as fh:
        data = yaml.safe_load(fh)
    if not isinstance(data, dict) or "jobs" not in data:
        raise SystemExit(f"{rel} is missing jobs")
    print(f"yaml ok {rel} jobs={sorted(data['jobs'])}")
'@
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) 'gork-validate-yaml.py'
    Set-Content -Path $tmp -Value $yamlCheck -Encoding utf8
    & $python.Source $tmp $root
    if ($LASTEXITCODE -ne 0) { Fail "YAML validation failed" }
}
else {
    Write-Host "Python not found; skipped yaml.safe_load (PowerShell parse still ran)"
}

if ($failed) { exit 1 }
Write-Host "CI plumbing validation passed"
exit 0
