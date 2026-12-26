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
